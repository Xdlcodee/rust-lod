#[compute]
#version 450

// Geometry+ Indirect Draw Command Compaction Shader
// Generates VkDrawIndexedIndirectCommand entries from compacted visible meshlets.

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

struct DrawIndexedIndirectCommand {
    uint index_count;
    uint instance_count;
    uint first_index;
    int vertex_offset;
    uint first_instance;
};

layout(set = 0, binding = 0, std430) readonly buffer MeshletBuffer {
    GpuMeshlet meshlets[];
};

layout(set = 0, binding = 1, std430) readonly buffer VisibleMeshletBuffer {
    uint visible_meshlets[];
};

layout(set = 0, binding = 2, std430) readonly buffer CounterBuffer {
    uint visible_count;
};

layout(set = 0, binding = 3, std430) writeonly buffer IndirectCommandBuffer {
    DrawIndexedIndirectCommand commands[];
};

void main() {
    uint slot = gl_GlobalInvocationID.x;
    if (slot >= visible_count) {
        return;
    }

    uint meshlet_idx = visible_meshlets[slot];
    GpuMeshlet m = meshlets[meshlet_idx];

    DrawIndexedIndirectCommand cmd;
    cmd.index_count = m.triangle_count * 3u;
    cmd.instance_count = 1u;
    cmd.first_index = m.triangle_offset * 3u;
    cmd.vertex_offset = int(m.vertex_offset);
    cmd.first_instance = 0u;
    commands[slot] = cmd;
}
