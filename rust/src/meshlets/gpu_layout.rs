use bytemuck::{Pod, Zeroable};

/// GPU-aligned meshlet descriptor (64 bytes, matches GLSL std430 `GpuMeshlet`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuMeshlet {
    /// xyz = center, w = radius
    pub bounds_sphere: [f32; 4],
    /// xyz = cone axis, w = cutoff (cos(half_angle + pi/2), 1.0 disables cone culling)
    pub normal_cone: [f32; 4],
    pub vertex_offset: u32,
    pub triangle_offset: u32,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub material_index: u32,
    pub parent_node: u32,
    pub page_index: u32,
    pub lod_level: u32,
}

/// GPU-aligned hierarchy node descriptor (48 bytes, matches GLSL std430 `GpuHierarchyNode`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuHierarchyNode {
    /// xyz = center, w = radius
    pub bounds_sphere: [f32; 4],
    /// xyz = parent center, w = parent radius
    pub parent_bounds_sphere: [f32; 4],
    pub error: f32,
    pub parent_error: f32,
    pub meshlet_start: u32,
    pub meshlet_count: u32,
}

/// Matches Vulkan `VkDrawIndexedIndirectCommand` / `DrawIndirectCommand` (16 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuDrawIndirectCommand {
    pub index_count: u32,
    pub instance_count: u32,
    pub first_index: u32,
    pub vertex_offset: i32,
}

/// Uniform / push-constant block passed to compute culling shaders (160 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuCullUniforms {
    pub frustum_planes: [[f32; 4]; 6],
    pub camera_position: [f32; 4],
    pub projection_scale: f32,
    pub error_threshold: f32,
    pub meshlet_count: u32,
    pub flags: u32,
    pub hiz_dimensions: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<GpuMeshlet>() == 64);
const _: () = assert!(std::mem::align_of::<GpuMeshlet>() == 4);
const _: () = assert!(std::mem::size_of::<GpuHierarchyNode>() == 48);
const _: () = assert!(std::mem::size_of::<GpuDrawIndirectCommand>() == 16);
const _: () = assert!(std::mem::size_of::<GpuCullUniforms>() == 160);
