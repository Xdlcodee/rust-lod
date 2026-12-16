# Geometry+ Architecture

**Geometry+** is a unified Godot 4 (4.3+) native GDExtension (Rust) and GDScript Editor Plugin providing Nanite-inspired clustered hierarchical Level of Detail (HLOD), geometry streaming, adaptive performance control, and dual rendering backends.

---

## 1. High-Level System Diagram

```text
+-----------------------------------------------------------------------+
|                       Godot 4 Editor & Runtime                        |
|  plugin.gd  |  Geometry+ Dock  |  Scene Optimizer  |  Benchmark Tool  |
+------+--------------------+--------------------+----------------------+
       |                    |                    |
       v                    v                    v
+-----------------------------------------------------------------------+
|               GDExtension API Surface (rust/src/lib.rs)               |
|  GeometryPlusBuilder   GeometryPlusMesh   GeometryPlusInstance3D      |
|  GeometryPlusSettings  GeometryPlusManager  GeometryPlusStreamManager |
|  GeometryPlusPerformanceMonitor   GeometryPlusDebugRenderer           |
+------+--------------------+--------------------+----------------------+
       |                    |                    |
       v                    v                    v
+-------------------+  +--------------------+  +------------------------+
| Geometry & HLOD   |  | Runtime Backends   |  | Streaming & Adaptive   |
| - Validation      |  | - Compatibility    |  | - .gplus v1 Binary     |
| - Meshlets (64/124|  |   (ArrayMesh +     |  | - LZ4 Page Compression |
| - QEM Boundary    |  |    Surface Merge)  |  | - LRU Memory Budget    |
|   Simplifier      |  | - GPU-Driven       |  | - Moving-Avg FPS Ctrl  |
| - DAG Hierarchy   |  |   (RenderingDevice |  | - Low-End Presets      |
| - Normal Cones    |  |    Compute + Hi-Z) |  |                        |
+-------------------+  +--------------------+  +------------------------+
```

---

## 2. Module Breakdown (12 Core Components)

1. **Godot Editor Integration (`addons/geometry_plus/editor/`)**: Native Godot theme dock (`geometry_plus_dock.tscn` / `.gd`), 3D gizmos, import hook (`Generate Virtualized Geometry`), Undo/Redo scene-wide optimizer with preview dialog.
2. **Rust Geometry Processing Core (`rust/src/geometry/`)**: Vertex deduplication, degenerate triangle stripping, tangent/normal/UV/color preservation, multi-surface material slot mapping, AABB & Ritter bounding sphere computation.
3. **Meshlet Generation (`rust/src/meshlets/`)**: Greedy spatial triangle clustering bounded by `max_vertices = 64` and `max_triangles = 124`, computing normal cones (`axis`, `cutoff`) and `#[repr(C)]` GPU-aligned descriptors.
4. **Hierarchical LOD Builder (`rust/src/hierarchy/`)**: Bottom-up `clusterlod`-style DAG builder. Adjacent meshlets are grouped into connected clusters, boundary vertices between neighboring groups are locked to prevent cracks, internal geometry is simplified with Quadric Error Metrics (QEM), and monotonic parent error (`parent_error >= max(child_errors) + simplification_error`) is enforced.
5. **Runtime LOD Manager (`rust/src/runtime/`)**: Evaluates active DAG cuts against camera projection (`sse = (error * proj_scale) / distance`) with hysteresis margins so neighboring mesh regions switch seamlessly without popping or overlapping parent/child triangles.
6. **GPU Culling System (`rust/src/culling/`, `shaders/*.glsl`)**: Compute-shader frustum culling, normal-cone backface culling, screen-space error DAG cut selection, and optional reverse-Z Hi-Z occlusion culling.
7. **Indirect Rendering Backend (`rust/src/rendering/`)**: `RenderingDevice` storage buffers (`MeshletGpu`, `HierarchyNodeGpu`, `DrawIndirectCommand`) with strict capability detection and automatic fallback to Compatibility Mode.
8. **Geometry Compression (`rust/src/compression/`)**: Octahedral normal quantization (16-bit), quantized UVs/positions, and `lz4_flex` block compression per geometry page.
9. **Geometry Streaming (`rust/src/streaming/`)**: Asynchronous page loader with configurable memory budgets (128 MB / 256 MB / 512 MB / 1 GB / Auto), LRU eviction, and invariant protection ensuring the coarse root representation of any visible object is never evicted.
10. **Adaptive Performance Controller (`rust/src/performance/`)**: Moving-average CPU/GPU frame time tracker with cooldown and hysteresis, adjusting `error_threshold` smoothly toward target FPS (30/45/60/90/120).
11. **Hardware Compatibility Manager (`rust/src/rendering/capabilities.rs`)**: Detects Compatibility/GLES3 vs. Forward+/Mobile Vulkan, vendor/device limits (Intel UHD, low-VRAM integrated GPUs, compute shader & indirect draw support), and chooses safe defaults.
12. **Benchmarking & Debugging Tools (`addons/geometry_plus/tools/`, `rust/src/performance/benchmark.rs`)**: CSV/JSON export, wireframe/LOD-tier/meshlet/bounding-sphere debug views, and side-by-side Original vs. Built-in LOD vs. Geometry+ comparison.

