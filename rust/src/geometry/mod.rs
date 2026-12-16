use glam::{Vec2, Vec3, Vec4};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub tangent: Vec4,
    pub uv: Vec2,
    pub color: Vec4,
}

impl Default for Vertex {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            normal: Vec3::Y,
            tangent: Vec4::new(1.0, 0.0, 0.0, 1.0),
            uv: Vec2::ZERO,
            color: Vec4::ONE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BoundingSphere {
    pub center: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_positions<'a>(positions: impl Iterator<Item = Vec3>) -> Self {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut any = false;
        for p in positions {
            any = true;
            min = min.min(p);
            max = max.max(p);
        }
        if !any {
            Self::default()
        } else {
            Self { min, max }
        }
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn radius(&self) -> f32 {
        (self.max - self.min).length() * 0.5
    }
}

#[derive(Clone, Debug)]
pub struct SurfaceRange {
    pub material_index: u32,
    pub material_name: String,
    pub index_offset: u32,
    pub index_count: u32,
}

#[derive(Clone, Debug)]
pub struct MeshValidationReport {
    pub original_vertices: usize,
    pub optimized_vertices: usize,
    pub original_triangles: usize,
    pub valid_triangles: usize,
    pub degenerate_removed: usize,
    pub non_finite_sanitized: usize,
    pub surface_count: usize,
}

#[derive(Clone, Debug)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub triangle_materials: Vec<u32>,
    pub surfaces: Vec<SurfaceRange>,
    pub aabb: Aabb,
    pub bounds: BoundingSphere,
}

impl MeshData {
    pub fn empty() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            triangle_materials: Vec::new(),
            surfaces: Vec::new(),
            aabb: Aabb::default(),
            bounds: BoundingSphere::default(),
        }
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty() || self.indices.len() < 3
    }
}

