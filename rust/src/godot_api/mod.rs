use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use glam::{Mat4, Vec2, Vec3, Vec4};
use godot::classes::mesh::ArrayType;
use godot::classes::{
    ArrayMesh, ImmediateMesh, Material, Mesh, MeshInstance3D, Node, Node3D, Os, RenderingDevice,
    RenderingServer, Resource, ResourceSaver, StandardMaterial3D,
};
use godot::prelude::*;

use crate::geometry::{
    hash_mesh_and_settings, validate_and_optimize_surfaces, SurfaceInput, Vertex,
};
use crate::hierarchy::{build_cluster_hierarchy, LodHierarchy};
use crate::meshlets::MeshletConfig;
use crate::performance::{AdaptiveConfig, AdaptiveController, FrameSample};
use crate::rendering::{
    build_compatibility_cut_batch, ActiveBackend, GpuCapabilities, RenderMode,
};
use crate::serialization::{deserialize_gplus, serialize_gplus, GplusResourceData};
use crate::streaming::{GeometryPage, MemoryBudgetPreset, StreamPageManager};

pub const PLUGIN_VERSION: &str = "0.1.0";

/// Global configuration resource exposed to Godot Inspector & GDScript.
#[derive(GodotClass)]
#[class(base=Resource, init)]
pub struct GeometryPlusSettings {
    base: Base<Resource>,

    #[export]
    #[init(val = 0)] // 0 = Automatic, 1 = Compatibility, 2 = GpuDriven
    pub render_mode: i32,

    #[export]
    #[init(val = 2)] // 0 = BatterySaver, 1 = LowEnd, 2 = Balanced, 3 = High, 4 = Ultra, 5 = Custom
    pub performance_preset: i32,

    #[export(range = (0.25, 10.0, 0.05))]
    #[init(val = 1.5)]
    pub error_threshold_px: f32,

    #[export(range = (0.0, 2.0, 0.05))]
    #[init(val = 0.25)]
    pub lod_hysteresis_px: f32,

    #[export(range = (16.0, 256.0, 4.0))]
    #[init(val = 64)]
    pub max_meshlet_vertices: i32,

    #[export(range = (16.0, 256.0, 4.0))]
    #[init(val = 124)]
    pub max_meshlet_triangles: i32,

    #[export]
    #[init(val = true)]
    pub enable_frustum_culling: bool,

    #[export]
    #[init(val = false)]
    pub enable_occlusion_culling: bool,

    #[export]
    #[init(val = true)]
    pub enable_streaming: bool,

    #[export]
    #[init(val = true)]
    pub preserve_materials: bool,

    #[export]
    #[init(val = 1)] // 0=128MB, 1=256MB, 2=512MB, 3=1GB, 4=Custom, 5=Auto
    pub memory_budget_preset: i32,

    #[export(range = (32.0, 4096.0, 32.0))]
    #[init(val = 256)]
    pub custom_memory_mb: i32,

    #[export]
    #[init(val = true)]
    pub adaptive_fps_enabled: bool,

    #[export(range = (30.0, 144.0, 5.0))]
    #[init(val = 60.0)]
    pub target_fps: f32,

    #[export(range = (1.0, 16.0, 1.0))]
    #[init(val = 2)]
    pub worker_threads: i32,

    #[export]
    #[init(val = false)]
    pub experimental_sw_raster: bool,
}

#[godot_api]
impl GeometryPlusSettings {
    #[func]
    pub fn apply_preset(&mut self, preset_id: i32) {
        self.performance_preset = preset_id;
        match preset_id {
            0 => {
                // Battery Saver
                self.error_threshold_px = 3.0;
                self.max_meshlet_vertices = 48;
                self.max_meshlet_triangles = 84;
                self.target_fps = 30.0;
                self.memory_budget_preset = 0;
                self.enable_occlusion_culling = false;
                self.worker_threads = 1;
            }
            1 => {
                // Low-end PC (Intel UHD / 8GB RAM)
                self.error_threshold_px = 2.25;
                self.max_meshlet_vertices = 48;
                self.max_meshlet_triangles = 84;
                self.target_fps = 45.0;
                self.memory_budget_preset = 0;
                self.enable_occlusion_culling = false;
                self.worker_threads = 2;
            }
            2 => {
                // Balanced
                self.error_threshold_px = 1.5;
                self.max_meshlet_vertices = 64;
                self.max_meshlet_triangles = 124;
                self.target_fps = 60.0;
                self.memory_budget_preset = 1;
                self.enable_occlusion_culling = false;
                self.worker_threads = 2;
            }
            3 => {
                // High Quality
                self.error_threshold_px = 1.0;
                self.max_meshlet_vertices = 64;
                self.max_meshlet_triangles = 124;
                self.target_fps = 60.0;
                self.memory_budget_preset = 2;
                self.enable_occlusion_culling = true;
                self.worker_threads = 4;
            }
            4 => {
                // Ultra Quality
                self.error_threshold_px = 0.65;
                self.max_meshlet_vertices = 64;
                self.max_meshlet_triangles = 124;
                self.target_fps = 90.0;
                self.memory_budget_preset = 3;
                self.enable_occlusion_culling = true;
                self.worker_threads = 4;
            }
            _ => {}
        }
    }
}

