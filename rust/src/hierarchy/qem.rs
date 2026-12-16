use crate::geometry::Vertex;
use glam::Vec3;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Default)]
struct Quadric {
    m: [f64; 10], // symmetric 4x4 upper triangle: [a2, ab, ac, ad, b2, bc, bd, c2, cd, d2]
}

impl Quadric {
    fn from_plane(a: f64, b: f64, c: f64, d: f64) -> Self {
        Self {
            m: [
                a * a,
                a * b,
                a * c,
                a * d,
                b * b,
                b * c,
                b * d,
                c * c,
                c * d,
                d * d,
            ],
        }
    }

    fn add(&self, other: &Self) -> Self {
        let mut out = [0.0_f64; 10];
        for i in 0..10 {
            out[i] = self.m[i] + other.m[i];
        }
        Self { m: out }
    }

    fn evaluate(&self, p: Vec3) -> f64 {
        let x = p.x as f64;
        let y = p.y as f64;
        let z = p.z as f64;
        let m = &self.m;
        (m[0] * x * x
            + 2.0 * m[1] * x * y
            + 2.0 * m[2] * x * z
            + 2.0 * m[3] * x
            + m[4] * y * y
            + 2.0 * m[5] * y * z
            + 2.0 * m[6] * y
            + m[7] * z * z
            + 2.0 * m[8] * z
            + m[9])
            .max(0.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct CollapseCandidate {
    cost: f64,
    v0: usize,
    v1: usize,
    target_pos: Vec3,
    target_t: f32,
    revision: u32,
}

impl PartialEq for CollapseCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.cost == other.cost && self.v0 == other.v0 && self.v1 == other.v1
    }
}
impl Eq for CollapseCandidate {}

impl Ord for CollapseCandidate {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by cost
        other
            .cost
            .partial_cmp(&self.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| self.v0.cmp(&other.v0))
            .then_with(|| self.v1.cmp(&other.v1))
    }
}

impl PartialOrd for CollapseCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug)]
pub struct SimplifyResult {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub triangle_materials: Vec<u32>,
    pub max_error: f32,
}

