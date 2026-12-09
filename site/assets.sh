#!/usr/bin/env bash
# Make the website's own, lighter copies of two kinds of file that live elsewhere in the
# repository, and commit them, so that building the site still needs only Python:
#
#   docs/images/<name>.png        ->  site/media/images/<name>.webp   (lossless WebP)
#   assets/fonts/inter-*.otf      ->  site/media/fonts/inter-*.woff2  (the same font, WOFF2)
#
# Run it after a screenshot in docs/images/ or an Inter file in assets/fonts/ changes:
#
#   site/assets.sh
#
# It needs cwebp (libwebp) and Python's fontTools with brotli (`pip install fonttools brotli`).
# It also writes site/media/SOURCES.sha256, the checksum of every source next to the copy made
# from it; site/check.py compares them, so a copy that is behind its source fails the check.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
images="$root/site/media/images"
fonts="$root/site/media/fonts"
list="$root/site/media/SOURCES.sha256"

command -v cwebp >/dev/null || { echo "site/assets.sh needs cwebp (libwebp)." >&2; exit 1; }
python3 -c "import fontTools.ttLib.woff2, brotli" 2>/dev/null \
  || { echo "site/assets.sh needs fontTools and brotli: pip install fonttools brotli" >&2; exit 1; }

mkdir -p "$images" "$fonts"
: > "$list"

sum() { shasum -a 256 "$1" | cut -d' ' -f1; }

# The screenshots the page shows. social-preview.png stays a PNG: link previews want one.
for name in history-light history-dark popup popup-light snippets snippets-dark appearance; do
  cwebp -quiet -lossless -z 9 "$root/docs/images/$name.png" -o "$images/$name.webp"
  echo "$(sum "$root/docs/images/$name.png")  docs/images/$name.png  site/media/images/$name.webp" >> "$list"
done

for name in inter-regular inter-medium inter-semibold; do
  python3 -m fontTools.ttLib.woff2 compress -o "$fonts/$name.woff2" "$root/assets/fonts/$name.otf" >/dev/null 2>&1
  echo "$(sum "$root/assets/fonts/$name.otf")  assets/fonts/$name.otf  site/media/fonts/$name.woff2" >> "$list"
done

echo "Wrote $(wc -l < "$list" | tr -d ' ') files; see site/media/SOURCES.sha256."