/// Resource holding compiled `.gplus` binary bytes and parsed hierarchy metadata.
#[derive(GodotClass)]
#[class(base=Resource, init)]
pub struct GeometryPlusMesh {
    base: Base<Resource>,

    #[export]
    pub gplus_binary: PackedByteArray,

    #[export]
    pub source_hash_hex: GString,

    #[export]
    pub original_triangles: i64,

    #[export]
    pub meshlet_count: i64,

    #[export]
    pub lod_levels: i32,

    #[export]
    pub material_slots: Array<Gd<Material>>,

    #[var]
    pub preprocess_ms: f64,

    hierarchy_cache: Option<Arc<LodHierarchy>>,
}

#[godot_api]
impl GeometryPlusMesh {
    #[func]
    pub fn is_valid_gplus(&self) -> bool {
        !self.gplus_binary.is_empty()
    }

    #[func]
    pub fn load_from_gplus_bytes(&mut self, bytes: PackedByteArray) -> bool {
        let slice = bytes.as_slice();
        match deserialize_gplus(slice) {
            Ok(parsed) => {
                self.gplus_binary = bytes;
                self.source_hash_hex = GString::from(&hex_encode(&parsed.source_hash));
                self.meshlet_count = parsed.hierarchy.meshlets.len() as i64;
                self.lod_levels = parsed.hierarchy.max_lod_level as i32 + 1;
                self.hierarchy_cache = Some(Arc::new(parsed.hierarchy));
                true
            }
            Err(err) => {
                godot_error!("Geometry+: Failed to load .gplus resource: {err}");
                false
            }
        }
    }

    #[func]
    pub fn save_gplus_file(&self, res_path: GString) -> bool {
        let path_str = res_path.to_string();
        if let Ok(mut file) = godot::classes::FileAccess::open(
            &GString::from(&path_str),
            godot::classes::file_access::ModeFlags::WRITE,
        )
        .ok_or(())
        {
            file.store_buffer(&self.gplus_binary);
            file.flush();
            true
        } else {
            godot_error!("Geometry+: Cannot open '{path_str}' for writing .gplus file");
            false
        }
    }
}

impl GeometryPlusMesh {
    pub fn ensure_hierarchy(&mut self) -> Option<Arc<LodHierarchy>> {
        if let Some(ref cached) = self.hierarchy_cache {
            return Some(Arc::clone(cached));
        }
        if self.gplus_binary.is_empty() {
            return None;
        }
        match deserialize_gplus(self.gplus_binary.as_slice()) {
            Ok(parsed) => {
                let arc = Arc::new(parsed.hierarchy);
                self.hierarchy_cache = Some(Arc::clone(&arc));
                Some(arc)
            }
            Err(err) => {
                godot_error!("Geometry+: Corrupt .gplus resource skipped safely: {err}");
                None
            }
        }
    }
}

struct AsyncBuildState {
    progress: f32,
    finished: bool,
    cancelled: bool,
    error: Option<String>,
    result_bytes: Option<Vec<u8>>,
    source_hash_hex: String,
    original_tris: i64,
    meshlet_count: i64,
    lod_levels: i32,
    preprocess_ms: f64,
}

/// Asynchronous & synchronous mesh optimization builder (never blocks main thread when async is used).
#[derive(GodotClass)]
#[class(base=Node, init)]
pub struct GeometryPlusBuilder {
    base: Base<Node>,
    async_state: Option<Arc<Mutex<AsyncBuildState>>>,
    pending_materials: Array<Gd<Material>>,
}

#[godot_api]
impl GeometryPlusBuilder {
    #[signal]
    fn optimization_started(target_name: GString);

    #[signal]
    fn optimization_progress(progress: f32, stage: GString);

    #[signal]
    fn optimization_completed(mesh_res: Gd<GeometryPlusMesh>);

    #[signal]
    fn optimization_failed(reason: GString);