---

## 3. Binary Format: `.gplus` (Version 1)

Little-endian, bounds-checked binary format (`rust/src/serialization/gplus.rs`):

| Offset | Field | Size | Description |
|---|---|---|---|
| `0x00` | `magic` | 8 B | `b"GPLUS\x01\x00\x00"` |
| `0x08` | `format_version` | 4 B | `u32` (`1`) |
| `0x0C` | `flags` | 4 B | Compression & capability flags |
| `0x10` | `source_hash` | 32 B | BLAKE3 digest of source mesh + settings + plugin version |
| `0x30` | `surface_count` | 4 B | Number of material surfaces |
| `0x34` | `meshlet_count` | 4 B | Total meshlets across all DAG levels |
| `0x38` | `node_count` | 4 B | Total DAG hierarchy nodes |
| `0x3C` | `page_count` | 4 B | Streamable geometry pages |
| `0x40` | `crc32_payload` | 4 B | Payload integrity checksum |
| `0x44` | `header_reserved` | 12 B | Zero-padded 80-byte aligned header |
| `0x50` | Payload Sections | var | Surface Table → Hierarchy Nodes → Meshlet Descriptors → Page Directory → Compressed Geometry Pages |

All reads validate file length, section offsets, index bounds, and payload CRC32 before decoding—malformed `.gplus` files return a descriptive `Result::Err` and never panic or crash Godot.

---

## 4. Rust ↔ GLSL Buffer Alignment

Every GPU struct in `rust/src/meshlets/gpu_layout.rs` derives `#[repr(C)]`, `bytemuck::Pod`, and `bytemuck::Zeroable`, with compile-time and unit-test assertions checking `std::mem::size_of` and `offset_of!` against `std430` layout in GLSL:

- `GpuMeshlet` (`64` bytes, 16-byte aligned): `bounds_sphere (vec4)`, `normal_cone (vec4)`, `vertex_offset (u32)`, `triangle_offset (u32)`, `vertex_count (u32)`, `triangle_count (u32)`, `material_index (u32)`, `parent_node (u32)`, `page_index (u32)`, `lod_level (u32)`.
- `GpuHierarchyNode` (`48` bytes, 16-byte aligned): `bounds_sphere (vec4)`, `parent_bounds_sphere (vec4)`, `error (f32)`, `parent_error (f32)`, `meshlet_start (u32)`, `meshlet_count (u32)`.

---

## 5. Native Godot Rendering & Compatibility Caveat

Godot 4's `CompositorEffect` / custom `RenderingDevice` compute & indirect passes do **not** automatically receive Godot's built-in Forward+ `StandardMaterial3D` PBR lighting, directional/omni/spot shadow maps, GI (SDFGI/VoxelGI), or reflection probes without custom shader/material integration.

Therefore:
1. **Compatibility Mode (Production Default)**: Evaluates continuous cluster cuts on CPU (worker threads + frame budget) and updates batched `ArrayMesh` surfaces per material slot, guaranteeing **100% native compatibility** with `StandardMaterial3D`, `ShaderMaterial`, shadows, GI, fog, reflections, and Godot's Compatibility (OpenGL/GLES3) renderer.
2. **GPU-Driven Mode (Forward+ / Vulkan Compute)**: Executes `cull_meshlets.glsl` and `compact_indirect.glsl` via `RenderingDevice` for frustum/normal-cone/Hi-Z culling and indirect command generation. If device capabilities are missing or initialization fails, Geometry+ automatically falls back to Compatibility Mode and logs the reason in the Overview panel.
3. **Experimental Software Rasterization**: Isolated behind `experimental_sw_raster` flag (`shaders/experimental/sw_raster.glsl`); disabled by default and requires 64-bit atomic capability checks.
