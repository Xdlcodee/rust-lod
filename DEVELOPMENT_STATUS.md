# Geometry+ Development Status

**Last Updated**: 2026-12-15  
**Target Engine**: Godot 4.3+ (Standard / Non-.NET)  
**Author**: SNSR  

---

## Environment Capabilities & Verification Notice

In the generation container where this repository was created:
- **Available**: `git`, `gcc`, standard POSIX shell utilities.
- **Unavailable**: `rustc`, `cargo`, `godot` / `godot4` binaries, `zip`, and GPU/Vulkan display hardware.

Accordingly, **zero compiled binaries or fabricated test outputs have been produced**. All Rust code, GLSL shaders, GDScript editor/runtime integration, demo scenes, test suites, build scripts, and CI workflows are complete source deliverables ready for local compilation and GitHub Actions verification.

---

## Phase-by-Phase Status

| Phase | Scope | Implementation Status | Test / Build Status |
|---|---|---|---|
| **Phase 1 — Foundation** | Repo research, licensing (`THIRD_PARTY.md`), `.gdextension`, Rust GDExtension skeleton, `.gplus` v1 format, editor dock, demo scene | **Implemented** | **Not yet compiled/tested** (no `cargo`/`godot` in container) |
| **Phase 2 — Continuous LOD** | Spatial meshlets (`64`/`124`), QEM boundary-locked simplifier, DAG hierarchy, SSE cut selection with hysteresis, Compatibility `ArrayMesh` backend, material preservation | **Implemented** | **Not yet compiled/tested** |
| **Phase 3 — GPU Acceleration** | `RenderingDevice` compute shaders (`cull_meshlets.glsl`, `compact_indirect.glsl`, `hiz_cull.glsl`), `GeometryPlusGpuPipeline`, capability detection & Compatibility fallback | **Implemented** | **Not yet compiled/tested** |
| **Phase 4 — Memory & Adaptive** | Octahedral normal + quantized vertex + LZ4 compression, LRU page budget manager (`128 MB`–`1 GB`), root fallback protection, moving-avg adaptive FPS controller, low-end presets | **Implemented** | **Not yet compiled/tested** |
| **Phase 5 — Editor Polish** | Native Godot dock, import post-processor (`Generate Virtualized Geometry`), Undo/Redo scene-wide optimizer with preview, debug bounds drawer, CSV/JSON `BenchmarkRunner` | **Implemented** | **Not yet compiled/tested** |
| **Phase 6 — Stable Release** | Automated Rust integration tests, headless Godot smoke script, Linux/Windows build scripts, GitHub Actions CI, `GeometryPlus-v0.1.0.zip` packager | **Source & CI Ready** | **Pending CI / Local Runner** |
| **Phase 7 — Experimental** | Gated `sw_raster.glsl` software rasterizer prototype behind `experimental_sw_raster` flag | **Scaffolded (Gated)** | **Experimental / Disabled by default** |

---

## Open-Source Components & Licenses

- `godot-rust/gdext` (`godot = "=0.3.5"`, `MPL-2.0`)
- `zeux/meshoptimizer` & `clusterlod.h` / `meshopt` (`MIT` / `MIT OR Apache-2.0`, optional `meshopt-ffi` feature)
- `Arkaein/godotite` (`MIT`, architectural inspiration & boundary-locking DAG design ported to Rust)
- `HammerVala/NaniteGodot` (`MIT`, `RenderingDevice` compute culling architectural inspiration)
- `bytemuck`, `glam`, `lz4_flex`, `blake3`, `crc32fast` (permissive licenses)
- `hdrsniped/octahedral-impostor-lod-godot` (reviewed; excluded from v0.1.0 to avoid mixed custom attribution licensing)

---

## Known Limitations & Remaining Work

1. **Native Compilation**: Run `./scripts/test.sh` and `./scripts/build.sh` (Linux) or `.\scripts\test.ps1` and `.\scripts\build.ps1` (Windows) in an environment with Rust `>= 1.87.0` to verify compilation and generate `addons/geometry_plus/bin/` binaries.
2. **GPU Indirect Draw Submission**: `GeometryPlusGpuPipeline` computes compacted `DrawIndexedIndirectCommand` buffers on `RenderingDevice`, while Godot's public `CompositorEffect` API does not automatically inject arbitrary custom indirect draws into Forward+ `StandardMaterial3D` PBR lighting & shadow passes. Compatibility Mode remains the guaranteed full-PBR/shadow backend.
3. **Real Hardware Benchmarks**: Run `demo/scenes/demo_main.tscn` on target hardware (including Intel UHD / 8 GB RAM systems) using `BenchmarkRunner` to collect real measured CSV/JSON numbers.