    #[func]
    pub fn build_from_array_mesh_sync(
        &mut self,
        source_mesh: Gd<ArrayMesh>,
        settings: Option<Gd<GeometryPlusSettings>>,
    ) -> Option<Gd<GeometryPlusMesh>> {
        let cfg = settings.unwrap_or_else(GeometryPlusSettings::new_gd);
        let cfg_bind = cfg.bind();
        let meshlet_cfg = MeshletConfig {
            max_vertices: cfg_bind.max_meshlet_vertices.clamp(16, 256) as usize,
            max_triangles: cfg_bind.max_meshlet_triangles.clamp(16, 256) as usize,
            auto_cluster_size: true,
        };
        drop(cfg_bind);

        let (surfaces, materials) = extract_surfaces_from_array_mesh(&source_mesh);
        if surfaces.is_empty() {
            self.base_mut().emit_signal(
                "optimization_failed",
                &[GString::from("Source ArrayMesh has no triangle surfaces").to_variant()],
            );
            return None;
        }

        let start = Instant::now();
        let (validated, report) = validate_and_optimize_surfaces(&surfaces);
        if validated.is_empty() {
            self.base_mut().emit_signal(
                "optimization_failed",
                &[GString::from("Mesh contains no valid non-degenerate triangles").to_variant()],
            );
            return None;
        }

        let settings_bytes = [
            meshlet_cfg.max_vertices as u8,
            meshlet_cfg.max_triangles as u8,
        ];
        let hash = hash_mesh_and_settings(&validated, PLUGIN_VERSION, &settings_bytes);
        let hierarchy = build_cluster_hierarchy(&validated, meshlet_cfg, 6);
        let material_names: Vec<String> = surfaces.iter().map(|s| s.material_name.clone()).collect();
        let gplus_bytes = match serialize_gplus(&GplusResourceData {
            format_version: 1,
            source_hash: hash,
            hierarchy: hierarchy.clone(),
            material_names,
        }) {
            Ok(b) => b,
            Err(e) => {
                self.base_mut()
                    .emit_signal("optimization_failed", &[GString::from(&e).to_variant()]);
                return None;
            }
        };
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

        let mut res = GeometryPlusMesh::new_gd();
        {
            let mut res_bind = res.bind_mut();
            res_bind.gplus_binary = PackedByteArray::from(gplus_bytes.as_slice());
            res_bind.source_hash_hex = GString::from(&hex_encode(&hash));
            res_bind.original_triangles = report.original_triangles as i64;
            res_bind.meshlet_count = hierarchy.meshlets.len() as i64;
            res_bind.lod_levels = hierarchy.max_lod_level as i32 + 1;
            res_bind.material_slots = materials;
            res_bind.preprocess_ms = elapsed_ms;
            res_bind.hierarchy_cache = Some(Arc::new(hierarchy));
        }
        self.base_mut()
            .emit_signal("optimization_completed", &[res.to_variant()]);
        Some(res)
    }

    #[func]
    pub fn start_build_async(
        &mut self,
        source_mesh: Gd<ArrayMesh>,
        settings: Option<Gd<GeometryPlusSettings>>,
        label: GString,
    ) -> bool {
        let cfg = settings.unwrap_or_else(GeometryPlusSettings::new_gd);
        let cfg_bind = cfg.bind();
        let meshlet_cfg = MeshletConfig {
            max_vertices: cfg_bind.max_meshlet_vertices.clamp(16, 256) as usize,
            max_triangles: cfg_bind.max_meshlet_triangles.clamp(16, 256) as usize,
            auto_cluster_size: true,
        };
        drop(cfg_bind);

        let (surfaces, materials) = extract_surfaces_from_array_mesh(&source_mesh);
        if surfaces.is_empty() {
            self.base_mut().emit_signal(
                "optimization_failed",
                &[GString::from("Source ArrayMesh has no valid surfaces").to_variant()],
            );
            return false;
        }
        self.pending_materials = materials;

        let state = Arc::new(Mutex::new(AsyncBuildState {
            progress: 0.05,
            finished: false,
            cancelled: false,
            error: None,
            result_bytes: None,
            source_hash_hex: String::new(),
            original_tris: 0,
            meshlet_count: 0,
            lod_levels: 0,
            preprocess_ms: 0.0,
        }));
        self.async_state = Some(Arc::clone(&state));
        self.base_mut()
            .emit_signal("optimization_started", &[label.to_variant()]);

        thread::spawn(move || {
            let start = Instant::now();
            let (validated, report) = validate_and_optimize_surfaces(&surfaces);
            if let Ok(mut s) = state.lock() {
                if s.cancelled {
                    s.finished = true;
                    return;
                }
                s.progress = 0.35;
            }
            if validated.is_empty() {
                if let Ok(mut s) = state.lock() {
                    s.error = Some("No valid triangles after mesh validation".to_string());
                    s.finished = true;
                }
                return;
            }
            let hash = hash_mesh_and_settings(&validated, PLUGIN_VERSION, &[meshlet_cfg.max_vertices as u8]);
            let hierarchy = build_cluster_hierarchy(&validated, meshlet_cfg, 6);
            if let Ok(mut s) = state.lock() {
                if s.cancelled {
                    s.finished = true;
                    return;
                }
                s.progress = 0.78;
            }
            let material_names: Vec<String> =
                surfaces.iter().map(|s| s.material_name.clone()).collect();
            let encoded = serialize_gplus(&GplusResourceData {
                format_version: 1,
                source_hash: hash,
                hierarchy: hierarchy.clone(),
                material_names,
            });
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            if let Ok(mut s) = state.lock() {
                match encoded {
                    Ok(bytes) => {
                        s.result_bytes = Some(bytes);
                        s.source_hash_hex = hex_encode(&hash);
                        s.original_tris = report.original_triangles as i64;
                        s.meshlet_count = hierarchy.meshlets.len() as i64;
                        s.lod_levels = hierarchy.max_lod_level as i32 + 1;
                        s.preprocess_ms = elapsed_ms;
                        s.progress = 1.0;
                    }
                    Err(err) => s.error = Some(err),
                }
                s.finished = true;
            }
        });
        true
    }

