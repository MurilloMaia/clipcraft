# The Symbols tab (#428)

The third tab of the quick pop-up: emoji and symbols to search by name, browse by group and
paste. This page has the decisions the issue asked to settle first, with their numbers, and
how the data and the fonts are made.

## How emoji are drawn

egui draws glyph outlines in one colour. It cannot draw a colour emoji font on any system:
not the bitmaps of Noto Color Emoji (`CBDT`), not its `COLRv1` version, not Apple Color Emoji
(`sbix`) and not Segoe UI Emoji (`COLR`). The system's own picker is out of reach too, and
differs on each system. So the options were:

| Option | What it costs | Verdict |
| --- | --- | --- |
| A. A colour emoji font | Noto Color Emoji: 10.7 MB (bitmaps) or 5.0 MB (`COLRv1`), at the pinned upstream commit | Out: egui cannot draw it, whatever the size |
| B. A monochrome emoji font | Noto Emoji (monochrome, v3.002, SIL OFL 1.1) cut to the 1,377 emoji of Emoji 15.1 that are one character: **759,008 bytes** | **Chosen** |
| C. The system's emoji font at run time | Nothing bundled | Out: same limit as A, and it would differ on each system |
| D. Symbols only | Nothing for emoji | Not needed: B is acceptable |

So the grid draws emoji in the text colour, in Noto Emoji's outline style, the same on macOS,
Windows and Linux. The app that receives the paste draws the real emoji, in colour. The
detail panel says so by showing the code points under the large glyph.

What B leaves out: a **flag, a skin tone, a family, a keycap or any other emoji made of several
characters joined** (zero-width joiners, regional indicators, skin tone modifiers). Showing
one needs text shaping that egui does not do; it would draw the parts one after another. They
are not offered; a later change can add them when the grid can draw a picture in their place.
An emoji that is one character with U+FE0F after it (❤️) is pasted with it and drawn without it
(no font has a glyph for U+FE0F).

## Sizes

Measured on macOS (arm64), `cargo build --release -p clipcraft` (`strip = true`), at the same
commit before and after:

| | Bytes |
| --- | --- |
| Binary before the tab | 27,101,184 |
| Binary after, names compiled in as text | 29,396,624 (+2,295,440) |
| **Binary after, names deflated (now)** | **28,389,440 (+1,288,256, +4.8 %)** |
| the emoji font `assets/fonts/symbols-emoji.ttf` | 759,008 |
| the symbol subset `symbols-dejavu.ttf`, which grew from 19,960 to 61,176 | 41,216 |
| the names and search words, 12 languages (`assets/symbols/names-*.tsv.z`; 1,380,951 as text) | 390,591 |
| the list of characters (`symbols.tsv`) | 21,952 |
| the code and the new strings in 11 languages | about 76,000 |

The names are raw deflate, made by `scripts/make-symbols-data.py` with Python's `zlib` (level 9)
and read with `miniz_oxide` (already in the dependency tree through the image and png crates;
now a direct dependency of the app at the same version, so no new crate). Nothing inflates
them at start-up: a language's names are inflated and indexed the first time the Symbols tab
or its search needs them (English always, as every language falls back on it, plus the app's
own) and kept in a `OnceLock`. That takes about 38 ms for English and Russian together in a
release build, and holds roughly half a megabyte of text per language from then on. If inflating
fails (damaged file, wrong number of lines) the tab shows "Symbols could not be loaded" and
nothing else; the app goes on.

## Where the data comes from

[`scripts/make-symbols-data.py`](../../scripts/make-symbols-data.py) writes `assets/symbols/`.
Standard library only; it downloads each source from a fixed address and stops when a file's
SHA-256 is not the pinned one, so the output is reproducible:

- **Which emoji, their order and their groups:** `emoji-test.txt` of Unicode Emoji **15.1**,
  from unicode.org. 15.1 is the newest version Noto Emoji 3.002 draws (`make-symbol-fonts.sh`
  stops if an emoji has no glyph).
- **Names and search words:** CLDR **49.0.0** annotations (`cldr-json`), for the twelve
  languages of the app (`pt` is the app's `pt-BR`). A character CLDR names in English only
  shows the English name in the other languages.
- **The plain symbols:** every character CLDR names in the ranges for arrows, mathematical
  operators, currency, general punctuation, geometric shapes and the Latin-1 symbols, plus a
  short list the script writes out (keys ⌘ ⌥ ⇧ ⌃ ⏎ ⌫ ⇥, Greek letters, fractions, super- and
  subscript digits, ✓ ★ ♥ and a few more) with English names written for ClipCraft. A
  character with no glyph in any bundled font is left out (`NO_GLYPH` in the script).
- **Licence:** the Unicode License v3 (`assets/symbols/LICENSE-Unicode.txt`), which `deny.toml`
  allows. Recorded in ATTRIBUTION.md and NOTICE.

`symbols.tsv` has one line per character, in display order: the text that is pasted, a tab,
the group. `names-<code>.tsv.z` is, once inflated, text with the same lines in the same order: name, a
tab, search words joined by `|`; an empty line means "use the English one".

To regenerate: `python3 scripts/make-symbols-data.py`, then `scripts/make-symbol-fonts.sh`
(Docker, `debian:bookworm`; it reads `symbols.tsv` for the characters to put in the fonts), then
`cargo test fonts::`.

## The fonts

`apps/clipcraft/src/fonts.rs` has two families of its own for the tab, so no interface text
changes: `clipcraft-emoji` (the emoji font, then the symbols' fonts) and `clipcraft-symbols`
(Inter, egui's fonts and all the symbol subsets, **also on macOS**, where the interface fonts
leave the subsets out and lean on the system). The test
`every_glyph_the_symbols_tab_can_show_is_covered` checks every character of the picker against
them, with and without the subsets in the interface fonts, and checks that the emoji font alone
draws every emoji.

## What is kept

The last 24 characters you picked, most recent first, are in `settings.json` as
`recent_symbols`. They are kept on disk, and not only in memory, because a "recent" list that
is empty after every start is little use; it holds only the characters (never a search), none of
which is private. Older files read as an empty list, and an older ClipCraft ignores the field.
A picked character goes to the clipboard marked as seen, so the history never saves it.

## Keys

| Key (default) | Does | Keymap id |
| --- | --- | --- |
| Tab | History, Snippets, Symbols, round | `popup.switch` |
| h / l (Vim keys) | the tab before / after | `list.vim_left`, `list.vim_right` |
| ← → ↑ ↓ | move the cursor over the grid | `symbols.left`, `symbols.right`, `list.up`, `list.down` |
| ⌘[ ⌘] (Ctrl) | the group before / after (⌘← is a text key, so the keymap does not take it) | `symbols.group_prev`, `symbols.group_next` |
| ⏎ | paste the character under the cursor | `list.use` |
| ⌘⏎ | copy only | `list.copy_only` |
| ⌘1 to ⌘9 | the first nine cells | the quick keys |
| Esc | clear the search, then close | `list.escape` |

No global shortcut opens the pop-up on this tab: History and Snippets have one each, in
`settings.json` (`hotkey_history`, `hotkey_snippets`); a third would be a setting, a row in
Settings → Shortcuts and a tour step of its own. It is left for another issue. Tab, the
pop-up's tab segments and the Vim keys all reach it.

Check pictures: `CLIPCRAFT_OPEN_POPUP=symbols` opens the tab, `CLIPCRAFT_SYMBOLS=<group>|recent`
picks the group (`recent` also seeds a few recent characters) and `CLIPCRAFT_SEARCH` types a
search ([testing.md](testing.md)).
