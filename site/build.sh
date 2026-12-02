#!/usr/bin/env bash
# Build the ClipCraft website (https://murillomaia.github.io/clipcraft/) into a folder that
# GitHub Pages serves as is. The page itself is hand-written in site/src/; the pictures, icons
# and fonts are copied from where the app and the README already keep them, so no binary is
# stored twice in the repository. The film in site/media/ is rendered ahead of time from
# site/video/ (see site/video/README.md) and committed, so building needs no Node and no browser.
#
#   site/build.sh [out-dir]        # default: _site at the repository root
#
# Then check it with `python3 site/check.py [out-dir]`, and look at it by opening
# <out-dir>/index.html in a browser.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/_site}"

rm -rf "$out"
mkdir -p "$out/images" "$out/icons" "$out/fonts" "$out/media"

for file in index.html 404.html styles.css theme.js main.js robots.txt sitemap.xml; do
  cp "$root/site/src/$file" "$out/"
done

for image in history-light history-dark popup snippets appearance social-preview; do
  cp "$root/docs/images/$image.png" "$out/images/"
done

for media in clipcraft-film.mp4 clipcraft-film-poster.jpg clipcraft-film.en.vtt; do
  cp "$root/site/media/$media" "$out/media/"
done

cp "$root/assets/icons/clipcraft-32.svg" "$root/assets/icons/png/32.png" \
  "$root/assets/icons/png/256.png" "$out/icons/"

for font in inter-regular.otf inter-medium.otf inter-semibold.otf LICENSE-Inter.txt; do
  cp "$root/assets/fonts/$font" "$out/fonts/"
done

echo "Built the site in $out ($(du -sh "$out" | cut -f1))."