    #[func]
    pub fn cancel_async(&mut self) {
        if let Some(ref st) = self.async_state {
            if let Ok(mut s) = st.lock() {
                s.cancelled = true;
            }
        }
    }

    #[func]
    pub fn poll_async(&mut self) -> bool {
        let Some(ref st) = self.async_state else {
            return false;
        };
        let snapshot = st.lock().ok().map(|s| {
            (
                s.progress,
                s.finished,
                s.cancelled,
                s.error.clone(),
                s.result_bytes.clone(),
                s.source_hash_hex.clone(),
                s.original_tris,
                s.meshlet_count,
                s.lod_levels,
                s.preprocess_ms,
            )
        });
        let Some((
            progress,
            finished,
            cancelled,
            error,
            result_bytes,
            hash_hex,
            orig_tris,
            meshlet_count,
            lod_levels,
            preprocess_ms,
        )) = snapshot
        else {
            return false;
        };

        self.base_mut().emit_signal(
            "optimization_progress",
            &[progress.to_variant(), GString::from("Building HLOD").to_variant()],
        );

        if !finished {
            return false;
        }
        self.async_state = None;

        if cancelled {
            self.base_mut().emit_signal(
                "optimization_failed",
                &[GString::from("Cancelled by user").to_variant()],
            );
            return true;
        }
        if let Some(err) = error {
            self.base_mut()
                .emit_signal("optimization_failed", &[GString::from(&err).to_variant()]);
            return true;
        }
        if let Some(bytes) = result_bytes {
            let mut res = GeometryPlusMesh::new_gd();
            {
                let mut rb = res.bind_mut();
                rb.gplus_binary = PackedByteArray::from(bytes.as_slice());
                rb.source_hash_hex = GString::from(&hash_hex);
                rb.original_triangles = orig_tris;
                rb.meshlet_count = meshlet_count;
                rb.lod_levels = lod_levels;
                rb.material_slots = self.pending_materials.clone();
                rb.preprocess_ms = preprocess_ms;
            }
            self.base_mut()
                .emit_signal("optimization_completed", &[res.to_variant()]);
        }
        true
    }
}

/// Runtime node rendering a GeometryPlusMesh seamlessly using Compatibility or GPU-Driven backend.
#[derive(GodotClass)]
#[class(base=Node3D, init)]
pub struct GeometryPlusInstance3D {
    base: Base<Node3D>,

    #[export]
    pub geometry_mesh: Option<Gd<GeometryPlusMesh>>,

    #[export]
    pub settings: Option<Gd<GeometryPlusSettings>>,

    #[export]
    pub enabled: bool,

    #[var]
    pub last_visible_triangles: i64,

    #[var]
    pub last_visible_meshlets: i64,

    mesh_instance: Option<Gd<MeshInstance3D>>,
    previous_groups: HashSet<u32>,
    last_camera_pos: Vec3,
}

