#!/usr/bin/env python3
"""Regenerate assets/symbols/: the emoji and symbols of the pop-up's Symbols tab (#428), with
their names and search words in the app's fourteen languages.

    python3 scripts/make-symbols-data.py [--cache DIR]

Standard library only. It downloads four kinds of file from fixed addresses, checks each against
the SHA-256 written below (a changed file stops the run), and writes:

  assets/symbols/symbols.tsv      one line per picker entry, in display order: text TAB group
  assets/symbols/names-<tag>.tsv.z  one line per entry, same order: name TAB word|word|...
                                  (an empty line: no name in that language, the English one
                                  is used), as raw deflate (zlib level 9, no header), which the
                                  app inflates the first time the tab is used
  assets/symbols/LICENSE-Unicode.txt

Sources (all under the Unicode License v3, which deny.toml allows):
  * emoji-test.txt of Emoji 15.1: which emoji exist, their order and groups. 15.1 is the newest
    version the bundled Noto Emoji (v3.002) draws; scripts/make-symbol-fonts.sh checks that every
    emoji here has a glyph.
  * CLDR 49.0.0 annotations (cldr-json): names and search words per language.
  * The symbols that are no emoji (arrows, math, currency, punctuation, shapes) are picked by
    Unicode range from what CLDR names; the keys (⌘ ⌥ ⇧ ...), Greek letters, fractions and a few
    more that CLDR has no name for are written below with English names only.

Only single characters are used: a picture drawn from a sequence (flag, skin tone, family) needs
shaping that egui does not do, so those are left out (docs/dev/symbols.md).
"""

import argparse
import hashlib
import json
import pathlib
import sys
import urllib.request
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "symbols"

CLDR = "https://raw.githubusercontent.com/unicode-org/cldr-json/49.0.0/cldr-json/cldr-annotations-full/annotations/{}/annotations.json"
EMOJI_TEST = "https://unicode.org/Public/emoji/15.1/emoji-test.txt"
LICENSE = "https://www.unicode.org/license.txt"
# The app's languages, as CLDR names them (pt is Brazilian Portuguese, the app's pt-BR; zh is
# Simplified Chinese, the app's zh-Hans).
LANGS = ["en", "pt", "es", "de", "fr", "it", "nl", "pl", "tr", "sv", "uk", "ru", "ja", "zh"]

# SHA-256 of each downloaded file.
PINS = {
    "emoji-test.txt": "d876ee249aa28eaa76cfa6dfaa702847a8d13b062aa488d465d0395ee8137ed9",
    "license.txt": "e7a93b009565cfce55919a381437ac4db883e9da2126fa28b91d12732bc53d96",
    "ann-en.json": "6b6b6e0e5f211bc31cf3fa39f385d80dea6cd19ee19bbc6db9071fce3ae5d360",
    "ann-pt.json": "a64a01f9906ec754487d4d903caa6fb62ee9613047a1c8cfd1c82a0216f0df5e",
    "ann-es.json": "f4149459f74207b235e673f62f5671c06ac97ae53f2c1d100e1eae40e54c5306",
    "ann-de.json": "4cf155867afb33b66b935edaac882e316c9c96a675e9c4a39af35c07f382d87c",
    "ann-fr.json": "8448e38ec2e5a377dbaa0b9a552b46cb1d1674c972208836ab5ab52311600f1d",
    "ann-it.json": "4333f166919774b795429eab5c747ef020837f9e635b83eed1cab35aac8f6d9c",
    "ann-nl.json": "08d9d7678d3d411b8da584f49593f07ca040e31d835754202268f10c30beef9b",
    "ann-pl.json": "e087a47a215f4aef65bdb3b6cb7bc3a3b195323a8b653650fb6812f9c0c6fe34",
    "ann-tr.json": "fb0e681274bfc627e8008935034618e362ec832e15b70bed1c095d89951de03f",
    "ann-sv.json": "15bda553e4817f499574668557393c0c5eca4b64aebef546d0a4f3a5ef0498e0",
    "ann-uk.json": "33a612c15a1a715511817c56d6c1319ebffd60e62d25d4a158eacfb769bbdff6",
    "ann-ru.json": "21120cb44093843460276e571d1671a322f2bd2399cceaab4531d362ad75f62a",
    "ann-ja.json": "e42dacabf2eee0aab36c168c995efeaf8add896f8940c5ee86a809d85c2816e7",
    "ann-zh.json": "7d49968f977021fefe6ceea2613e0313de5ea416d8f3c0a8fe3032c9b7f2ebfb",
}

