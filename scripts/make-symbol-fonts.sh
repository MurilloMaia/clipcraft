#!/usr/bin/env bash
# Regenerate assets/fonts/: small subsets of free fonts with the symbols the app draws as text
# (⌘ ⌥ ⇧ ⌃ ⏎ ⌫ ↑ ↓ ✓ ✕ ⚠ ▾ … and the emoji in "Icons: emoji" mode). egui's own fonts don't
# have them, and on Linux the system may have no font with them either (apps/clipcraft/src/fonts.rs).
#
# Needs Docker. The fonts come from Debian bookworm's packages (fonts-dejavu-core,
# fonts-noto-core) and from egui's own Noto Emoji (epaint_default_fonts in the cargo registry).
# When the test in apps/clipcraft/src/fonts.rs names a missing character, add it to SYMBOLS and run this again.
set -euo pipefail
cd "$(dirname "$0")/.."

SYMBOLS='←↑→↓↵␣⍽⇤⇥⇧⇪⇞⇟⊘⌃⌘⌥⌦⌨⌫⏎⏱▲▴▸▾▼◐◧◳☀☰⚙⚠✎✓✔✕⤢⧉ℹ●•🌙🎨👁📁📄📋📌🔍🔑🔒🔖🔧🕘🖼🗑🛡⋯⏸◑◨▤▔❓🔗🔻📥📤📶🖥🗔🙈'

emoji_dir=$(dirname "$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*epaint_default_fonts-*/fonts/NotoEmoji-Regular.ttf' | sort | tail -1)")
mkdir -p assets/fonts

docker run --rm -e SYMBOLS="$SYMBOLS" -v "$PWD/assets/fonts":/out -v "$emoji_dir":/egui:ro debian:bookworm bash -euc '
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends fonts-dejavu-core fonts-noto-core python3-fonttools >/dev/null
python3 -I - <<"PY"
import os
from fontTools import subset
from fontTools.ttLib import TTFont

# In order of preference: each symbol comes from the first font that has it.
sources = [
    ("symbols-dejavu.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ("symbols-noto2.ttf", "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf"),
    ("symbols-notomath.ttf", "/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf"),
    ("symbols-notoemoji.ttf", "/egui/NotoEmoji-Regular.ttf"),
]
wanted = [c for c in dict.fromkeys(os.environ["SYMBOLS"]) if not c.isspace()]
left = list(wanted)
for out, path in sources:
    cmap = TTFont(path).getBestCmap()
    mine = [c for c in left if ord(c) in cmap]
    left = [c for c in left if c not in mine]
    if not mine:
        continue
    opts = subset.Options()
    opts.layout_features = []
    opts.name_IDs = ["*"]  # keep the copyright and license names
    opts.notdef_outline = True
    font = subset.load_font(path, opts)
    s = subset.Subsetter(opts)
    s.populate(unicodes=[ord(c) for c in mine])
    s.subset(font)
    subset.save_font(font, "/out/" + out, opts)
    print(out, "".join(mine))
if left:
    raise SystemExit("no font has: " + "".join(left))
PY
# LICENSE-DejaVu.txt is the LICENSE file of DejaVu (Bitstream Vera, Arev and TeX Gyre DJV Math),
# from https://github.com/dejavu-fonts/dejavu-fonts/blob/master/LICENSE, kept in the
# repository: the Debian copyright file leaves out the Arev section.
cp /usr/share/doc/fonts-noto-core/copyright /out/LICENSE-Noto.txt
'
ls -l assets/fonts
