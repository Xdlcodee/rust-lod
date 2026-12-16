# Changelog

All notable changes to **Geometry+** will be documented in this file.

## [0.1.0] - 2026-12-15

### Added
- Unified project structure (`addons/geometry_plus/`, `rust/`, `demo/`, `tests/`, `benchmarks/`, `scripts/`, `docs/`, `.github/workflows/`).
- Pure-Rust geometry core: mesh validation, duplicate vertex welding, degenerate triangle removal, normal/tangent/UV/color preservation, multi-surface material slot mapping, AABB & bounding sphere generation.
- Meshlet builder (`max_vertices = 64`, `max_triangles = 124`, normal cones) with `#[repr(C)]` GLSL-aligned descriptors (`bytemuck::Pod`).
- Boundary-preserving QEM simplifier and DAG cluster hierarchy builder with monotonic geometric errors and crack-free cut traversal.
- Versioned `.gplus` binary resource format with BLAKE3 hashing, CRC32 payload validation, and LZ4 page compression.
- Streaming page manager with configurable LRU memory budgets (128 MB – 1 GB / Auto) and resident coarse fallback protection.
- Adaptive FPS controller with moving averages, hysteresis, and cooldown stabilization.
- Compatibility rendering backend (CPU/worker-evaluated clustered `ArrayMesh` surfaces preserving native Godot materials, lighting, and shadows).
- `RenderingDevice` GPU-driven compute pipeline (`cull_meshlets.glsl`, `compact_indirect.glsl`, `hiz_cull.glsl`) with automatic capability checks and Compatibility fallback, plus gated experimental `sw_raster.glsl`.
- Godot 4 GDExtension bindings (`GeometryPlusBuilder`, `GeometryPlusMesh`, `GeometryPlusInstance3D`, `GeometryPlusSettings`, `GeometryPlusManager`, `GeometryPlusStreamManager`, `GeometryPlusPerformanceMonitor`, `GeometryPlusDebugRenderer`).
- Godot Editor dock (`Geometry+`), import plugin (`Generate Virtualized Geometry`), scene-wide optimizer with Undo/Redo preview, and CSV/JSON benchmarking tool.
- Demo Godot 4 project (`demo/`) with procedural high-poly mesh, terrain, dense forest, multi-material scenes, and runtime HUD.
- Automated Rust test suite (`tests/`), local build/package scripts (`scripts/`), and GitHub Actions CI/CD workflows (`.github/workflows/`).