# The emoji-test groups, as the picker's categories.
EMOJI_GROUPS = {
    "Smileys & Emotion": "smileys",
    "People & Body": "smileys",
    "Animals & Nature": "animals",
    "Food & Drink": "food",
    "Travel & Places": "travel",
    "Activities": "activities",
    "Objects": "objects",
    "Symbols": "signs",
    "Flags": "signs",
}

# Order of the categories in the picker (the Rust side has the same list).
ORDER = ["smileys", "animals", "food", "travel", "activities", "objects", "signs",
         "arrows", "math", "currency", "marks", "shapes", "keys", "greek"]

# Plain symbols: (group, ranges of code points taken from what CLDR names, single characters).
SYMBOLS = [
    ("keys", [], "⌘⌥⇧⌃⏎⌫⌦⇥⇤⇪⏏␣↵⌤"),
    ("arrows", [(0x2190, 0x21FF)], ""),
    ("math", [(0x2200, 0x22FF)], "±×÷¬°µ⁻⁄¹²³⁰⁴⁵⁶⁷⁸⁹ⁿ₀₁₂₃₄₅₆₇₈₉½⅓⅔¼¾⅛⅜⅝⅞"),
    ("currency", [(0x20A0, 0x20CF)], "$¢£¥¤"),
    ("marks", [(0x2000, 0x2070)], "©®™℗℠№℃℉¡¿«»§¶·´¨♪♭♯✓✔✗✘★☆☐☑☒♠♣♥♦♀♂☎✉✂✦❖☮☯☺♻"),
    ("shapes", [(0x25A0, 0x25FF)], ""),
    ("greek", [], "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρςστυφχψω"),
]

