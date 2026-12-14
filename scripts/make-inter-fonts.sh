#!/usr/bin/env bash
# Regenerate the Inter subsets in assets/fonts/: the interface font of the Slate look
# (docs/specs/slate.md §2.2), built into the app on every system, macOS included (apps/clipcraft/src/fonts.rs).
#
# Needs Docker. The fonts come from Debian bookworm's fonts-inter package (4.0~beta7+ds-1), whose
# font files are Inter 3.019 (git-0a5106e0b, https://github.com/rsms/inter), SIL Open Font License
# 1.1.
# Three static weights are kept (Regular, Medium, Semi Bold; no variable font), each cut down to
# the Unicode ranges below: Latin (every language ClipCraft translates that is written in it),
# Cyrillic (U+0400-04FF; Ukrainian and Russian, #265), Greek (U+0370-03FF) and the symbols the
# app writes as text (⌘ ⌥ ⇧ ⌃ ⏎ ⌫ ← ↑ → ↓ ✓ ⚠ ▾ …). Inter 3.019 has 254 of the 256 Cyrillic
# code points and 121 of the 144 Greek ones, and only one in Cyrillic Supplement (U+0500-052F),
# so that block is left out. Characters outside the ranges fall through to egui's fonts and
# the symbol subsets (scripts/make-symbol-fonts.sh); Chinese, Japanese, Korean and the
# right-to-left scripts have no font here yet.
#
# assets/fonts/LICENSE-Inter.txt is Inter's own LICENSE.txt at tag v3.19, copied as published
# (https://github.com/rsms/inter/blob/v3.19/LICENSE.txt). It names no Reserved Font Name, so the
# subsets may keep the name Inter.
set -euo pipefail
cd "$(dirname "$0")/.."

# Kept Unicode ranges (fontTools keeps only the characters Inter has in them).
RANGES='U+0020-007E,U+00A0-00FF,U+0100-017F,U+0192,U+02C6-02DC,U+0370-03FF,U+0400-04FF,U+2000-206F,U+20A0-20CF,U+2100-214F,U+2190-21FF,U+2200-22FF,U+2300-23FF,U+2460-24FF,U+25A0-25FF,U+2600-26FF,U+2700-27BF'

mkdir -p assets/fonts
# The container is labelled and named so it can be told from other projects' (AGENTS.md).
docker run --rm --init --label clipcraft=1 --name clipcraft-265-fonts -e RANGES="$RANGES" -v "$PWD/assets/fonts":/out debian:bookworm bash -euc '
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends fonts-inter python3-fonttools >/dev/null
dpkg -s fonts-inter | grep "^Version"
for w in Regular Medium SemiBold; do
  out=/out/inter-$(echo "$w" | tr "[:upper:]" "[:lower:]").otf
  python3 -m fontTools.subset "/usr/share/fonts/opentype/inter/Inter-$w.otf" \
    --unicodes="$RANGES" \
    --layout-features="kern,liga,calt,case,tnum" \
    --name-IDs="*" --name-languages="*" \
    --notdef-outline --no-hinting \
    --output-file="$out"
done
'
ls -l assets/fonts/inter-*.otf
