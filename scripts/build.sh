#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUST_DIR="$ROOT_DIR/rust"
BIN_DIR="$ROOT_DIR/addons/geometry_plus/bin"
DEMO_ADDONS="$ROOT_DIR/demo/addons"

mkdir -p "$BIN_DIR" "$DEMO_ADDONS"

echo "[Geometry+] Building Rust GDExtension (Linux x86_64 debug)..."
cargo build --manifest-path "$RUST_DIR/Cargo.toml"
cp "$RUST_DIR/target/debug/libgeometry_plus.so" "$BIN_DIR/libgeometry_plus.linux.template_debug.x86_64.so"

echo "[Geometry+] Building Rust GDExtension (Linux x86_64 release)..."
cargo build --manifest-path "$RUST_DIR/Cargo.toml" --release
cp "$RUST_DIR/target/release/libgeometry_plus.so" "$BIN_DIR/libgeometry_plus.linux.template_release.x86_64.so"

echo "[Geometry+] Syncing addons/geometry_plus -> demo/addons/geometry_plus..."
rm -rf "$DEMO_ADDONS/geometry_plus"
cp -R "$ROOT_DIR/addons/geometry_plus" "$DEMO_ADDONS/geometry_plus"

echo "[Geometry+] Linux build complete."
