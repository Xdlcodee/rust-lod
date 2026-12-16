#[compute]
#version 450

// Geometry+ Meshlet Culling & Hierarchical Cut Selection Shader
// Struct layouts match rust/src/meshlets/gpu_layout.rs (std430).

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;

struct GpuMeshlet {
    vec4 bounds_sphere;      // xyz = center, w = radius
    vec4 normal_cone;        // xyz = axis, w = cutoff
    uint vertex_offset;
    uint triangle_offset;
    uint vertex_count;
    uint triangle_count;
    uint material_index;
    uint parent_node;
    uint page_index;
    uint lod_level;
};

struct GpuHierarchyNode {
    vec4 bounds_sphere;
    vec4 parent_bounds_sphere;
    float error;
    float parent_error;
    uint meshlet_start;
    uint meshlet_count;
};

layout(set = 0, binding = 0, std430) readonly buffer MeshletBuffer {
    GpuMeshlet meshlets[];
};

layout(set = 0, binding = 1, std430) readonly buffer HierarchyBuffer {
    GpuHierarchyNode nodes[];
};

layout(set = 0, binding = 2, std430) buffer VisibleMeshletBuffer {
    uint visible_meshlets[];
};

layout(set = 0, binding = 3, std430) buffer CounterBuffer {
    uint visible_count;
};

layout(set = 0, binding = 4, std140) uniform CullUniforms {
    vec4 frustum_planes[6];
    vec4 camera_position;
    float projection_scale;
    float error_threshold;
    uint meshlet_count;
    uint flags; // bit 0: frustum, bit 1: normal cone, bit 2: sse cut
    vec4 hiz_dimensions;
} u;

bool sphere_in_frustum(vec4 sphere) {
    for (int i = 0; i < 6; i++) {
        float dist = dot(u.frustum_planes[i].xyz, sphere.xyz) + u.frustum_planes[i].w;
        if (dist < -sphere.w) {
            return false;
        }
    }
    return true;
}

float eval_sse(vec4 sphere, float geom_error) {
    float dist = max(distance(u.camera_position.xyz, sphere.xyz) - sphere.w, 0.05);
    return (geom_error * u.projection_scale) / dist;
}

void main() {
    uint idx = gl_GlobalInvocationID.x;
    if (idx >= u.meshlet_count) {
        return;
    }

    GpuMeshlet m = meshlets[idx];

    if ((u.flags & 1u) != 0u) {
        if (!sphere_in_frustum(m.bounds_sphere)) {
            return;
        }
    }

    if ((u.flags & 2u) != 0u && m.normal_cone.w < 0.999) {
        vec3 view_vec = m.bounds_sphere.xyz - u.camera_position.xyz;
        float dist = length(view_vec);
        if (dist > m.bounds_sphere.w) {
            vec3 view_dir = view_vec / dist;
            if (dot(view_dir, m.normal_cone.xyz) >= m.normal_cone.w * dist + m.bounds_sphere.w) {
                return;
            }
        }
    }

    if ((u.flags & 4u) != 0u && m.parent_node != 0xFFFFFFFFu) {
        GpuHierarchyNode grp = nodes[m.parent_node];
        float self_err = eval_sse(grp.bounds_sphere, grp.error);
        float parent_err = grp.parent_error > 1e30
            ? 1e30
            : eval_sse(grp.parent_bounds_sphere, grp.parent_error);
        if (!(self_err <= u.error_threshold && parent_err > u.error_threshold)) {
            return;
        }
    }

    uint slot = atomicAdd(visible_count, 1u);
    visible_meshlets[slot] = idx;
}