/// Simplifies a triangle soup using Quadric Error Metrics while strictly locking
/// boundary vertices (open mesh borders, material seams, or cluster group boundaries)
/// so adjacent meshlet groups never crack or separate.
pub fn simplify_with_locked_boundaries(
    vertices: &[Vertex],
    indices: &[u32],
    triangle_materials: &[u32],
    locked_vertices: &HashSet<u32>,
    target_triangle_count: usize,
) -> SimplifyResult {
    let tri_count = indices.len() / 3;
    if tri_count <= target_triangle_count || tri_count == 0 || vertices.is_empty() {
        return SimplifyResult {
            vertices: vertices.to_vec(),
            indices: indices.to_vec(),
            triangle_materials: triangle_materials.to_vec(),
            max_error: 0.0,
        };
    }

    let mut verts = vertices.to_vec();
    let mut tris: Vec<[usize; 3]> = (0..tri_count)
        .map(|t| [indices[t * 3] as usize, indices[t * 3 + 1] as usize, indices[t * 3 + 2] as usize])
        .collect();
    let mut tri_mats = if triangle_materials.len() == tri_count {
        triangle_materials.to_vec()
    } else {
        vec![0; tri_count]
    };
    let mut tri_alive = vec![true; tri_count];

    // Detect open boundary vertices automatically (edges shared by != 2 triangles)
    let mut edge_counts: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in &tris {
        for &(u, v) in &[(a, b), (b, c), (c, a)] {
            let key = if u < v { (u, v) } else { (v, u) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    let mut is_locked = vec![false; verts.len()];
    for &vi in locked_vertices {
        if (vi as usize) < is_locked.len() {
            is_locked[vi as usize] = true;
        }
    }
    for (&(u, v), &count) in &edge_counts {
        if count != 2 {
            is_locked[u] = true;
            is_locked[v] = true;
        }
    }

    // Build initial vertex quadrics and vertex->triangle adjacency
    let mut quadrics = vec![Quadric::default(); verts.len()];
    let mut vert_tris: Vec<HashSet<usize>> = vec![HashSet::new(); verts.len()];

    for (t_idx, &[a, b, c]) in tris.iter().enumerate() {
        vert_tris[a].insert(t_idx);
        vert_tris[b].insert(t_idx);
        vert_tris[c].insert(t_idx);

        let pa = verts[a].position;
        let pb = verts[b].position;
        let pc = verts[c].position;
        let cross = (pb - pa).cross(pc - pa);
        let len = cross.length();
        if len > 1e-8 {
            let n = cross / len;
            let d = -n.dot(pa);
            let q = Quadric::from_plane(n.x as f64, n.y as f64, n.z as f64, d as f64);
            quadrics[a] = quadrics[a].add(&q);
            quadrics[b] = quadrics[b].add(&q);
            quadrics[c] = quadrics[c].add(&q);
        }
    }

    let mut vert_rev = vec![0u32; verts.len()];
    let mut vert_alive = vec![true; verts.len()];
    let mut heap = BinaryHeap::new();

    let eval_edge = |u: usize,
                     v: usize,
                     verts: &[Vertex],
                     quadrics: &[Quadric],
                     is_locked: &[bool],
                     vert_rev: &[u32]|
     -> Option<CollapseCandidate> {
        if u == v || is_locked[u] && is_locked[v] {
            return None;
        }
        let q = quadrics[u].add(&quadrics[v]);
        let (target_pos, target_t) = if is_locked[u] {
            (verts[u].position, 0.0_f32)
        } else if is_locked[v] {
            (verts[v].position, 1.0_f32)
        } else {
            let mid = (verts[u].position + verts[v].position) * 0.5;
            let e_u = q.evaluate(verts[u].position);
            let e_v = q.evaluate(verts[v].position);
            let e_m = q.evaluate(mid);
            if e_m <= e_u && e_m <= e_v {
                (mid, 0.5)
            } else if e_u <= e_v {
                (verts[u].position, 0.0)
            } else {
                (verts[v].position, 1.0)
            }
        };
        let cost = q.evaluate(target_pos);
        Some(CollapseCandidate {
            cost,
            v0: u,
            v1: v,
            target_pos,
            target_t,
            revision: vert_rev[u].wrapping_add(vert_rev[v]),
        })
    };

    for &(u, v) in edge_counts.keys() {
        if let Some(cand) = eval_edge(u, v, &verts, &quadrics, &is_locked, &vert_rev) {
            heap.push(cand);
        }
    }

    let mut alive_tris = tri_count;
    let mut max_error = 0.0_f64;

    while alive_tris > target_triangle_count {
        let Some(cand) = heap.pop() else {
            break;
        };
        if !vert_alive[cand.v0] || !vert_alive[cand.v1] {
            continue;
        }
        if cand.revision != vert_rev[cand.v0].wrapping_add(vert_rev[cand.v1]) {
            continue;
        }
        // Keep locked vertex as survivor when one side is locked
        let (keep, drop_v, t_blend) = if is_locked[cand.v1] && !is_locked[cand.v0] {
            (cand.v1, cand.v0, 1.0 - cand.target_t)
        } else {
            (cand.v0, cand.v1, cand.target_t)
        };
        if is_locked[drop_v] {
            continue;
        }

        // Check if collapse flips any remaining triangle normal sharply
        let mut flips = false;
        for &ti in &vert_tris[drop_v] {
            if !tri_alive[ti] {
                continue;
            }
            let tri = tris[ti];
            if tri.contains(&keep) {
                continue;
            }
            let p_old = [
                verts[tri[0]].position,
                verts[tri[1]].position,
                verts[tri[2]].position,
            ];
            let n_old = (p_old[1] - p_old[0]).cross(p_old[2] - p_old[0]);
            let mut p_new = p_old;
            for k in 0..3 {
                if tri[k] == drop_v {
                    p_new[k] = cand.target_pos;
                }
            }
            let n_new = (p_new[1] - p_new[0]).cross(p_new[2] - p_new[0]);
            if n_old.length_squared() > 1e-10
                && n_new.length_squared() > 1e-10
                && n_old.normalize().dot(n_new.normalize()) < 0.2
            {
                flips = true;
                break;
            }
        }
        if flips {
            continue;
        }

        // Blend attributes onto kept vertex
        let v_keep = verts[keep];
        let v_drop = verts[drop_v];
        verts[keep].position = cand.target_pos;
        let blended_n = v_keep.normal.lerp(v_drop.normal, t_blend);
        verts[keep].normal = if blended_n.length_squared() > 1e-8 {
            blended_n.normalize()
        } else {
            v_keep.normal
        };
        verts[keep].uv = v_keep.uv.lerp(v_drop.uv, t_blend);
        verts[keep].color = v_keep.color.lerp(v_drop.color, t_blend);
        quadrics[keep] = quadrics[keep].add(&quadrics[drop_v]);
        vert_alive[drop_v] = false;
        vert_rev[keep] = vert_rev[keep].wrapping_add(1);
        max_error = max_error.max(cand.cost.sqrt());

        // Rewire triangles referencing drop_v -> keep
        let affected: Vec<usize> = vert_tris[drop_v].iter().copied().collect();
        for ti in affected {
            if !tri_alive[ti] {
                continue;
            }
            let mut tri = tris[ti];
            for k in 0..3 {
                if tri[k] == drop_v {
                    tri[k] = keep;
                }
            }
            if tri[0] == tri[1] || tri[1] == tri[2] || tri[2] == tri[0] {
                tri_alive[ti] = false;
                alive_tris = alive_tris.saturating_sub(1);
                for &v in &tris[ti] {
                    vert_tris[v].remove(&ti);
                }
            } else {
                tris[ti] = tri;
                vert_tris[keep].insert(ti);
            }
        }
        vert_tris[drop_v].clear();

        // Push updated edge candidates around `keep`
        let mut neighbors = HashSet::new();
        for &ti in &vert_tris[keep] {
            if tri_alive[ti] {
                for &v in &tris[ti] {
                    if v != keep && vert_alive[v] {
                        neighbors.insert(v);
                    }
                }
            }
        }
        for nb in neighbors {
            if let Some(next_cand) = eval_edge(keep, nb, &verts, &quadrics, &is_locked, &vert_rev) {
                heap.push(next_cand);
            }
        }
    }

    // Compact surviving vertices and triangles
    let mut remap: HashMap<usize, u32> = HashMap::new();
    let mut out_verts = Vec::new();
    let mut out_indices = Vec::new();
    let mut out_mats = Vec::new();

    for (ti, &alive) in tri_alive.iter().enumerate() {
        if !alive {
            continue;
        }
        let tri = tris[ti];
        for &vi in &tri {
            let new_idx = *remap.entry(vi).or_insert_with(|| {
                let idx = out_verts.len() as u32;
                out_verts.push(verts[vi]);
                idx
            });
            out_indices.push(new_idx);
        }
        out_mats.push(tri_mats[ti]);
    }

    SimplifyResult {
        vertices: out_verts,
        indices: out_indices,
        triangle_materials: out_mats,
        max_error: max_error as f32,
    }
}
