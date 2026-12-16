#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="$ROOT_DIR/rust/Cargo.toml"

echo "[Geometry+] Running cargo fmt --check..."
cargo fmt --manifest-path "$MANIFEST" -- --check

echo "[Geometry+] Running cargo clippy..."
cargo clippy --manifest-path "$MANIFEST" --all-targets -- -D warnings

echo "[Geometry+] Running cargo test..."
cargo test --manifest-path "$MANIFEST"

echo "[Geometry+] All Rust checks and tests passed."
