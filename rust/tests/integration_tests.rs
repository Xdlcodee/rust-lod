use geometry_plus::compression::{compress_vertices, decompress_vertices};
use geometry_plus::geometry::{
    hash_mesh_and_settings, validate_and_optimize_surfaces, SurfaceInput, Vertex,
};
use geometry_plus::hierarchy::{build_cluster_hierarchy, qem::simplify_with_locked_boundaries};
use geometry_plus::meshlets::{
    build_meshlets, GpuCullUniforms, GpuDrawIndirectCommand, GpuHierarchyNode, GpuMeshlet,
    MeshletConfig,
};
use geometry_plus::performance::{AdaptiveConfig, AdaptiveController, BenchmarkRecord, FrameSample};
use geometry_plus::rendering::{
    build_compatibility_cut_batch, ActiveBackend, GpuCapabilities, RenderMode,
};
use geometry_plus::serialization::{deserialize_gplus, serialize_gplus, GplusResourceData};
use geometry_plus::streaming::{GeometryPage, MemoryBudgetPreset, StreamPageManager};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashSet;

fn make_grid_surface(nx: usize, nz: usize, mat_index: u32, offset_x: f32) -> SurfaceInput {
    let mut vertices = Vec::with_capacity((nx + 1) * (nz + 1));
    let mut indices = Vec::with_capacity(nx * nz * 6);
    for z in 0..=nz {
        for x in 0..=nx {
            let fx = x as f32 * 0.25 + offset_x;
            let fz = z as f32 * 0.25;
            let fy = (fx * 0.8).sin() * (fz * 0.7).cos() * 0.5;
            vertices.push(Vertex {
                position: Vec3::new(fx, fy, fz),
                normal: Vec3::Y,
                tangent: Vec4::new(1.0, 0.0, 0.0, 1.0),
                uv: Vec2::new(x as f32 / nx as f32, z as f32 / nz as f32),
                color: Vec4::ONE,
            });
        }
    }
    for z in 0..nz {
        for x in 0..nx {
            let i0 = (z * (nx + 1) + x) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + (nx + 1) as u32;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }
    SurfaceInput {
        material_index: mat_index,
        material_name: format!("mat_{mat_index}"),
        vertices,
        indices,
    }
}

#[test]
fn test_empty_and_malformed_geometry_handling() {
    let (empty_mesh, empty_rep) = validate_and_optimize_surfaces(&[]);
    assert!(empty_mesh.is_empty());
    assert_eq!(empty_rep.valid_triangles, 0);

    let malformed = SurfaceInput {
        material_index: 0,
        material_name: "bad".into(),
        vertices: vec![
            Vertex {
                position: Vec3::new(f32::NAN, 0.0, 0.0),
                ..Default::default()
            },
            Vertex {
                position: Vec3::new(1.0, 0.0, 0.0),
                ..Default::default()
            },
            Vertex {
                position: Vec3::new(2.0, 0.0, 0.0), // collinear with sanitized (0,0,0) and (1,0,0)
                ..Default::default()
            },
        ],
        indices: vec![0, 1, 2, 0, 0, 1, 99, 1, 2],
    };
    let (clean, rep) = validate_and_optimize_surfaces(&[malformed]);
    assert!(clean.is_empty());
    assert!(rep.degenerate_removed >= 3);
    assert!(rep.non_finite_sanitized >= 1);
}

#[test]
fn test_meshlet_limits_and_multi_surface_preservation() {
    let s0 = make_grid_surface(24, 24, 0, 0.0);
    let s1 = make_grid_surface(24, 24, 1, 10.0);
    let (mesh, rep) = validate_and_optimize_surfaces(&[s0, s1]);
    assert_eq!(rep.surface_count, 2);
    assert_eq!(mesh.surfaces.len(), 2);

    let cfg = MeshletConfig::default();
    let out = build_meshlets(&mesh, cfg, 0);
    assert!(!out.meshlets.is_empty());

    let mut seen_mats = HashSet::new();
    for m in &out.meshlets {
        assert!(m.vertex_count() <= 64);
        assert!(m.triangle_count() <= 124);
        assert!(m.triangle_count() > 0);
        for &li in &m.local_indices {
            assert!((li as usize) < m.local_vertices.len());
        }
        for &gv in &m.local_vertices {
            assert!((gv as usize) < mesh.vertices.len());
        }
        seen_mats.insert(m.material_index);
    }
    assert!(seen_mats.contains(&0));
    assert!(seen_mats.contains(&1));
}

#[test]
fn test_boundary_locked_simplification_preserves_edges() {
    let surf = make_grid_surface(10, 10, 0, 0.0);
    let (mesh, _) = validate_and_optimize_surfaces(&[surf]);

    let mut locked = HashSet::new();
    for (idx, v) in mesh.vertices.iter().enumerate() {
        if v.position.x == 0.0 || v.position.z == 0.0 {
            locked.insert(idx as u32);
        }
    }
    let locked_positions: Vec<Vec3> = locked
        .iter()
        .map(|&i| mesh.vertices[i as usize].position)
        .collect();

    let simplified = simplify_with_locked_boundaries(
        &mesh.vertices,
        &mesh.indices,
        &mesh.triangle_materials,
        &locked,
        mesh.triangle_count() / 2,
    );
    assert!(simplified.indices.len() / 3 < mesh.triangle_count());
    for pos in locked_positions {
        assert!(
            simplified
                .vertices
                .iter()
                .any(|v| v.position.distance_squared(pos) < 1e-8),
            "Locked boundary vertex at {pos:?} was moved or removed"
        );
    }
}

#[test]
fn test_hierarchy_monotonic_errors_and_valid_cuts() {
    let surf = make_grid_surface(30, 30, 0, 0.0);
    let (mesh, _) = validate_and_optimize_surfaces(&[surf]);
    let hierarchy = build_cluster_hierarchy(&mesh, MeshletConfig::default(), 5);
    assert!(hierarchy.validate().is_ok());
    assert!(hierarchy.max_lod_level >= 1);

    let near_cut = hierarchy.select_lod_cut(Vec3::new(3.0, 2.0, 3.0), 900.0, 1.0, 0.2, None);
    let far_cut = hierarchy.select_lod_cut(Vec3::new(3.0, 200.0, 3.0), 900.0, 1.0, 0.2, None);
    assert!(!near_cut.is_empty());
    assert!(!far_cut.is_empty());

    let near_tris: usize = near_cut
        .iter()
        .map(|&id| hierarchy.meshlets[id as usize].triangle_count())
        .sum();
    let far_tris: usize = far_cut
        .iter()
        .map(|&id| hierarchy.meshlets[id as usize].triangle_count())
        .sum();
    assert!(far_tris <= near_tris);
}

#[test]
fn test_gpu_struct_alignment_and_sizes() {
    assert_eq!(std::mem::size_of::<GpuMeshlet>(), 64);
    assert_eq!(std::mem::size_of::<GpuHierarchyNode>(), 48);
    assert_eq!(std::mem::size_of::<GpuDrawIndirectCommand>(), 16);
    assert_eq!(std::mem::size_of::<GpuCullUniforms>(), 160);
}

#[test]
fn test_compression_and_gplus_serialization_and_corruption_resilience() {
    let surf = make_grid_surface(16, 16, 0, 0.0);
    let (mesh, _) = validate_and_optimize_surfaces(&[surf]);
    let comp = compress_vertices(&mesh.vertices).expect("compress");
    let decomp = decompress_vertices(&comp).expect("decompress");
    assert_eq!(decomp.len(), mesh.vertices.len());

    let hierarchy = build_cluster_hierarchy(&mesh, MeshletConfig::default(), 4);
    let hash = hash_mesh_and_settings(&mesh, "0.1.0", &[64, 124]);
    let bytes = serialize_gplus(&GplusResourceData {
        format_version: 1,
        source_hash: hash,
        hierarchy: hierarchy.clone(),
        material_names: vec!["mat_0".to_string()],
    })
    .expect("serialize .gplus");

    let parsed = deserialize_gplus(&bytes).expect("deserialize .gplus");
    assert_eq!(parsed.source_hash, hash);
    assert_eq!(parsed.hierarchy.meshlets.len(), hierarchy.meshlets.len());

    // Corrupt a payload byte -> must fail cleanly with Err, never panic
    let mut corrupted = bytes.clone();
    let last = corrupted.len() - 1;
    corrupted[last] ^= 0xFF;
    assert!(deserialize_gplus(&corrupted).is_err());

    // Truncated input -> must fail cleanly
    assert!(deserialize_gplus(&bytes[..16]).is_err());
}

#[test]
fn test_streaming_budget_and_root_fallback_invariant() {
    let mut mgr = StreamPageManager::new(1024);
    mgr.install_page(GeometryPage {
        page_id: 0,
        is_root_fallback: true,
        byte_size: 512,
        last_used_frame: 1,
        data: vec![1; 512],
    });
    mgr.install_page(GeometryPage {
        page_id: 1,
        is_root_fallback: false,
        byte_size: 400,
        last_used_frame: 2,
        data: vec![2; 400],
    });
    mgr.install_page(GeometryPage {
        page_id: 2,
        is_root_fallback: false,
        byte_size: 400,
        last_used_frame: 3,
        data: vec![3; 400],
    });

    // Page 1 (LRU non-root) must be evicted; root page 0 must stay resident
    assert!(mgr.is_resident(0));
    assert!(!mgr.is_resident(1));
    assert!(mgr.is_resident(2));
    assert!(mgr.stats().resident_bytes <= 1024);
    assert_eq!(MemoryBudgetPreset::Low128Mb.budget_bytes(0), 128 * 1024 * 1024);
}

#[test]
fn test_gpu_fallback_and_compatibility_batching() {
    let caps = GpuCapabilities::default();
    let (backend, reason) = caps.select_backend(RenderMode::GpuDriven);
    assert_eq!(backend, ActiveBackend::Compatibility);
    assert!(reason.is_some());

    let surf = make_grid_surface(12, 12, 0, 0.0);
    let (mesh, _) = validate_and_optimize_surfaces(&[surf]);
    let hierarchy = build_cluster_hierarchy(&mesh, MeshletConfig::default(), 3);
    let vp = Mat4::perspective_rh(1.0, 1.77, 0.1, 500.0)
        * Mat4::look_at_rh(Vec3::new(1.5, 4.0, 12.0), Vec3::new(1.5, 0.0, 1.5), Vec3::Y);
    let batch = build_compatibility_cut_batch(
        &hierarchy,
        Vec3::new(1.5, 4.0, 12.0),
        vp,
        900.0,
        1.5,
        0.2,
        true,
        None,
    );
    assert!(!batch.surfaces.is_empty());
    assert!(batch.active_triangles > 0);
}

#[test]
fn test_adaptive_controller_and_benchmark_export() {
    let mut ctrl = AdaptiveController::new(AdaptiveConfig::default());
    let initial = ctrl.current_error_px();
    for _ in 0..30 {
        ctrl.record_frame(
            0.05,
            FrameSample {
                cpu_ms: 33.0,
                gpu_ms: None,
                visible_triangles: 100_000,
                visible_clusters: 900,
                draw_calls: 4,
            },
        );
    }
    assert!(ctrl.current_error_px() > initial);

    let rec = BenchmarkRecord {
        backend_label: "Compatibility".into(),
        avg_fps: 60.0,
        one_percent_low_fps: 52.0,
        avg_cpu_ms: 16.6,
        avg_gpu_ms: None,
        original_triangles: 120_000,
        rendered_triangles_avg: 34_000,
        draw_calls_avg: 3,
        cpu_memory_bytes: 1_048_576,
        estimated_gpu_memory_bytes: 2_097_152,
        preprocess_time_ms: 42.5,
        gplus_file_bytes: 512_000,
        scene_load_ms: 8.2,
    };
    assert!(rec.to_csv_row().contains("Compatibility"));
    assert!(rec.to_json().contains("\"estimated\""));
}
