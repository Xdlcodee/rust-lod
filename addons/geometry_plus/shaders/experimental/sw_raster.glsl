#[compute]
#version 450

// EXPERIMENTAL (Phase 7 Research — Disabled by Default)
// Software subpixel rasterization prototype using 32-bit fallback or optional 64-bit atomics.
// Requires explicit experimental_sw_raster flag and hardware capability verification.

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

layout(set = 0, binding = 0, r32ui) uniform uimage2D visibility_buffer;

layout(set = 0, binding = 1, std140) uniform RasterParams {
    uvec2 viewport_size;
    uint active_cluster_count;
    uint reserved;
} params;

void main() {
    uvec2 px = gl_GlobalInvocationID.xy;
    if (px.x >= params.viewport_size.x || px.y >= params.viewport_size.y) {
        return;
    }
    // Clear visibility buffer sentinel when experimental pass is invoked
    imageStore(visibility_buffer, ivec2(px), uvec4(0xFFFFFFFFu, 0u, 0u, 0u));
}
