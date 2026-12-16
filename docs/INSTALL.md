# Geometry+ Installation & Build Guide

## 1. End-User Installation (With Precompiled Binaries)

1. Download `GeometryPlus-v0.1.0.zip` (generated from CI artifacts or `./scripts/package.sh`).
2. Extract it into the root of your Godot 4.3+ project so `res://addons/geometry_plus/` exists.
3. Open your project in **Godot 4.3+** (standard edition — no .NET required).
4. Navigate to **Project → Project Settings → Plugins**.
5. Enable **Geometry+**.
6. Open the **Geometry+** dock on the upper-right dock slot.

---

## 2. Building Native Binaries From Source

### Requirements
- Rust `>= 1.87.0` (`rustup toolchain install stable`)
- Godot `4.3` or newer

### Linux (`x86_64`)
```bash
chmod +x scripts/build.sh scripts/test.sh scripts/package.sh
./scripts/test.sh
./scripts/build.sh
./scripts/package.sh
```

### Windows (`x86_64`)
```powershell
.\scripts\test.ps1
.\scripts\build.ps1
```

### Optional: Enabling C++ `meshoptimizer` FFI
By default, Geometry+ compiles in pure-Rust mode (`rust/src/meshlets/` and `rust/src/hierarchy/qem.rs`) so zero C++ compiler setup is required. If you have Clang/MSVC installed and wish to link upstream `meshoptimizer` via `meshopt`:
```bash
cargo build --manifest-path rust/Cargo.toml --release --features meshopt-ffi
```

---

## 3. Troubleshooting

- **`Native GDExtension not compiled/loaded` in Dock**: Ensure `addons/geometry_plus/bin/` contains the `.so` (Linux) or `.dll` (Windows) matching your platform and editor architecture (`x86_64`).
- **GPU-Driven Mode disabled in Dock**: Your project is running under the Compatibility (OpenGL) renderer or your GPU driver did not expose `RenderingDevice` compute/indirect capabilities. Compatibility Mode remains active with full native lighting and shadows.
- **Exported Games**: Include `addons/geometry_plus/geometry_plus.gdextension` and `addons/geometry_plus/bin/` in your export template resources. Scenes using `GeometryPlusInstance3D` do not depend on `plugin.gd` (editor-only) at runtime.
