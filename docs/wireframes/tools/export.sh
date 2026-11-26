#!/bin/sh
# Export every frame of every page as PNG with FigCraft's own exporter.
# Usage: tools/export.sh <file.figcraft> <out-dir> [scale]
set -e
F="$1"; OUT="$2"; SCALE="${3:-1.5}"
for p in "00 Design system" "01 History" "02 Snippets" "03 Secrets" "04 Settings" "05 Pop-up" "06 Welcome" "07 Dialogs" "08 Toasts" "09 Tray menu" "10 Systems" "11 Themes" "12 Accessibility"; do
  d="$OUT/$(echo "$p" | tr 'A-Z ' 'a-z-')"
  mkdir -p "$d"
  figcraft-cli export "$F" -o "$d" --page "$p" --scale "$SCALE" > /dev/null
done
