use crate::geometry::BoundingSphere;
use crate::meshlets::NormalCone;
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    /// Planes in Hessian normal form: xyz = inward normal, w = distance.
    pub planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_projection(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);

        let raw = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r3 + r2, // Near
            r3 - r2, // Far
        ];

        let planes = raw.map(|p| {
            let len = p.truncate().length();
            if len > 1e-8 {
                p / len
            } else {
                Vec4::new(0.0, 1.0, 0.0, 0.0)
            }
        });

        Self { planes }
    }

    pub fn intersects_sphere(&self, sphere: BoundingSphere) -> bool {
        for p in &self.planes {
            let dist = p.x * sphere.center.x + p.y * sphere.center.y + p.z * sphere.center.z + p.w;
            if dist < -sphere.radius {
                return false;
            }
        }
        true
    }
}

pub fn is_normal_cone_backfacing(
    sphere: BoundingSphere,
    cone: NormalCone,
    camera_pos: Vec3,
) -> bool {
    if cone.cutoff >= 0.999 {
        return false;
    }
    let view_vec = sphere.center - camera_pos;
    let dist = view_vec.length();
    if dist <= sphere.radius {
        return false;
    }
    let view_dir = view_vec / dist;
    view_dir.dot(cone.axis) >= cone.cutoff * dist + sphere.radius
}

/// Conservative screen-space AABB projection for reverse-Z Hi-Z occlusion culling.
/// Godot 4 Forward+ uses reverse-Z (near = 1.0, far = 0.0).
pub fn project_sphere_conservative_reverse_z(
    sphere: BoundingSphere,
    view_proj: Mat4,
) -> Option<(Vec4, f32)> {
    let center_clip = view_proj * sphere.center.extend(1.0);
    if center_clip.w <= sphere.radius {
        // Sphere crosses camera near plane -> conservatively visible
        return None;
    }
    let inv_w = 1.0 / center_clip.w;
    let ndc_center = center_clip.truncate() * inv_w;
    // Approximate projected radius in NDC
    let ndc_r = (sphere.radius * inv_w).abs();
    let uv_rect = Vec4::new(
        (ndc_center.x - ndc_r) * 0.5 + 0.5,
        (ndc_center.y - ndc_r) * 0.5 + 0.5,
        (ndc_center.x + ndc_r) * 0.5 + 0.5,
        (ndc_center.y + ndc_r) * 0.5 + 0.5,
    )
    .clamp(Vec4::ZERO, Vec4::ONE);
    // Conservative closest depth in reverse-Z is the maximum depth value across the sphere
    let max_reverse_z = (ndc_center.z + ndc_r).clamp(0.0, 1.0);
    Some((uv_rect, max_reverse_z))
}