#[godot_api]
impl INode3D for GeometryPlusInstance3D {
    fn ready(&mut self) {
        self.enabled = true;
        let mi = MeshInstance3D::new_alloc();
        self.base_mut().add_child(&mi);
        self.mesh_instance = Some(mi);
    }

    fn process(&mut self, _delta: f64) {
        if !self.enabled {
            return;
        }
        self.update_lod_for_active_camera();
    }
}

#[godot_api]
impl GeometryPlusInstance3D {
    #[func]
    pub fn update_lod_for_active_camera(&mut self) {
        let Some(viewport) = self.base().get_viewport() else {
            return;
        };
        let Some(cam) = viewport.get_camera_3d() else {
            return;
        };
        let cam_world = cam.get_global_position();
        let inv_xform = self.base().get_global_transform().affine_inverse();
        let cam_local_gd = inv_xform * cam_world;
        let cam_local = Vec3::new(cam_local_gd.x, cam_local_gd.y, cam_local_gd.z);

        // Skip rebuild if camera moved < 5cm
        if cam_local.distance_squared(self.last_camera_pos) < 0.0025 && self.last_visible_meshlets > 0 {
            return;
        }
        self.last_camera_pos = cam_local;

        let (err_px, hyst_px, frustum_cull) = if let Some(ref s) = self.settings {
            let sb = s.bind();
            (sb.error_threshold_px, sb.lod_hysteresis_px, sb.enable_frustum_culling)
        } else {
            (1.5, 0.25, true)
        };

        let Some(mut gp_mesh) = self.geometry_mesh.clone() else {
            return;
        };
        let (hierarchy_opt, materials) = {
            let mut mb = gp_mesh.bind_mut();
            (mb.ensure_hierarchy(), mb.material_slots.clone())
        };
        let Some(hierarchy) = hierarchy_opt else {
            return;
        };

        let vp_size = viewport.get_visible_rect().size;
        let fov_rad = (cam.get_fov() as f32).to_radians();
        let proj_scale = (vp_size.y.max(480.0) * 0.5) / (fov_rad * 0.5).tan().max(0.1);

        // Build conservative view-projection in local space
        let cam_xf = inv_xform * cam.get_global_transform();
        let view = gd_transform_to_mat4(cam_xf).inverse();
        let aspect = (vp_size.x / vp_size.y.max(1.0)).max(0.1);
        let proj = Mat4::perspective_rh(fov_rad, aspect, cam.get_near() as f32, cam.get_far() as f32);
        let view_proj = proj * view;

        let batch = build_compatibility_cut_batch(
            &hierarchy,
            cam_local,
            view_proj,
            proj_scale,
            err_px,
            hyst_px,
            frustum_cull,
            Some(&self.previous_groups),
        );
        self.previous_groups = batch.selected_groups;
        self.last_visible_triangles = batch.active_triangles as i64;
        self.last_visible_meshlets = batch.active_meshlets as i64;

        let mut array_mesh = ArrayMesh::new_gd();
        for (surf_slot, surf) in batch.surfaces.iter().enumerate() {
            let mut arrays = VariantArray::new();
            arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());

            let mut pos_arr = PackedVector3Array::new();
            let mut norm_arr = PackedVector3Array::new();
            let mut uv_arr = PackedVector2Array::new();
            let mut col_arr = PackedColorArray::new();
            let mut idx_arr = PackedInt32Array::new();

            for v in &surf.vertices {
                pos_arr.push(Vector3::new(v.position.x, v.position.y, v.position.z));
                norm_arr.push(Vector3::new(v.normal.x, v.normal.y, v.normal.z));
                uv_arr.push(Vector2::new(v.uv.x, v.uv.y));
                col_arr.push(Color::from_rgba(v.color.x, v.color.y, v.color.z, v.color.w));
            }
            for &i in &surf.indices {
                idx_arr.push(i as i32);
            }

            arrays.set(ArrayType::VERTEX.ord() as usize, &pos_arr.to_variant());
            arrays.set(ArrayType::NORMAL.ord() as usize, &norm_arr.to_variant());
            arrays.set(ArrayType::TEX_UV.ord() as usize, &uv_arr.to_variant());
            arrays.set(ArrayType::COLOR.ord() as usize, &col_arr.to_variant());
            arrays.set(ArrayType::INDEX.ord() as usize, &idx_arr.to_variant());

            array_mesh.add_surface_from_arrays(Mesh::PRIMITIVE_TRIANGLES, &arrays);
            let mat_idx = surf.material_index as usize;
            if let Some(mat) = materials.get(mat_idx) {
                array_mesh.surface_set_material(surf_slot as i32, &mat);
            }
        }

