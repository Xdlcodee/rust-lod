$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$Manifest = Join-Path $RootDir "rust\Cargo.toml"

Write-Host "[Geometry+] Running cargo fmt --check..."
cargo fmt --manifest-path $Manifest -- --check

Write-Host "[Geometry+] Running cargo clippy..."
cargo clippy --manifest-path $Manifest --all-targets -- -D warnings

Write-Host "[Geometry+] Running cargo test..."
cargo test --manifest-path $Manifest

Write-Host "[Geometry+] All Rust checks and tests passed."
