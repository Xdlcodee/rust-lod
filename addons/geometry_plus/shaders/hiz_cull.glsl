#[compute]
#version 450

// Geometry+ Reverse-Z Hi-Z Occlusion Culling Pass (Optional)
// Godot 4 Forward+ uses reverse-Z (near = 1.0, far = 0.0).
// A cluster is occluded only if its conservative maximum depth is strictly behind
// the minimum depth stored in the corresponding Hi-Z mip texel.

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;

struct GpuMeshlet {
    vec4 bounds_sphere;
    vec4 normal_cone;
    uint vertex_offset;
    uint triangle_offset;
    uint vertex_count;
    uint triangle_count;
    uint material_index;
    uint parent_node;
    uint page_index;
    uint lod_level;
};

layout(set = 0, binding = 0, std430) readonly buffer MeshletBuffer {
    GpuMeshlet meshlets[];
};

layout(set = 0, binding = 1, std430) buffer VisibleMeshletBuffer {
    uint visible_meshlets[];
};

layout(set = 0, binding = 2, std430) buffer CounterBuffer {
    uint visible_count;
};

layout(set = 0, binding = 3) uniform sampler2D hiz_pyramid;

layout(set = 0, binding = 4, std140) uniform HiZUniforms {
    mat4 view_proj;
    vec4 hiz_size; // xy = mip0 width/height, z = max_mip, w = unused
} u;

void main() {
    uint idx = gl_GlobalInvocationID.x;
    if (idx >= visible_count) {
        return;
    }

    uint m_id = visible_meshlets[idx];
    vec4 sphere = meshlets[m_id].bounds_sphere;
    vec4 clip = u.view_proj * vec4(sphere.xyz, 1.0);

    // Conservatively keep clusters crossing the near plane
    if (clip.w <= sphere.w) {
        return;
    }

    vec3 ndc = clip.xyz / clip.w;
    float radius_ndc = abs(sphere.w / clip.w);
    vec2 uv = clamp(ndc.xy * 0.5 + 0.5, vec2(0.0), vec2(1.0));
    float max_px = radius_ndc * max(u.hiz_size.x, u.hiz_size.y) * 2.0;
    float mip = clamp(ceil(log2(max(max_px, 1.0))), 0.0, u.hiz_size.z);

    float sampled_min_rev_z = textureLod(hiz_pyramid, uv, mip).r;
    float conservative_cluster_rev_z = clamp(ndc.z + radius_ndc, 0.0, 1.0);

    // In reverse-Z, smaller depth = farther away. Mark culled with sentinel if occluded.
    if (conservative_cluster_rev_z < sampled_min_rev_z) {
        visible_meshlets[idx] = 0xFFFFFFFFu;
    }
}