        if let Some(ref mut mi) = self.mesh_instance {
            mi.set_mesh(&array_mesh);
        }
    }
}

/// Hardware Capability & Rendering Backend Coordinator.
#[derive(GodotClass)]
#[class(base=Node, init)]
pub struct GeometryPlusManager {
    base: Base<Node>,
    capabilities: GpuCapabilities,
    active_backend: ActiveBackend,
    fallback_reason: Option<String>,
}

#[godot_api]
impl GeometryPlusManager {
    #[signal]
    fn rendering_backend_changed(backend_name: GString, fallback_reason: GString);

    #[func]
    pub fn probe_capabilities(&mut self) -> GString {
        let rs = RenderingServer::singleton();
        let os = Os::singleton();
        let adapter_name = rs.get_video_adapter_name().to_string();
        let vendor = rs.get_video_adapter_vendor().to_string();
        let rd = rs.get_rendering_device();
        let has_rd = rd.is_some();

        let lower = format!("{adapter_name} {vendor}").to_lowercase();
        let is_low_end = lower.contains("intel")
            || lower.contains("uhd")
            || lower.contains("hd graphics")
            || lower.contains("vega")
            || lower.contains("llvmpipe")
            || !has_rd;

        self.capabilities = GpuCapabilities {
            renderer_name: if has_rd {
                "RenderingDevice (Vulkan/D3D12/Metal)".to_string()
            } else {
                "Compatibility (OpenGL)".to_string()
            },
            device_name: if adapter_name.is_empty() {
                os.get_name().to_string()
            } else {
                adapter_name
            },
            is_integrated_or_low_end: is_low_end,
            has_rendering_device: has_rd,
            supports_compute: has_rd,
            supports_indirect_draw: has_rd,
            supports_64bit_atomics: false,
            vram_budget_mb: if is_low_end { 128 } else { 512 },
        };
        GString::from(&format!(
            "{} | {} | Low-End: {}",
            self.capabilities.device_name,
            self.capabilities.renderer_name,
            self.capabilities.is_integrated_or_low_end
        ))
    }

    #[func]
    pub fn apply_render_mode(&mut self, mode_id: i32) -> GString {
        let mode = match mode_id {
            1 => RenderMode::Compatibility,
            2 => RenderMode::GpuDriven,
            _ => RenderMode::Automatic,
        };
        let (backend, reason) = self.capabilities.select_backend(mode);
        self.active_backend = backend;
        self.fallback_reason = reason.clone();

        let name = match backend {
            ActiveBackend::Compatibility => "Compatibility",
            ActiveBackend::GpuDriven => "GPU-Driven",
        };
        let reason_str = reason.unwrap_or_default();
        self.base_mut().emit_signal(
            "rendering_backend_changed",
            &[
                GString::from(name).to_variant(),
                GString::from(&reason_str).to_variant(),
            ],
        );
        GString::from(name)
    }

    #[func]
    pub fn get_active_backend_name(&self) -> GString {
        match self.active_backend {
            ActiveBackend::Compatibility => GString::from("Compatibility"),
            ActiveBackend::GpuDriven => GString::from("GPU-Driven"),
        }
    }

    #[func]
    pub fn get_fallback_reason(&self) -> GString {
        GString::from(self.fallback_reason.as_deref().unwrap_or(""))
    }

    #[func]
    pub fn is_gpu_driven_supported(&self) -> bool {
        self.capabilities.can_use_gpu_driven()
    }
}

/// Streaming residency manager exposed to GDScript & editor dock.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct GeometryPlusStreamManager {
    base: Base<Node>,
    inner: StreamPageManager,
}

#[godot_api]
impl INode for GeometryPlusStreamManager {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            inner: StreamPageManager::new(256 * 1024 * 1024),
        }
    }
}

#[godot_api]
impl GeometryPlusStreamManager {
    #[signal]
    fn geometry_streaming_state_changed(resident_mb: f32, budget_mb: f32, pending_pages: i32);

    #[func]
    pub fn set_memory_preset(&mut self, preset_id: i32, custom_mb: i32) {
        let preset = match preset_id {
            0 => MemoryBudgetPreset::Low128Mb,
            1 => MemoryBudgetPreset::Balanced256Mb,
            2 => MemoryBudgetPreset::High512Mb,
            3 => MemoryBudgetPreset::Ultra1Gb,
            4 => MemoryBudgetPreset::Custom,
            _ => MemoryBudgetPreset::Automatic,
        };
        let bytes = preset.budget_bytes(custom_mb.max(16) as usize);
        self.inner.set_budget_bytes(bytes);
        self.emit_stats();
    }

