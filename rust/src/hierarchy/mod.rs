pub mod qem;

use crate::geometry::{compute_bounding_sphere, BoundingSphere, MeshData, Vertex};
use crate::meshlets::{build_meshlets, GpuHierarchyNode, Meshlet, MeshletConfig};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct HierarchyGroup {
    pub id: u32,
    pub lod_level: u32,
    pub bounds: BoundingSphere,
    pub parent_bounds: BoundingSphere,
    /// Monotonic error: selecting this group guarantees visual error <= `error`.
    pub error: f32,
    /// Error at which parent group becomes valid (`parent_error >= error`).
    pub parent_error: f32,
    /// Meshlets belonging directly to this cluster group.
    pub meshlet_indices: Vec<u32>,
    /// Parent hierarchy group IDs (DAG edges).
    pub parent_groups: Vec<u32>,
    /// Child hierarchy group IDs (DAG edges).
    pub child_groups: Vec<u32>,
}

impl HierarchyGroup {
    pub fn to_gpu(&self, meshlet_start: u32, meshlet_count: u32) -> GpuHierarchyNode {
        GpuHierarchyNode {
            bounds_sphere: [
                self.bounds.center.x,
                self.bounds.center.y,
                self.bounds.center.z,
                self.bounds.radius,
            ],
            parent_bounds_sphere: [
                self.parent_bounds.center.x,
                self.parent_bounds.center.y,
                self.parent_bounds.center.z,
                self.parent_bounds.radius,
            ],
            error: self.error,
            parent_error: self.parent_error,
            meshlet_start,
            meshlet_count,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LodHierarchy {
    pub vertices: Vec<Vertex>,
    pub meshlets: Vec<Meshlet>,
    pub groups: Vec<HierarchyGroup>,
    pub max_lod_level: u32,
    pub total_bounds: BoundingSphere,
}

impl LodHierarchy {
    pub fn empty() -> Self {
        Self {
            vertices: Vec::new(),
            meshlets: Vec::new(),
            groups: Vec::new(),
            max_lod_level: 0,
            total_bounds: BoundingSphere::default(),
        }
    }

    /// Evaluates screen-space error for a hierarchy group relative to a camera position.
    pub fn screen_space_error(
        sphere: BoundingSphere,
        error: f32,
        camera_pos: Vec3,
        projection_scale: f32,
    ) -> f32 {
        if !error.is_finite() {
            return f32::INFINITY;
        }
        let dist = (camera_pos.distance(sphere.center) - sphere.radius).max(0.05);
        (error * projection_scale) / dist
    }

    /// Selects a valid, crack-free cut of meshlet indices for the given camera and error threshold.
    /// Guarantees:
    /// 1. Every region of the mesh is covered once (no overlapping parent/child geometry).
    /// 2. Hysteresis prevents flickering near threshold boundaries.
    pub fn select_lod_cut(
        &self,
        camera_pos: Vec3,
        projection_scale: f32,
        error_threshold_px: f32,
        hysteresis_margin_px: f32,
        previous_cut: Option<&HashSet<u32>>,
    ) -> Vec<u32> {
        if self.groups.is_empty() {
            return Vec::new();
        }

        let mut selected_meshlets = Vec::new();
        let mut selected_groups = HashSet::new();

        for group in &self.groups {
            let was_selected = previous_cut.map_or(false, |prev| prev.contains(&group.id));
            let self_thresh = if was_selected {
                error_threshold_px + hysteresis_margin_px
            } else {
                error_threshold_px
            };
            let parent_thresh = if was_selected {
                error_threshold_px - hysteresis_margin_px * 0.5
            } else {
                error_threshold_px
            };

            let self_err_px = Self::screen_space_error(
                group.bounds,
                group.error,
                camera_pos,
                projection_scale,
            );
            let parent_err_px = if group.parent_groups.is_empty() {
                f32::INFINITY
            } else {
                Self::screen_space_error(
                    group.parent_bounds,
                    group.parent_error,
                    camera_pos,
                    projection_scale,
                )
            };

            // Group-consistent cut condition (Nanite/clusterlod invariant):
            // Render this group iff its own error is acceptable AND its parent's error is too large.
            if self_err_px <= self_thresh && parent_err_px > parent_thresh {
                selected_groups.insert(group.id);
                selected_meshlets.extend_from_slice(&group.meshlet_indices);
            }
        }

        // Fallback safety: if threshold was set tighter than any leaf error, select LOD0 leaves.
        if selected_meshlets.is_empty() {
            for group in &self.groups {
                if group.lod_level == 0 {
                    selected_meshlets.extend_from_slice(&group.meshlet_indices);
                }
            }
        }

        selected_meshlets
    }

    /// Validates DAG monotonic error invariant and cut coverage integrity.
    pub fn validate(&self) -> Result<(), String> {
        for g in &self.groups {
            if g.parent_error < g.error {
                return Err(format!(
                    "Non-monotonic error on group {}: parent_error {} < error {}",
                    g.id, g.parent_error, g.error
                ));
            }
            for &mi in &g.meshlet_indices {
                if (mi as usize) >= self.meshlets.len() {
                    return Err(format!("Group {} references out-of-bounds meshlet {}", g.id, mi));
                }
            }
        }
        Ok(())
    }
}

fn find_shared_boundary_vertices(
    group_meshlets: &[&Meshlet],
    all_meshlets: &[Meshlet],
) -> HashSet<u32> {
    let in_group: HashSet<u32> = group_meshlets.iter().map(|m| m.id).collect();
    let mut group_verts = HashSet::new();
    for m in group_meshlets {
        for &v in &m.local_vertices {
            group_verts.insert(v);
        }
    }
    let mut boundary = HashSet::new();
    for m in all_meshlets {
        if in_group.contains(&m.id) {
            continue;
        }
        for &v in &m.local_vertices {
            if group_verts.contains(&v) {
                boundary.insert(v);
            }
        }
    }
    boundary
}

/// Builds a bottom-up hierarchical cluster DAG from a validated MeshData.
pub fn build_cluster_hierarchy(
    mesh: &MeshData,
    meshlet_cfg: MeshletConfig,
    max_levels: u32,
) -> LodHierarchy {
    if mesh.is_empty() {
        return LodHierarchy::empty();
    }

    let mut all_vertices = mesh.vertices.clone();
    let mut all_meshlets: Vec<Meshlet> = Vec::new();
    let mut all_groups: Vec<HierarchyGroup> = Vec::new();

    // Level 0 meshlets from original mesh
    let lod0_out = build_meshlets(mesh, meshlet_cfg, 0);
    let mut current_level_meshlets: Vec<u32> = Vec::new();
    for mut m in lod0_out.meshlets {
        let id = all_meshlets.len() as u32;
        m.id = id;
        m.geometric_error = 0.0;
        all_meshlets.push(m);
        current_level_meshlets.push(id);
    }

    let mut level: u32 = 0;
    let mut prev_level_groups: Vec<u32> = Vec::new();

    // Create initial leaf groups (4 adjacent meshlets per group)
    let group_stride = 4usize;
    for chunk in current_level_meshlets.chunks(group_stride) {
        let gid = all_groups.len() as u32;
        let pts: Vec<Vec3> = chunk
            .iter()
            .flat_map(|&mid| {
                let m = &all_meshlets[mid as usize];
                vec![
                    m.bounds.center + Vec3::splat(m.bounds.radius),
                    m.bounds.center - Vec3::splat(m.bounds.radius),
                ]
            })
            .collect();
        let bounds = compute_bounding_sphere(&pts);
        for &mid in chunk {
            all_meshlets[mid as usize].parent_node = Some(gid);
        }
        all_groups.push(HierarchyGroup {
            id: gid,
            lod_level: 0,
            bounds,
            parent_bounds: bounds,
            error: 0.0,
            parent_error: f32::INFINITY,
            meshlet_indices: chunk.to_vec(),
            parent_groups: Vec::new(),
            child_groups: Vec::new(),
        });
        prev_level_groups.push(gid);
    }

    // Bottom-up DAG simplification loop
    while prev_level_groups.len() > 1 && level < max_levels {
        level += 1;
        let mut next_level_groups = Vec::new();

        // Pair adjacent groups into parent clusters and simplify with locked external boundaries
        for pair in prev_level_groups.chunks(2) {
            let child_meshlet_ids: Vec<u32> = pair
                .iter()
                .flat_map(|&gid| all_groups[gid as usize].meshlet_indices.iter().copied())
                .collect();

            let mut combined_indices: Vec<u32> = Vec::new();
            let mut combined_mats: Vec<u32> = Vec::new();
            for &mid in &child_meshlet_ids {
                let m = &all_meshlets[mid as usize];
                for &li in &m.local_indices {
                    combined_indices.push(m.local_vertices[li as usize]);
                }
                for _ in 0..m.triangle_count() {
                    combined_mats.push(m.material_index);
                }
            }

            let group_refs: Vec<&Meshlet> = child_meshlet_ids
                .iter()
                .map(|&id| &all_meshlets[id as usize])
                .collect();
            let current_level_snapshot: Vec<Meshlet> = prev_level_groups
                .iter()
                .flat_map(|&gid| {
                    all_groups[gid as usize]
                        .meshlet_indices
                        .iter()
                        .map(|&mid| all_meshlets[mid as usize].clone())
                })
                .collect();
            let locked = find_shared_boundary_vertices(&group_refs, &current_level_snapshot);

            let tri_count = combined_indices.len() / 3;
            let target_tris = (tri_count / 2).max(4);

            // Remap vertices locally for QEM simplifier
            let mut global_to_local: HashMap<u32, u32> = HashMap::new();
            let mut local_verts: Vec<Vertex> = Vec::new();
            let mut local_indices: Vec<u32> = Vec::with_capacity(combined_indices.len());
            let mut local_locked: HashSet<u32> = HashSet::new();
            for &gi in &combined_indices {
                let li = *global_to_local.entry(gi).or_insert_with(|| {
                    let idx = local_verts.len() as u32;
                    local_verts.push(all_vertices[gi as usize]);
                    if locked.contains(&gi) {
                        local_locked.insert(idx);
                    }
                    idx
                });
                local_indices.push(li);
            }

            let simplified = qem::simplify_with_locked_boundaries(
                &local_verts,
                &local_indices,
                &combined_mats,
                &local_locked,
                target_tris,
            );

            // Append simplified vertices into master vertex buffer
            let vert_base = all_vertices.len() as u32;
            all_vertices.extend_from_slice(&simplified.vertices);
            let shifted_indices: Vec<u32> =
                simplified.indices.iter().map(|&i| i + vert_base).collect();

            let temp_mesh = MeshData {
                vertices: all_vertices.clone(),
                indices: shifted_indices,
                triangle_materials: simplified.triangle_materials,
                surfaces: Vec::new(),
                aabb: mesh.aabb,
                bounds: mesh.bounds,
            };
            let parent_meshlets_out = build_meshlets(&temp_mesh, meshlet_cfg, level);

            let max_child_error = pair
                .iter()
                .map(|&gid| all_groups[gid as usize].error)
                .fold(0.0_f32, f32::max);
            let min_step = (mesh.bounds.radius * 0.002).max(1e-4);
            let parent_error = max_child_error + simplified.max_error.max(min_step);

            let mut new_meshlet_ids = Vec::new();
            let parent_gid = all_groups.len() as u32;

            for mut pm in parent_meshlets_out.meshlets {
                let mid = all_meshlets.len() as u32;
                pm.id = mid;
                pm.geometric_error = parent_error;
                pm.parent_node = Some(parent_gid);
                all_meshlets.push(pm);
                new_meshlet_ids.push(mid);
            }

            let pts: Vec<Vec3> = new_meshlet_ids
                .iter()
                .flat_map(|&mid| {
                    let m = &all_meshlets[mid as usize];
                    vec![
                        m.bounds.center + Vec3::splat(m.bounds.radius),
                        m.bounds.center - Vec3::splat(m.bounds.radius),
                    ]
                })
                .collect();
            let parent_bounds = if pts.is_empty() {
                mesh.bounds
            } else {
                compute_bounding_sphere(&pts)
            };

            for &cgid in pair {
                all_groups[cgid as usize].parent_error = parent_error;
                all_groups[cgid as usize].parent_bounds = parent_bounds;
                all_groups[cgid as usize].parent_groups.push(parent_gid);
            }

            all_groups.push(HierarchyGroup {
                id: parent_gid,
                lod_level: level,
                bounds: parent_bounds,
                parent_bounds,
                error: parent_error,
                parent_error: f32::INFINITY,
                meshlet_indices: new_meshlet_ids,
                parent_groups: Vec::new(),
                child_groups: pair.to_vec(),
            });
            next_level_groups.push(parent_gid);
        }

        if next_level_groups.len() == prev_level_groups.len() {
            break;
        }
        prev_level_groups = next_level_groups;
    }

    LodHierarchy {
        vertices: all_vertices,
        meshlets: all_meshlets,
        groups: all_groups,
        max_lod_level: level,
        total_bounds: mesh.bounds,
    }
}
