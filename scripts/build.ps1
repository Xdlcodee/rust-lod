$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$RustDir = Join-Path $RootDir "rust"
$BinDir = Join-Path $RootDir "addons\geometry_plus\bin"
$DemoAddons = Join-Path $RootDir "demo\addons"

New-Item -ItemType Directory -Force -Path $BinDir | Out-Null
New-Item -ItemType Directory -Force -Path $DemoAddons | Out-Null

Write-Host "[Geometry+] Building Rust GDExtension (Windows x86_64 debug)..."
cargo build --manifest-path "$RustDir\Cargo.toml"
Copy-Item "$RustDir\target\debug\geometry_plus.dll" "$BinDir\geometry_plus.windows.template_debug.x86_64.dll" -Force

Write-Host "[Geometry+] Building Rust GDExtension (Windows x86_64 release)..."
cargo build --manifest-path "$RustDir\Cargo.toml" --release
Copy-Item "$RustDir\target\release\geometry_plus.dll" "$BinDir\geometry_plus.windows.template_release.x86_64.dll" -Force

Write-Host "[Geometry+] Syncing addons\geometry_plus -> demo\addons\geometry_plus..."
$DemoPluginDir = Join-Path $DemoAddons "geometry_plus"
if (Test-Path $DemoPluginDir) { Remove-Item $DemoPluginDir -Recurse -Force }
Copy-Item (Join-Path $RootDir "addons\geometry_plus") $DemoPluginDir -Recurse -Force

Write-Host "[Geometry+] Windows build complete."