    #[func]
    pub fn install_dummy_or_raw_page(&mut self, page_id: i32, is_root: bool, data: PackedByteArray) {
        self.inner.install_page(GeometryPage {
            page_id: page_id.max(0) as u32,
            is_root_fallback: is_root,
            byte_size: data.len(),
            last_used_frame: 0,
            data: data.to_vec(),
        });
        self.emit_stats();
    }

    #[func]
    pub fn get_resident_bytes(&self) -> i64 {
        self.inner.stats().resident_bytes as i64
    }

    #[func]
    pub fn get_budget_bytes(&self) -> i64 {
        self.inner.stats().budget_bytes as i64
    }

    fn emit_stats(&mut self) {
        let st = self.inner.stats();
        let res_mb = st.resident_bytes as f32 / (1024.0 * 1024.0);
        let bud_mb = st.budget_bytes as f32 / (1024.0 * 1024.0);
        self.base_mut().emit_signal(
            "geometry_streaming_state_changed",
            &[
                res_mb.to_variant(),
                bud_mb.to_variant(),
                (st.pending_requests as i32).to_variant(),
            ],
        );
    }
}

/// Adaptive frame-rate & telemetry monitor.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct GeometryPlusPerformanceMonitor {
    base: Base<Node>,
    controller: AdaptiveController,
}

#[godot_api]
impl INode for GeometryPlusPerformanceMonitor {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            controller: AdaptiveController::new(AdaptiveConfig::default()),
        }
    }
}

#[godot_api]
impl GeometryPlusPerformanceMonitor {
    #[func]
    pub fn configure(&mut self, enabled: bool, target_fps: f32) {
        self.controller.set_config(AdaptiveConfig {
            enabled,
            target_fps,
            ..AdaptiveConfig::default()
        });
    }

    #[func]
    pub fn record_frame_sample(
        &mut self,
        dt_sec: f32,
        cpu_ms: f32,
        visible_triangles: i64,
        visible_clusters: i32,
        draw_calls: i32,
    ) -> f32 {
        self.controller.record_frame(
            dt_sec,
            FrameSample {
                cpu_ms,
                gpu_ms: None,
                visible_triangles: visible_triangles.max(0) as u64,
                visible_clusters: visible_clusters.max(0) as u32,
                draw_calls: draw_calls.max(0) as u32,
            },
        )
    }

    #[func]
    pub fn get_average_fps(&self) -> f32 {
        self.controller.average_fps()
    }

    #[func]
    pub fn get_one_percent_low_fps(&self) -> f32 {
        self.controller.one_percent_low_fps()
    }
}

/// Editor/runtime debug overlay drawer (bounding spheres & LOD tint helpers).
#[derive(GodotClass)]
#[class(base=Node3D, init)]
pub struct GeometryPlusDebugRenderer {
    base: Base<Node3D>,

    #[export]
    #[init(val = 0)] // 0=Off, 1=LOD Colors, 2=Bounding Spheres
    pub debug_mode: i32,

    imm_instance: Option<Gd<MeshInstance3D>>,
}

#[godot_api]
impl INode3D for GeometryPlusDebugRenderer {
    fn ready(&mut self) {
        let mut imm = ImmediateMesh::new_gd();
        imm.clear_surfaces();
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_mesh(&imm);
        let mut mat = StandardMaterial3D::new_gd();
        mat.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
        mat.set_flag(godot::classes::base_material_3d::Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        mi.set_material_override(&mat);
        self.base_mut().add_child(&mi);
        self.imm_instance = Some(mi);
    }
}

#[godot_api]
impl GeometryPlusDebugRenderer {
    #[func]
    pub fn draw_meshlet_bounds(&mut self, mut gp_mesh: Gd<GeometryPlusMesh>, max_spheres: i32) {
        let Some(ref mut mi) = self.imm_instance else {
            return;
        };
        let Some(mut mesh_res) = mi.get_mesh().and_then(|m| m.try_cast::<ImmediateMesh>().ok())
        else {
            return;
        };
        mesh_res.clear_surfaces();
        if self.debug_mode == 0 {
            return;
        }
        let hierarchy_opt = gp_mesh.bind_mut().ensure_hierarchy();
        let Some(hierarchy) = hierarchy_opt else {
            return;
        };

        mesh_res.surface_begin(Mesh::PRIMITIVE_LINES);
        for m in hierarchy.meshlets.iter().take(max_spheres.max(1) as usize) {
            let c = m.bounds.center;
            let r = m.bounds.radius.max(0.05);
            let col = match m.lod_level {
                0 => Color::from_rgb(0.22, 0.74, 0.97),
                1 => Color::from_rgb(0.20, 0.83, 0.60),
                2 => Color::from_rgb(0.98, 0.75, 0.14),
                _ => Color::from_rgb(0.97, 0.44, 0.44),
            };
            mesh_res.surface_set_color(col);
            let segs = 12;
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                mesh_res.surface_add_vertex(Vector3::new(
                    c.x + a0.cos() * r,
                    c.y,
                    c.z + a0.sin() * r,
                ));
                mesh_res.surface_add_vertex(Vector3::new(
                    c.x + a1.cos() * r,
                    c.y,
                    c.z + a1.sin() * r,
                ));
            }
        }
        mesh_res.surface_end();
    }
}

