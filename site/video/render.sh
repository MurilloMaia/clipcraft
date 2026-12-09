#!/usr/bin/env bash
# Render the website's film (site/video/index.html, a HyperFrames composition) into site/media/.
#
#   cd site/video && npm ci && ./render.sh
#   ./render.sh whats-new    # the second film (whats-new/index.html)
#   ./render.sh --check      # only lint both compositions (what the Pages workflow runs)
#
# Needs Node (the version in .nvmrc), FFmpeg, and a Chrome that HyperFrames can drive (it finds
# an installed one, or `npx hyperframes browser` downloads one). The rendered files are committed,
# so the Pages workflow never needs any of this; run it again only when the film changes.
#
# It writes, for the first film (or clipcraft-whats-new* for the second):
#   site/media/clipcraft-film.mp4          H.264, 1920x1080, 30 fps, no sound
#   site/media/clipcraft-film-poster.jpg   the frame at 12 s (the pop-up with a search typed in:
#                                          the page's own heading already says the opening card)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
media="$root/site/media"
cd "$here"

# HyperFrames is only a local renderer here: no usage reports, no update check.
export HYPERFRAMES_NO_TELEMETRY=1 DO_NOT_TRACK=1 HYPERFRAMES_NO_UPDATE_CHECK=1

# The fonts and the icon come from the app's own assets, so nothing is stored twice.
for dir in . whats-new; do
  rm -rf "$dir/assets"
  mkdir -p "$dir/assets/fonts"
  cp "$root"/assets/fonts/inter-{regular,medium,semibold}.otf "$dir/assets/fonts/"
  cp "$root/assets/icons/clipcraft.svg" "$dir/assets/"
done
mkdir -p "$media"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

case "${1:-}" in
  --check)
    npx hyperframes lint .
    npx hyperframes lint whats-new
    exit 0
    ;;
  whats-new) src=whats-new name=clipcraft-whats-new poster=2.4 ;;
  "") src=. name=clipcraft-film poster=12 ;;
  *)
    echo "usage: $0 [--check | whats-new]" >&2
    exit 2
    ;;
esac
npx hyperframes lint "$src"

# A high-quality master from HyperFrames, then one FFmpeg pass to the size a web page should
# carry: CRF 27 keeps the interface text sharp, and +faststart lets it play while it downloads.
npx hyperframes render "$src" --fps 30 --quality high --output "$work/master.mp4"
ffmpeg -hide_banner -loglevel error -y -i "$work/master.mp4" \
  -an -c:v libx264 -preset veryslow -crf 27 -pix_fmt yuv420p -profile:v high \
  -movflags +faststart -map_metadata -1 "$media/$name.mp4"

npx hyperframes snapshot "$src" --at "$poster" --no-end --output "$work/poster"
ffmpeg -hide_banner -loglevel error -y -i "$work"/poster/frame-00-at-*.png \
  -vf scale=1600:-2 -q:v 4 -map_metadata -1 "$media/$name-poster.jpg"

ls -l "$media"
