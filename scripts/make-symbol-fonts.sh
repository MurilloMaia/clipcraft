#!/usr/bin/env bash
# Regenerate assets/fonts/: small subsets of free fonts with the symbols the app draws as text
# (⌘ ⌥ ⇧ ⌃ ⏎ ⌫ ↑ ↓ ✓ ✕ ⚠ ▾ … and the emoji in "Icons: emoji" mode). egui's own fonts don't
# have them, and on Linux the system may have no font with them either (apps/clipcraft/src/fonts.rs).
#
# Needs Docker. The fonts come from Debian bookworm's packages (fonts-dejavu-core,
# fonts-noto-core) and from egui's own Noto Emoji (epaint_default_fonts in the cargo registry).
# When the test in apps/clipcraft/src/fonts.rs names a missing character, add it to SYMBOLS and run this again.
#
# The Symbols tab of the pop-up (#428) adds two things. The plain symbols of
# assets/symbols/symbols.tsv (arrows, math, currency, ...; made by scripts/make-symbols-data.py)
# join SYMBOLS. And every emoji of that file is cut out of Noto Emoji (monochrome, v3.002, from
# the google/fonts repository at a fixed commit, checked against the SHA-256 below) into
# assets/fonts/symbols-emoji.ttf at the Regular weight: egui cannot draw colour fonts.
set -euo pipefail
cd "$(dirname "$0")/.."

NOTO_EMOJI_COMMIT=97b86ff6f36da243cc5de16185f9e82eebec2970
NOTO_EMOJI_SHA256=de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551
NOTO_EMOJI_LICENCE_SHA256=500bb1ccf43df7bbb522112f9133a52b16e1c35e809632f5d8609b179152de5b
fetch_dir=$(mktemp -d)
trap 'rm -rf "$fetch_dir"' EXIT
base="https://raw.githubusercontent.com/google/fonts/$NOTO_EMOJI_COMMIT/ofl/notoemoji"
curl -sfL -o "$fetch_dir/NotoEmoji.ttf" "$base/NotoEmoji%5Bwght%5D.ttf"
curl -sfL -o "$fetch_dir/OFL.txt" "$base/OFL.txt"
echo "$NOTO_EMOJI_SHA256  $fetch_dir/NotoEmoji.ttf" | shasum -a 256 -c -
echo "$NOTO_EMOJI_LICENCE_SHA256  $fetch_dir/OFL.txt" | shasum -a 256 -c -
cp "$fetch_dir/OFL.txt" assets/fonts/LICENSE-NotoEmoji.txt

SYMBOLS='←↑→↓↵␣⍽⇤⇥⇧⇪⇞⇟⊘⌃⌘⌥⌦⌨⌫⏎⏱▲▴▸▾▼◐◧◳☀☰⚙⚠✎✓✔✕⤢⧉ℹ●•🌙🎨👁📁📄📋📌🔍🔑🔒🔖🔧🕘🖼🗑🛡⋯⏸◑◨▤▔❓🔗🔻📥📤📶🖥🗔🙈'

emoji_dir=$(dirname "$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*epaint_default_fonts-*/fonts/NotoEmoji-Regular.ttf' | sort | tail -1)")
mkdir -p assets/fonts

# The Symbols tab's plain symbols (Greek is in Inter already) and its emoji.
emoji_groups='^(smileys|animals|food|travel|activities|objects|signs)$'
SYMBOLS="$SYMBOLS$(awk -F'\t' -v re="$emoji_groups" '$2 != "greek" && $2 !~ re { printf "%s", $1 }' assets/symbols/symbols.tsv)"
EMOJI=$(awk -F'\t' -v re="$emoji_groups" '$2 ~ re { printf "%s", $1 }' assets/symbols/symbols.tsv)

docker run --rm --label clipcraft=1 --name "clipcraft-428-fonts-$$" -e SYMBOLS="$SYMBOLS" -e EMOJI="$EMOJI" \
  -v "$PWD/assets/fonts":/out -v "$emoji_dir":/egui:ro -v "$fetch_dir":/fetch:ro debian:bookworm bash -euc '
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

# The emoji: Noto Emoji is one variable font; set it to the Regular weight and cut it down to
# the picker'"'"'s emoji (U+FE0F is left out: the font has no glyph for it, and the picker pastes
# the emoji with it).
from fontTools.varLib import instancer
emoji = sorted({ord(c) for c in os.environ["EMOJI"] if c != "️"})
font = TTFont("/fetch/NotoEmoji.ttf")
missing = [c for c in emoji if c not in font.getBestCmap()]
if missing:
    raise SystemExit("Noto Emoji has no glyph for: " + " ".join("U+%04X" % c for c in missing))
font = instancer.instantiateVariableFont(font, {"wght": 400})
opts = subset.Options()
opts.layout_features = []
opts.name_IDs = ["*"]
opts.notdef_outline = True
opts.hinting = False
opts.glyph_names = False
s = subset.Subsetter(opts)
s.populate(unicodes=emoji)
s.subset(font)
subset.save_font(font, "/out/symbols-emoji.ttf", opts)
print("symbols-emoji.ttf", len(emoji), "emoji")
PY
# LICENSE-DejaVu.txt is the LICENSE file of DejaVu (Bitstream Vera, Arev and TeX Gyre DJV Math),
# from https://github.com/dejavu-fonts/dejavu-fonts/blob/master/LICENSE, kept in the
# repository: the Debian copyright file leaves out the Arev section.
cp /usr/share/doc/fonts-noto-core/copyright /out/LICENSE-Noto.txt
'
ls -l assets/fonts