fn extract_surfaces_from_array_mesh(
    mesh: &Gd<ArrayMesh>,
) -> (Vec<SurfaceInput>, Array<Gd<Material>>) {
    let surf_count = mesh.get_surface_count();
    let mut surfaces = Vec::with_capacity(surf_count as usize);
    let mut materials = Array::new();

    for s in 0..surf_count {
        let arrays = mesh.surface_get_arrays(s);
        let verts_v = arrays.get(ArrayType::VERTEX.ord() as usize);
        let Some(verts_var) = verts_v else {
            continue;
        };
        let pos_arr: PackedVector3Array = verts_var.to();
        if pos_arr.is_empty() {
            continue;
        }
        let norm_arr: PackedVector3Array = arrays
            .get(ArrayType::NORMAL.ord() as usize)
            .map(|v| v.to())
            .unwrap_or_default();
        let uv_arr: PackedVector2Array = arrays
            .get(ArrayType::TEX_UV.ord() as usize)
            .map(|v| v.to())
            .unwrap_or_default();
        let col_arr: PackedColorArray = arrays
            .get(ArrayType::COLOR.ord() as usize)
            .map(|v| v.to())
            .unwrap_or_default();
        let idx_arr: PackedInt32Array = arrays
            .get(ArrayType::INDEX.ord() as usize)
            .map(|v| v.to())
            .unwrap_or_default();

        let mut vertices = Vec::with_capacity(pos_arr.len());
        for i in 0..pos_arr.len() {
            let p = pos_arr[i];
            let n = if i < norm_arr.len() {
                norm_arr[i]
            } else {
                Vector3::UP
            };
            let uv = if i < uv_arr.len() {
                uv_arr[i]
            } else {
                Vector2::ZERO
            };
            let c = if i < col_arr.len() {
                col_arr[i]
            } else {
                Color::WHITE
            };
            vertices.push(Vertex {
                position: Vec3::new(p.x, p.y, p.z),
                normal: Vec3::new(n.x, n.y, n.z),
                tangent: Vec4::new(1.0, 0.0, 0.0, 1.0),
                uv: Vec2::new(uv.x, uv.y),
                color: Vec4::new(c.r, c.g, c.b, c.a),
            });
        }

        let indices: Vec<u32> = idx_arr.as_slice().iter().map(|&i| i.max(0) as u32).collect();
        let mat_opt = mesh.surface_get_material(s);
        let mat_name = mat_opt
            .as_ref()
            .map(|m| m.get_name().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("surface_{s}"));
        if let Some(mat) = mat_opt {
            materials.push(&mat);
        }

        surfaces.push(SurfaceInput {
            material_index: s as u32,
            material_name: mat_name,
            vertices,
            indices,
        });
    }

    (surfaces, materials)
}

fn gd_transform_to_mat4(xf: Transform3D) -> Mat4 {
    let b = xf.basis;
    let o = xf.origin;
    Mat4::from_cols(
        Vec4::new(b.rows[0].x, b.rows[1].x, b.rows[2].x, 0.0),
        Vec4::new(b.rows[0].y, b.rows[1].y, b.rows[2].y, 0.0),
        Vec4::new(b.rows[0].z, b.rows[1].z, b.rows[2].z, 0.0),
        Vec4::new(o.x, o.y, o.z, 1.0),
    )
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xf) as usize] as char);
    }
    out
}

// Keep unused imports clean for ResourceSaver / RenderingDevice helpers
#[allow(dead_code)]
fn _ensure_rid_cleanup(rd: &mut Gd<RenderingDevice>, rid: Rid) {
    if rid.is_valid() {
        rd.free_rid(rid);
    }
}

#[allow(dead_code)]
fn _save_tres(res: &Gd<Resource>, path: &str) {
    let mut saver = ResourceSaver::singleton();
    let _ = saver.save(res, &GString::from(path));
}
