#!/usr/bin/env bash
# Regenerate assets/icons/ from the icon drawn in src/app_icon.rs.
# The .icns step needs macOS (iconutil); the PNG and .ico files are made anywhere.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo run --quiet --example make_icons -- assets/icons
if command -v iconutil >/dev/null; then
  iconutil -c icns assets/icons/ClipCraft.iconset -o assets/icons/clipcraft.icns
fi
rm -rf assets/icons/ClipCraft.iconset
ls -l assets/icons
