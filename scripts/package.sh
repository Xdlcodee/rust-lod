#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_ZIP="$ROOT_DIR/GeometryPlus-v0.1.0.zip"

cd "$ROOT_DIR"
rm -f "$OUT_ZIP"
zip -r "$OUT_ZIP" addons/geometry_plus LICENSE LICENSE-MIT THIRD_PARTY.md README.md -x "addons/geometry_plus/bin/.gitkeep"
echo "[Geometry+] Created distribution archive: $OUT_ZIP"