#[derive(Clone, Debug)]
pub struct SurfaceInput {
    pub material_index: u32,
    pub material_name: String,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

fn quantize_vertex_key(v: &Vertex) -> [i64; 10] {
    let q = |x: f32, scale: f32| -> i64 { (x * scale).round() as i64 };
    [
        q(v.position.x, 100_000.0),
        q(v.position.y, 100_000.0),
        q(v.position.z, 100_000.0),
        q(v.normal.x, 1_000.0),
        q(v.normal.y, 1_000.0),
        q(v.normal.z, 1_000.0),
        q(v.uv.x, 10_000.0),
        q(v.uv.y, 10_000.0),
        q(v.color.x, 255.0),
        q(v.color.y, 255.0),
    ]
}

fn sanitize_vec3(v: Vec3, fallback: Vec3, counter: &mut usize) -> Vec3 {
    if v.is_finite() {
        v
    } else {
        *counter += 1;
        fallback
    }
}

fn sanitize_vec4(v: Vec4, fallback: Vec4, counter: &mut usize) -> Vec4 {
    if v.is_finite() {
        v
    } else {
        *counter += 1;
        fallback
    }
}

pub fn compute_bounding_sphere(positions: &[Vec3]) -> BoundingSphere {
    if positions.is_empty() {
        return BoundingSphere::default();
    }
    let aabb = Aabb::from_positions(positions.iter().copied());
    let mut center = aabb.center();
    let mut radius = 0.0_f32;
    for &p in positions {
        let d = (p - center).length();
        if d > radius {
            radius = d;
        }
    }
    // Single Ritter refinement pass
    if radius > 0.0 {
        let mut max_p = positions[0];
        let mut max_d = 0.0;
        for &p in positions {
            let d = (p - center).length_squared();
            if d > max_d {
                max_d = d;
                max_p = p;
            }
        }
        let mut opp_p = max_p;
        let mut opp_d = 0.0;
        for &p in positions {
            let d = (p - max_p).length_squared();
            if d > opp_d {
                opp_d = d;
                opp_p = p;
            }
        }
        let ritter_center = (max_p + opp_p) * 0.5;
        let mut ritter_radius = (opp_p - max_p).length() * 0.5;
        for &p in positions {
            let dist = (p - ritter_center).length();
            if dist > ritter_radius {
                ritter_radius = dist;
            }
        }
        if ritter_radius < radius {
            center = ritter_center;
            radius = ritter_radius;
        }
    }
    BoundingSphere { center, radius }
}

/// Validates, sanitizes, deduplicates vertices, removes degenerate triangles,
/// and preserves material surface boundaries across multi-surface meshes.
pub fn validate_and_optimize_surfaces(
    inputs: &[SurfaceInput],
) -> (MeshData, MeshValidationReport) {
    let mut report = MeshValidationReport {
        original_vertices: 0,
        optimized_vertices: 0,
        original_triangles: 0,
        valid_triangles: 0,
        degenerate_removed: 0,
        non_finite_sanitized: 0,
        surface_count: inputs.len(),
    };

    if inputs.is_empty() {
        return (MeshData::empty(), report);
    }

    let mut out_vertices: Vec<Vertex> = Vec::new();
    let mut out_indices: Vec<u32> = Vec::new();
    let mut triangle_materials: Vec<u32> = Vec::new();
    let mut surfaces: Vec<SurfaceRange> = Vec::new();
    // Include material_index in key so vertices on material seams stay distinct if attributes differ,
    // while still welding identical vertices within the same surface cleanly.
    let mut dedup_map: HashMap<(u32, [i64; 10]), u32> = HashMap::new();

    for surf in inputs {
        report.original_vertices += surf.vertices.len();
        let effective_indices: Vec<u32> = if surf.indices.is_empty() && !surf.vertices.is_empty() {
            (0..surf.vertices.len() as u32).collect()
        } else {
            surf.indices.clone()
        };

        let tri_count = effective_indices.len() / 3;
        report.original_triangles += tri_count;
        let surface_start = out_indices.len() as u32;

        for t in 0..tri_count {
            let i0 = effective_indices[t * 3] as usize;
            let i1 = effective_indices[t * 3 + 1] as usize;
            let i2 = effective_indices[t * 3 + 2] as usize;
            if i0 >= surf.vertices.len() || i1 >= surf.vertices.len() || i2 >= surf.vertices.len() {
                report.degenerate_removed += 1;
                continue;
            }
            if i0 == i1 || i1 == i2 || i2 == i0 {
                report.degenerate_removed += 1;
                continue;
            }

            let raw = [surf.vertices[i0], surf.vertices[i1], surf.vertices[i2]];
            let mut clean = [Vertex::default(); 3];
            for k in 0..3 {
                let mut v = raw[k];
                v.position = sanitize_vec3(v.position, Vec3::ZERO, &mut report.non_finite_sanitized);
                let n = sanitize_vec3(v.normal, Vec3::Y, &mut report.non_finite_sanitized);
                v.normal = if n.length_squared() > 1e-8 {
                    n.normalize()
                } else {
                    Vec3::Y
                };
                v.tangent = sanitize_vec4(
                    v.tangent,
                    Vec4::new(1.0, 0.0, 0.0, 1.0),
                    &mut report.non_finite_sanitized,
                );
                if !v.uv.is_finite() {
                    report.non_finite_sanitized += 1;
                    v.uv = Vec2::ZERO;
                }
                v.color = sanitize_vec4(v.color, Vec4::ONE, &mut report.non_finite_sanitized);
                clean[k] = v;
            }

            // Reject zero-area / collinear triangles
            let e1 = clean[1].position - clean[0].position;
            let e2 = clean[2].position - clean[0].position;
            if e1.cross(e2).length_squared() <= 1e-14 {
                report.degenerate_removed += 1;
                continue;
            }

            let mut remapped = [0u32; 3];
            for k in 0..3 {
                let key = (surf.material_index, quantize_vertex_key(&clean[k]));
                if let Some(&existing) = dedup_map.get(&key) {
                    remapped[k] = existing;
                } else {
                    let idx = out_vertices.len() as u32;
                    out_vertices.push(clean[k]);
                    dedup_map.insert(key, idx);
                    remapped[k] = idx;
                }
            }

            if remapped[0] == remapped[1] || remapped[1] == remapped[2] || remapped[2] == remapped[0] {
                report.degenerate_removed += 1;
                continue;
            }

            out_indices.extend_from_slice(&remapped);
            triangle_materials.push(surf.material_index);
            report.valid_triangles += 1;
        }

        let surface_count = out_indices.len() as u32 - surface_start;
        if surface_count > 0 {
            surfaces.push(SurfaceRange {
                material_index: surf.material_index,
                material_name: surf.material_name.clone(),
                index_offset: surface_start,
                index_count: surface_count,
            });
        }
    }

    report.optimized_vertices = out_vertices.len();
    let positions: Vec<Vec3> = out_vertices.iter().map(|v| v.position).collect();
    let aabb = Aabb::from_positions(positions.iter().copied());
    let bounds = compute_bounding_sphere(&positions);

    (
        MeshData {
            vertices: out_vertices,
            indices: out_indices,
            triangle_materials,
            surfaces,
            aabb,
            bounds,
        },
        report,
    )
}

pub fn hash_mesh_and_settings(mesh: &MeshData, plugin_version: &str, settings_blob: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(plugin_version.as_bytes());
    hasher.update(settings_blob);
    for v in &mesh.vertices {
        hasher.update(bytemuck::bytes_of(&v.position.to_array()));
        hasher.update(bytemuck::bytes_of(&v.normal.to_array()));
        hasher.update(bytemuck::bytes_of(&v.uv.to_array()));
    }
    hasher.update(bytemuck::cast_slice(&mesh.indices));
    *hasher.finalize().as_bytes()
}