# Not in CLDR: (name, search words), English only.
EXTRA = {
    "⌘": ("Command key", "cmd mac apple place of interest"),
    "⌥": ("Option key", "alt opt mac"),
    "⇧": ("Shift key", "shift upper"),
    "⌃": ("Control key", "ctrl caret"),
    "⏎": ("Return key", "enter return"),
    "⌫": ("Delete key", "backspace delete erase"),
    "⌦": ("Forward delete key", "delete erase"),
    "⇥": ("Tab key", "tab tabulator"),
    "⇤": ("Back tab key", "tab shift backtab"),
    "⇪": ("Caps lock key", "caps lock capital"),
    "⏏": ("Eject key", "eject"),
    "␣": ("Space key", "space blank"),
    "↵": ("Return arrow", "enter return carriage"),
    "⌤": ("Enter key", "enter"),
    "✓": ("Check mark", "tick yes done"),
    "✔": ("Heavy check mark", "tick yes done"),
    "✗": ("Ballot x", "cross no wrong"),
    "✘": ("Heavy ballot x", "cross no wrong"),
    "★": ("Black star", "star favorite filled"),
    "☆": ("White star", "star favorite outline"),
    "☐": ("Ballot box", "checkbox empty"),
    "☑": ("Ballot box with check", "checkbox done"),
    "☒": ("Ballot box with x", "checkbox cross"),
    "♠": ("Spade suit", "cards poker"),
    "♣": ("Club suit", "cards poker"),
    "♥": ("Heart suit", "cards poker love"),
    "♦": ("Diamond suit", "cards poker"),
    "♀": ("Female sign", "woman venus"),
    "♂": ("Male sign", "man mars"),
    "☎": ("Telephone", "phone call"),
    "✉": ("Envelope", "mail letter email"),
    "✂": ("Scissors", "cut"),
    "✦": ("Four pointed star", "sparkle"),
    "❖": ("Diamond with cross", "ornament"),
    "☮": ("Peace sign", "peace"),
    "☯": ("Yin yang", "balance"),
    "☺": ("Smiling face", "smile happy"),
    "♻": ("Recycling symbol", "recycle green"),
    "℠": ("Service mark", "sm"),
    "🔟": ("Keycap 10", "number ten"),
    "№": ("Numero sign", "number no"),
    "℃": ("Degree Celsius", "temperature centigrade"),
    "℉": ("Degree Fahrenheit", "temperature"),
    "¤": ("Currency sign", "generic currency money"),
    "⁰": ("Superscript zero", "power exponent"),
    "⁴": ("Superscript four", "power exponent"),
    "⁵": ("Superscript five", "power exponent"),
    "⁶": ("Superscript six", "power exponent"),
    "⁷": ("Superscript seven", "power exponent"),
    "⁸": ("Superscript eight", "power exponent"),
    "⁹": ("Superscript nine", "power exponent"),
    "ⁿ": ("Superscript n", "power exponent"),
    "₀": ("Subscript zero", "index"),
    "₁": ("Subscript one", "index"),
    "₂": ("Subscript two", "index chemistry"),
    "₃": ("Subscript three", "index"),
    "₄": ("Subscript four", "index"),
    "₅": ("Subscript five", "index"),
    "₆": ("Subscript six", "index"),
    "₇": ("Subscript seven", "index"),
    "₈": ("Subscript eight", "index"),
    "₉": ("Subscript nine", "index"),
    "½": ("One half", "fraction 1/2"),
    "⅓": ("One third", "fraction 1/3"),
    "⅔": ("Two thirds", "fraction 2/3"),
    "¼": ("One quarter", "fraction 1/4"),
    "¾": ("Three quarters", "fraction 3/4"),
    "⅛": ("One eighth", "fraction 1/8"),
    "⅜": ("Three eighths", "fraction 3/8"),
    "⅝": ("Five eighths", "fraction 5/8"),
    "⅞": ("Seven eighths", "fraction 7/8"),
}

KEYS = set("⌘⌥⇧⌃⏎⌫⌦⇥⇤⇪⏏␣↵⌤")

# Named by CLDR, but in none of the fonts the app bundles.
NO_GLYPH = set("₶₷₿")

GREEK = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
         "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi",
         "chi", "psi", "omega"]


def fetch(cache: pathlib.Path, name: str, url: str) -> bytes:
    path = cache / name
    if not path.exists():
        req = urllib.request.Request(url, headers={"User-Agent": "clipcraft-data-script"})
        path.write_bytes(urllib.request.urlopen(req, timeout=60).read())
    data = path.read_bytes()
    got = hashlib.sha256(data).hexdigest()
    if PINS[name] == "PIN":
        print(f'    "{name}": "{got}",')
    elif got != PINS[name]:
        sys.exit(f"{name} changed upstream: {got} is not the pinned {PINS[name]}")
    return data


def greek_names():
    """Name and words of each Greek letter, from its place in the alphabet."""
    out = {}
    upper = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ"
    lower = "αβγδεζηθικλμνξοπρστυφχψω"
    for i, n in enumerate(GREEK):
        out[upper[i]] = (f"Greek capital letter {n.capitalize()}", f"{n} greek uppercase")
        low = lower[i] if n != "sigma" else "σ"
        out[low] = (f"Greek small letter {n}", f"{n} greek lowercase")
    out["ς"] = ("Greek small letter final sigma", "sigma greek lowercase")
    return out


