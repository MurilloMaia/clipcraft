#!/usr/bin/env bash
# Regenerate assets/icons/ from the SVG artwork in assets/icons/ (clipcraft.svg and the
# hand-tuned clipcraft-<size>.svg files). Rendering is done in Rust (resvg), so the PNG and
# .ico files come out the same on every system. The .icns step needs macOS (iconutil).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo run --quiet --example make_icons -- assets/icons
if command -v iconutil >/dev/null; then
  iconutil -c icns assets/icons/ClipCraft.iconset -o assets/icons/clipcraft.icns
else
  echo "iconutil not found (not macOS): clipcraft.icns was left as it was" >&2
fi
rm -rf assets/icons/ClipCraft.iconset
ls -l assets/icons assets/icons/png
