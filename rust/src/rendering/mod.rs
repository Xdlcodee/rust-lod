use crate::culling::Frustum;
use crate::geometry::Vertex;
use crate::hierarchy::LodHierarchy;
use glam::{Mat4, Vec3};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    Automatic,
    Compatibility,
    GpuDriven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveBackend {
    Compatibility,
    GpuDriven,
}

#[derive(Clone, Debug)]
pub struct GpuCapabilities {
    pub renderer_name: String,
    pub device_name: String,
    pub is_integrated_or_low_end: bool,
    pub has_rendering_device: bool,
    pub supports_compute: bool,
    pub supports_indirect_draw: bool,
    pub supports_64bit_atomics: bool,
    pub vram_budget_mb: usize,
}

impl Default for GpuCapabilities {
    fn default() -> Self {
        Self {
            renderer_name: "Compatibility".to_string(),
            device_name: "Unknown".to_string(),
            is_integrated_or_low_end: true,
            has_rendering_device: false,
            supports_compute: false,
            supports_indirect_draw: false,
            supports_64bit_atomics: false,
            vram_budget_mb: 128,
        }
    }
}

impl GpuCapabilities {
    pub fn can_use_gpu_driven(&self) -> bool {
        self.has_rendering_device && self.supports_compute && self.supports_indirect_draw
    }

    pub fn select_backend(&self, requested: RenderMode) -> (ActiveBackend, Option<String>) {
        match requested {
            RenderMode::Compatibility => (ActiveBackend::Compatibility, None),
            RenderMode::GpuDriven => {
                if self.can_use_gpu_driven() {
                    (ActiveBackend::GpuDriven, None)
                } else {
                    (
                        ActiveBackend::Compatibility,
                        Some(format!(
                            "GPU-Driven fallback to Compatibility: renderer='{}', compute={}, indirect={}",
                            self.renderer_name, self.supports_compute, self.supports_indirect_draw
                        )),
                    )
                }
            }
            RenderMode::Automatic => {
                if self.can_use_gpu_driven() && !self.is_integrated_or_low_end {
                    (ActiveBackend::GpuDriven, None)
                } else {
                    (ActiveBackend::Compatibility, None)
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuiltSurfaceGeometry {
    pub material_index: u32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct CompatibilityCutBatch {
    pub surfaces: Vec<BuiltSurfaceGeometry>,
    pub active_meshlets: usize,
    pub active_triangles: usize,
    pub selected_groups: HashSet<u32>,
}

/// Evaluates the LOD DAG on CPU, frustum-culls active meshlets, and batches them
/// into minimal per-material surfaces for Godot's native ArrayMesh pipeline.
pub fn build_compatibility_cut_batch(
    hierarchy: &LodHierarchy,
    camera_pos: Vec3,
    view_proj: Mat4,
    projection_scale: f32,
    error_threshold_px: f32,
    hysteresis_margin_px: f32,
    enable_frustum_cull: bool,
    previous_groups: Option<&HashSet<u32>>,
) -> CompatibilityCutBatch {
    if hierarchy.meshlets.is_empty() {
        return CompatibilityCutBatch {
            surfaces: Vec::new(),
            active_meshlets: 0,
            active_triangles: 0,
            selected_groups: HashSet::new(),
        };
    }

    let selected_ids = hierarchy.select_lod_cut(
        camera_pos,
        projection_scale,
        error_threshold_px,
        hysteresis_margin_px,
        previous_groups,
    );

    let frustum = Frustum::from_view_projection(view_proj);
    let mut by_material: HashMap<u32, (Vec<Vertex>, Vec<u32>, HashMap<u32, u32>)> = HashMap::new();
    let mut active_meshlets = 0usize;
    let mut active_triangles = 0usize;
    let mut selected_groups = HashSet::new();

    for mid in selected_ids {
        let Some(m) = hierarchy.meshlets.get(mid as usize) else {
            continue;
        };
        if enable_frustum_cull && !frustum.intersects_sphere(m.bounds) {
            continue;
        }
        active_meshlets += 1;
        active_triangles += m.triangle_count();
        if let Some(pg) = m.parent_node {
            selected_groups.insert(pg);
        }

        let entry = by_material
            .entry(m.material_index)
            .or_insert_with(|| (Vec::new(), Vec::new(), HashMap::new()));

        for &li in &m.local_indices {
            let global_vi = m.local_vertices[li as usize];
            let local_out = *entry.2.entry(global_vi).or_insert_with(|| {
                let idx = entry.0.len() as u32;
                entry.0.push(hierarchy.vertices[global_vi as usize]);
                idx
            });
            entry.1.push(local_out);
        }
    }

    let mut mat_keys: Vec<u32> = by_material.keys().copied().collect();
    mat_keys.sort_unstable();
    let surfaces = mat_keys
        .into_iter()
        .filter_map(|mat_idx| {
            let (vertices, indices, _) = by_material.remove(&mat_idx)?;
            if indices.is_empty() {
                None
            } else {
                Some(BuiltSurfaceGeometry {
                    material_index: mat_idx,
                    vertices,
                    indices,
                })
            }
        })
        .collect();

    CompatibilityCutBatch {
        surfaces,
        active_meshlets,
        active_triangles,
        selected_groups,
    }
}