def clean_words(name: str, words: list) -> list:
    """The search words that add something: not repeated, not already a word of the name."""
    seen = set(w.lower() for w in name.replace("-", " ").split())
    out = []
    for w in words:
        key = w.lower()
        if key in seen or "\t" in w or "|" in w:
            continue
        seen.add(key)
        out.append(w)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", default=str(ROOT / "target" / "symbols-cache"))
    args = ap.parse_args()
    cache = pathlib.Path(args.cache)
    cache.mkdir(parents=True, exist_ok=True)

    emoji_test = fetch(cache, "emoji-test.txt", EMOJI_TEST).decode()
    licence = fetch(cache, "license.txt", LICENSE)
    ann = {}
    for lang in LANGS:
        data = json.loads(fetch(cache, f"ann-{lang}.json", CLDR.format(lang)))
        ann[lang] = data["annotations"]["annotations"]
    if "PIN" in PINS.values():
        sys.exit("fill in PINS with the lines above")

    # Emoji: single characters, with or without the variation selector, in emoji-test order.
    entries = []  # (text, group)
    presentation = set()  # emoji that draw as pictures without U+FE0F
    group = None
    for line in emoji_test.splitlines():
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        if not line.strip() or line.startswith("#"):
            continue
        cps, rest = line.split(";", 1)
        if rest.split("#")[0].strip() != "fully-qualified":
            continue
        cps = [int(x, 16) for x in cps.split()]
        if not (len(cps) == 1 or (len(cps) == 2 and cps[1] == 0xFE0F)):
            continue
        if len(cps) == 1:
            presentation.add(cps[0])
        if group in EMOJI_GROUPS:
            entries.append(("".join(map(chr, cps)), EMOJI_GROUPS[group]))
    emoji_count = len(entries)

    # Plain symbols.
    extra = dict(EXTRA)
    extra.update(greek_names())
    taken = set()
    plain = {g: [] for g in ORDER}
    for grp, ranges, chars in SYMBOLS:
        for ch in chars:
            if ch not in taken:
                taken.add(ch)
                plain[grp].append(ch)
    for grp, ranges, _ in SYMBOLS:
        found = []
        for key in ann["en"]:
            if len(key) != 1 or key in taken or key in NO_GLYPH:
                continue
            cp = ord(key)
            if cp in presentation:
                continue
            if any(lo <= cp <= hi for lo, hi in ranges):
                found.append(key)
        for ch in sorted(found):
            taken.add(ch)
            plain[grp].append(ch)
    for grp in ORDER[7:]:
        for ch in plain[grp]:
            entries.append((ch, grp))

    # Names.
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "symbols.tsv").write_text("".join(f"{t}\t{g}\n" for t, g in entries), encoding="utf-8")
    for lang in LANGS:
        lines = []
        for text, _ in entries:
            key = text.replace("️", "")
            a = ann[lang].get(key) or ann[lang].get(text)
            if text in KEYS and lang != "en":
                lines.append("")  # CLDR names these as arrows; the key names are English only
            elif text in extra and (a is None or text in KEYS):
                name, words = extra[text]
                lines.append(f"{name}\t{'|'.join(clean_words(name, words.split()))}")
            elif a is None:
                lines.append("")
            else:
                name = a["tts"][0]
                lines.append(f"{name}\t{'|'.join(clean_words(name, a.get('default', [])))}")
        text = ("\n".join(lines) + "\n").encode("utf-8")
        z = zlib.compressobj(9, zlib.DEFLATED, -15)
        (OUT / f"names-{lang}.tsv.z").write_bytes(z.compress(text) + z.flush())
        (OUT / f"names-{lang}.tsv").unlink(missing_ok=True)
    (OUT / "LICENSE-Unicode.txt").write_bytes(licence)

    # What is missing in English would show a character with no name.
    nameless = [t for t, _ in entries if not (ann["en"].get(t.replace("️", "")) or t in extra)]
    print(f"{len(entries)} entries ({emoji_count} emoji), without an English name: {''.join(nameless)!r}")
    for lang in LANGS:
        raw = (OUT / f"names-{lang}.tsv.z").read_bytes()
        n = sum(1 for l in zlib.decompress(raw, -15).decode().splitlines() if l)
        size = len(raw)
        print(f"  {lang}: {n} names, {size} bytes")


if __name__ == "__main__":
    main()
