# Geometry+ — Virtualized Geometry & Continuous LOD for Godot 4

**Geometry+** is an open-source, Nanite-inspired virtualized geometry and automatic clustered hierarchical Level of Detail (HLOD) plugin for **Godot 4 (4.3+)**, written in **Rust (GDExtension)** and **GDScript**, developed by **SNSR**.

> **Environment / Build Notice**: This repository was generated in an environment without `rustc`/`cargo` or the Godot 4 binary installed. Therefore, precompiled binaries under `addons/geometry_plus/bin/` are **not** included yet—please compile the Rust GDExtension locally using `./scripts/build.sh` (Linux) or `.\scripts\build.ps1` (Windows), or download build artifacts from GitHub Actions (`.github/workflows/build.yml`). See `DEVELOPMENT_STATUS.md` for exact test and build status.

---

## Key Features

- **No .NET Required**: Pure Rust native GDExtension + GDScript editor UI; works with standard Godot 4.3+.
- **Continuous Clustered Hierarchical LOD**: Splits meshes into `64`-vertex / `124`-triangle meshlets, constructs a crack-free DAG hierarchy with boundary vertex locking, and selects per-cluster LOD cuts from screen-space error with hysteresis.
- **Dual Rendering Backends**:
  - **Compatibility Mode**: Works across Compatibility (OpenGL), Mobile, and Forward+ renderers with full native `StandardMaterial3D`, `ShaderMaterial`, lighting, shadows, GI, and fog support.
  - **GPU-Driven Mode**: Uses `RenderingDevice` compute shaders (`cull_meshlets.glsl`, `compact_indirect.glsl`, optional reverse-Z `hiz_cull.glsl`) with automatic hardware capability detection and safe fallback to Compatibility Mode.
- **Low-End Hardware First**: Built-in `Battery Saver` and `Low-end PC` presets (128 MB streaming budget, capped preprocessing threads, reduced meshlet budgets for Intel UHD / integrated GPUs / 8 GB RAM systems).
- **`.gplus` Versioned Binary Cache**: BLAKE3 content-hashed, CRC32-verified, LZ4-compressed geometry pages with LRU streaming and resilient resident fallback LODs.
- **Integrated Editor Dock & Scene Optimizer**: One-click `Optimize Selected Mesh`, Undo/Redo `Optimize Entire Scene` preview (preserving skeletons, collisions, particles, and materials), debug overlays, and CSV/JSON benchmarking.

---

## Quick Installation (Once Native Binaries Are Built)

1. Build native binaries (see below) or extract a release package (`GeometryPlus-v0.1.0.zip`) so `addons/geometry_plus/bin/` contains the compiled library for your OS (`libgeometry_plus.linux.template_debug.x86_64.so` / `geometry_plus.windows.template_debug.x86_64.dll`, etc.).
2. Copy `addons/geometry_plus/` into your Godot 4.3+ project's `addons/` folder.
3. Open Godot → **Project → Project Settings → Plugins** → Enable **Geometry+**.
4. Use the **Geometry+** dock to optimize any selected `MeshInstance3D` or an entire scene.

---

## Building from Source

### Prerequisites
- **Rust** (stable `>= 1.87.0` for `godot = "0.3.5"`): https://rustup.rs/
- **Godot 4.3+** (standard edition)
- **C/C++ compiler** (only if enabling the optional `meshopt-ffi` feature; pure-Rust mode builds with `cargo` alone)

### Linux (`x86_64`)
```bash
chmod +x scripts/build.sh scripts/test.sh scripts/package.sh
./scripts/test.sh
./scripts/build.sh
```

### Windows (`x86_64`, PowerShell)
```powershell
.\scripts\test.ps1
.\scripts\build.ps1
```

Compiled shared libraries are automatically copied to `addons/geometry_plus/bin/`.

---

## Troubleshooting

- **Plugin fails to load in Godot**: Confirm `addons/geometry_plus/bin/` contains the `.so`/`.dll` matching your OS and build target (`debug` vs `release`), and verify Godot version is `4.3` or newer.
- **GPU-Driven Mode falls back to Compatibility Mode**: Your active renderer is `Compatibility` (OpenGL) or the GPU lacks required `RenderingDevice` compute/indirect features. Compatibility Mode renders natively with full lighting/shadows.
- **Running the Demo Project**: Open `demo/project.godot` in Godot 4.3+ after running `scripts/build.sh` or `scripts/build.ps1`.

---

## Licensing

- Newly written Geometry+ files are offered under the **MIT License** (`/LICENSE-MIT`).
- The original repository `/LICENSE` (GNU AGPL-3.0) is preserved in the repository root.
- Third-party attributions and MPL-2.0 (`godot-rust/gdext`) notices are documented in `/THIRD_PARTY.md`.