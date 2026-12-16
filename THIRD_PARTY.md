# Third-Party Licenses, Attributions, and Research References

This document lists all open-source repositories, crates, and research references evaluated or integrated by **Geometry+** (developed by **SNSR**).

---

## 1. Runtime & Build Dependencies (Rust Crates)

### godot-rust (`gdext`)
- **Repository**: https://github.com/godot-rust/gdext
- **Crate**: `godot = "=0.3.5"` (feature `api-4-3`)
- **License**: Mozilla Public License 2.0 (`MPL-2.0`)
- **Use**: Native Rust GDExtension bindings for Godot 4.3+ (`#[derive(GodotClass)]`, `ExtensionLibrary`, `ArrayMesh`, `RenderingDevice`, `Node3D`, `Resource`).
- **MPL-2.0 Notice**: `gdext` is used unmodified as a Cargo dependency. Any future modifications to MPL-2.0-covered files must remain under MPL-2.0 with source availability preserved.

### meshoptimizer & `meshopt` Rust Bindings
- **Upstream C++ Repository**: https://github.com/zeux/meshoptimizer (Arseny Kapoulkine)
- **ClusterLOD Reference**: https://github.com/zeux/meshoptimizer/blob/master/demo/clusterlod.h
- **Rust Crate**: `meshopt` (`0.7` / `gwihlidal/meshopt-rs`: https://github.com/gwihlidal/meshopt-rs)
- **License**: `MIT` (upstream `meshoptimizer` and `clusterlod.h`); `MIT OR Apache-2.0` (`meshopt` crate)
- **Use**: Reference algorithms for meshlet generation (`max_vertices = 64`, `max_triangles = 124`), vertex cache/fetch optimization, edge-collapse simplification, boundary locking, and spatial clustering.
- **Note**: In `rust/Cargo.toml`, `meshopt` is exposed behind an optional `meshopt-ffi` feature flag so the crate can also build in pure-Rust mode via our verified pure-Rust meshlet/QEM simplifier module when a C++ toolchain is unavailable, or link directly to `meshoptimizer` when `meshopt-ffi` is enabled.

### `bytemuck`
- **Repository**: https://github.com/Lokathor/bytemuck
- **Crate**: `bytemuck = { version = "1.21.0", features = ["derive"] }`
- **License**: `Zlib OR Apache-2.0 OR MIT`
- **Use**: Zero-copy casting (`Pod`, `Zeroable`) for `#[repr(C)]` Rust structs whose binary layouts match GLSL SSBO structures in `addons/geometry_plus/shaders/`.

### `glam`
- **Repository**: https://github.com/bitshifter/glam-rs
- **Crate**: `glam = "0.29.2"`
- **License**: `MIT OR Apache-2.0`
- **Use**: Vector/matrix math, bounding sphere construction, frustum plane extraction, and screen-space error projection.

### `lz4_flex`
- **Repository**: https://github.com/PSeitz/lz4_flex
- **Crate**: `lz4_flex = "0.11.3"`
- **License**: `MIT`
- **Use**: Pure-Rust fast compression/decompression for `.gplus` geometry pages during streaming.

### `blake3`
- **Repository**: https://github.com/BLAKE3-team/BLAKE3
- **Crate**: `blake3 = "1.5.5"`
- **License**: `CC0-1.0 OR Apache-2.0`
- **Use**: Deterministic content hashing of source mesh buffers, plugin version, and optimization settings for `.gplus` cache invalidation.

---

## 2. Evaluated Open-Source Godot LOD & Nanite-Inspired Projects

### Godotite
- **Repository**: https://github.com/Arkaein/godotite (Matt Heinzen)
- **License**: `MIT`
- **Evaluated Components**:
  - Seamless hierarchical DAG cluster LOD concept and crack-free boundary vertex locking.
  - Material surface preservation without custom shader rewrites in compatibility rendering.
  - UID/hash-based deterministic `.dag`/cache asset referencing.
- **Adaptation in Geometry+**: Ported away from C#/.NET entirely into pure Rust (`rust/src/hierarchy/`) + GDScript (`addons/geometry_plus/editor/`) so standard Godot 4 (non-.NET) is supported out of the box.

### NaniteGodot
- **Repository**: https://github.com/HammerVala/NaniteGodot
- **License**: `MIT`
- **Evaluated Components**:
  - Godot 4 `RenderingDevice` compute shader pipeline layout for meshlet frustum culling, screen-space error selection, and indirect draw command generation.
  - Storage buffer packing conventions for meshlets and bounds.
- **Adaptation in Geometry+**: Re-implemented cleanly in `rust/src/rendering/` and `addons/geometry_plus/shaders/` with explicit GPU capability probes, safe render-thread lifecycle management, and automatic fallback to Compatibility Mode.

### Godot Nanite Research (`godot-nanite`)
- **Repository**: https://github.com/Cyan232/godot-nanite (public index unavailable during remote probe; studied as architectural reference per prompt)
- **Adaptation in Geometry+**: Zero custom C++ engine module dependencies; all GPU and scene interactions strictly use public Godot 4 GDExtension, `RenderingServer`, `RenderingDevice`, and `CompositorEffect` APIs.

### Octahedral Impostor LOD for Godot
- **Repository**: https://github.com/hdrsniped/octahedral-impostor-lod-godot
- **License**: Custom Freeware / Attribution Required (free for private and commercial use; requires crediting `hdrsniped`).
- **Status in Geometry+**: **Not copied or bundled** in v0.1.0 to keep Geometry+ 100% MIT/MPL-2.0 clean without mixed custom license terms. Optional distant-object octahedral impostor support is documented as a future opt-in extension point.

---

## 3. Repository License Notice

- The base imported repository (`Xdlcodee/godot-_lod`) included `LICENSE` (GNU Affero General Public License v3.0). That file is preserved unchanged at `/LICENSE`.
- Newly authored Geometry+ code in `rust/` and `addons/geometry_plus/` carries dual compatibility metadata (`LICENSE-MIT` at `/LICENSE-MIT`), subject to upstream `LICENSE` terms where distributed together in this repository.
