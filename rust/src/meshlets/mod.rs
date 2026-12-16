pub mod gpu_layout;

use crate::geometry::{compute_bounding_sphere, Aabb, BoundingSphere, MeshData};
use glam::Vec3;
pub use gpu_layout::{GpuCullUniforms, GpuDrawIndirectCommand, GpuHierarchyNode, GpuMeshlet};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_MAX_VERTICES: usize = 64;
pub const DEFAULT_MAX_TRIANGLES: usize = 124;

#[derive(Clone, Copy, Debug)]
pub struct MeshletConfig {
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub auto_cluster_size: bool,
}

impl Default for MeshletConfig {
    fn default() -> Self {
        Self {
            max_vertices: DEFAULT_MAX_VERTICES,
            max_triangles: DEFAULT_MAX_TRIANGLES,
            auto_cluster_size: true,
        }
    }
}

impl MeshletConfig {
    pub fn low_end_preset() -> Self {
        Self {
            max_vertices: 48,
            max_triangles: 84,
            auto_cluster_size: false,
        }
    }

    pub fn effective_limits(&self, total_triangles: usize) -> (usize, usize) {
        let mut mv = self.max_vertices.clamp(16, 256);
        let mut mt = self.max_triangles.clamp(16, 256);
        if self.auto_cluster_size && total_triangles < 1024 {
            mv = mv.min(48);
            mt = mt.min(64);
        }
        (mv, mt)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NormalCone {
    pub axis: Vec3,
    /// Conservative cutoff: dot(view_dir_from_center, axis) >= cutoff implies all tris are backfacing.
    /// Set to 1.0 when cone is wider than a hemisphere (cannot backface-cull).
    pub cutoff: f32,
}

#[derive(Clone, Debug)]
pub struct Meshlet {
    pub id: u32,
    pub lod_level: u32,
    pub material_index: u32,
    pub local_vertices: Vec<u32>,
    /// Local triangle indices into `local_vertices` (always length = triangle_count * 3).
    pub local_indices: Vec<u8>,
    pub bounds: BoundingSphere,
    pub aabb: Aabb,
    pub normal_cone: NormalCone,
    pub geometric_error: f32,
    pub parent_node: Option<u32>,
    pub page_index: u32,
    pub resident: bool,
}

impl Meshlet {
    pub fn vertex_count(&self) -> usize {
        self.local_vertices.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.local_indices.len() / 3
    }

    pub fn to_gpu(&self, vertex_offset: u32, triangle_offset: u32) -> GpuMeshlet {
        GpuMeshlet {
            bounds_sphere: [
                self.bounds.center.x,
                self.bounds.center.y,
                self.bounds.center.z,
                self.bounds.radius,
            ],
            normal_cone: [
                self.normal_cone.axis.x,
                self.normal_cone.axis.y,
                self.normal_cone.axis.z,
                self.normal_cone.cutoff,
            ],
            vertex_offset,
            triangle_offset,
            vertex_count: self.vertex_count() as u32,
            triangle_count: self.triangle_count() as u32,
            material_index: self.material_index,
            parent_node: self.parent_node.unwrap_or(u32::MAX),
            page_index: self.page_index,
            lod_level: self.lod_level,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MeshletBuildOutput {
    pub meshlets: Vec<Meshlet>,
    pub packed_vertex_indices: Vec<u32>,
    pub packed_triangle_indices: Vec<u8>,
}

fn compute_normal_cone(tri_normals: &[Vec3]) -> NormalCone {
    if tri_normals.is_empty() {
        return NormalCone {
            axis: Vec3::Y,
            cutoff: 1.0,
        };
    }
    let avg = tri_normals
        .iter()
        .copied()
        .fold(Vec3::ZERO, |acc, n| acc + n);
    if avg.length_squared() < 1e-8 {
        return NormalCone {
            axis: Vec3::Y,
            cutoff: 1.0,
        };
    }
    let axis = avg.normalize();
    let mut min_dot = 1.0_f32;
    for &n in tri_normals {
        min_dot = min_dot.min(n.dot(axis));
    }
    if min_dot <= 0.0 {
        return NormalCone { axis, cutoff: 1.0 };
    }
    // sin(alpha) = sqrt(1 - min_dot^2); cone cutoff = -sin(alpha)
    let sin_alpha = (1.0 - min_dot * min_dot).max(0.0).sqrt();
    NormalCone {
        axis,
        cutoff: -sin_alpha,
    }
}

/// Builds spatially coherent, material-grouped meshlets bounded by max_vertices and max_triangles.
pub fn build_meshlets(mesh: &MeshData, config: MeshletConfig, lod_level: u32) -> MeshletBuildOutput {
    if mesh.is_empty() {
        return MeshletBuildOutput {
            meshlets: Vec::new(),
            packed_vertex_indices: Vec::new(),
            packed_triangle_indices: Vec::new(),
        };
    }

    let total_tris = mesh.triangle_count();
    let (max_verts, max_tris) = config.effective_limits(total_tris);

    // Group triangles by material index so each meshlet has a single material binding.
    let mut by_material: HashMap<u32, Vec<usize>> = HashMap::new();
    for t in 0..total_tris {
        let mat = *mesh.triangle_materials.get(t).unwrap_or(&0);
        by_material.entry(mat).or_default().push(t);
    }

    let mut mat_keys: Vec<u32> = by_material.keys().copied().collect();
    mat_keys.sort_unstable();

    let mut meshlets = Vec::new();
    let mut packed_vertex_indices = Vec::new();
    let mut packed_triangle_indices = Vec::new();

    for mat_idx in mat_keys {
        let tris = &by_material[&mat_idx];
        // Compute triangle centroids for spatial locality ordering
        let mut tri_with_centroid: Vec<(usize, Vec3)> = tris
            .iter()
            .map(|&t| {
                let i0 = mesh.indices[t * 3] as usize;
                let i1 = mesh.indices[t * 3 + 1] as usize;
                let i2 = mesh.indices[t * 3 + 2] as usize;
                let c = (mesh.vertices[i0].position
                    + mesh.vertices[i1].position
                    + mesh.vertices[i2].position)
                    / 3.0;
                (t, c)
            })
            .collect();

        // Morton-like quantized spatial sort
        let extent = (mesh.aabb.max - mesh.aabb.min).max(Vec3::splat(1e-4));
        tri_with_centroid.sort_by_key(|&(_, c)| {
            let norm = ((c - mesh.aabb.min) / extent).clamp(Vec3::ZERO, Vec3::ONE);
            let qx = (norm.x * 1023.0) as u32;
            let qy = (norm.y * 1023.0) as u32;
            let qz = (norm.z * 1023.0) as u32;
            interleave_bits_3d(qx, qy, qz)
        });

        let mut local_vertices: Vec<u32> = Vec::with_capacity(max_verts);
        let mut local_lookup: HashMap<u32, u8> = HashMap::with_capacity(max_verts);
        let mut local_indices: Vec<u8> = Vec::with_capacity(max_tris * 3);
        let mut tri_normals: Vec<Vec3> = Vec::with_capacity(max_tris);

        let flush_meshlet = |meshlets: &mut Vec<Meshlet>,
                             packed_v: &mut Vec<u32>,
                             packed_t: &mut Vec<u8>,
                             l_verts: &mut Vec<u32>,
                             l_lookup: &mut HashMap<u32, u8>,
                             l_inds: &mut Vec<u8>,
                             normals: &mut Vec<Vec3>| {
            if l_inds.is_empty() {
                return;
            }
            let positions: Vec<Vec3> = l_verts
                .iter()
                .map(|&vi| mesh.vertices[vi as usize].position)
                .collect();
            let bounds = compute_bounding_sphere(&positions);
            let aabb = Aabb::from_positions(positions.iter().copied());
            let normal_cone = compute_normal_cone(normals);

            packed_v.extend_from_slice(l_verts);
            packed_t.extend_from_slice(l_inds);

            let id = meshlets.len() as u32;
            meshlets.push(Meshlet {
                id,
                lod_level,
                material_index: mat_idx,
                local_vertices: std::mem::take(l_verts),
                local_indices: std::mem::take(l_inds),
                bounds,
                aabb,
                normal_cone,
                geometric_error: 0.0,
                parent_node: None,
                page_index: 0,
                resident: true,
            });
            l_lookup.clear();
            normals.clear();
        };

        for (tri_idx, _) in tri_with_centroid {
            let g0 = mesh.indices[tri_idx * 3];
            let g1 = mesh.indices[tri_idx * 3 + 1];
            let g2 = mesh.indices[tri_idx * 3 + 2];

            let mut needed = 0usize;
            let mut unique_new = HashSet::new();
            for &g in &[g0, g1, g2] {
                if !local_lookup.contains_key(&g) && unique_new.insert(g) {
                    needed += 1;
                }
            }

            if (local_vertices.len() + needed > max_verts)
                || (local_indices.len() / 3 + 1 > max_tris)
            {
                flush_meshlet(
                    &mut meshlets,
                    &mut packed_vertex_indices,
                    &mut packed_triangle_indices,
                    &mut local_vertices,
                    &mut local_lookup,
                    &mut local_indices,
                    &mut tri_normals,
                );
            }

            for &g in &[g0, g1, g2] {
                let l_idx = if let Some(&existing) = local_lookup.get(&g) {
                    existing
                } else {
                    let idx = local_vertices.len() as u8;
                    local_vertices.push(g);
                    local_lookup.insert(g, idx);
                    idx
                };
                local_indices.push(l_idx);
            }

            let p0 = mesh.vertices[g0 as usize].position;
            let p1 = mesh.vertices[g1 as usize].position;
            let p2 = mesh.vertices[g2 as usize].position;
            let n = (p1 - p0).cross(p2 - p0);
            if n.length_squared() > 1e-12 {
                tri_normals.push(n.normalize());
            }
        }

        flush_meshlet(
            &mut meshlets,
            &mut packed_vertex_indices,
            &mut packed_triangle_indices,
            &mut local_vertices,
            &mut local_lookup,
            &mut local_indices,
            &mut tri_normals,
        );
    }

    MeshletBuildOutput {
        meshlets,
        packed_vertex_indices,
        packed_triangle_indices,
    }
}

#[inline]
fn expand_bits_10(v: u32) -> u32 {
    let mut x = v & 0x3ff;
    x = (x | (x << 16)) & 0x0300_00ff;
    x = (x | (x << 8)) & 0x0300_f00f;
    x = (x | (x << 4)) & 0x030c_30c3;
    x = (x | (x << 2)) & 0x0924_9249;
    x
}

#[inline]
fn interleave_bits_3d(x: u32, y: u32, z: u32) -> u32 {
    (expand_bits_10(x) << 2) | (expand_bits_10(y) << 1) | expand_bits_10(z)
}
