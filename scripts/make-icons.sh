#!/usr/bin/env bash
# Regenerate assets/icons/ from the SVG artwork in assets/icons/ (clipcraft.svg and the
# hand-tuned clipcraft-<size>.svg files). Rendering and both container formats are generated
# in Rust (resvg), so the output is the same on every system.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo run --quiet -p clipcraft --example make_icons -- assets/icons
rm -rf assets/icons/ClipCraft.iconset
ls -l assets/icons assets/icons/png
