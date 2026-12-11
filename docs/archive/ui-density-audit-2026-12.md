# Visual audit for #339: UI density, typography and window sizes

Build: `origin/release/0.18.0` at 7660ee2 (debug build of `clipcraft` 0.17.0). Date: 2026-12-11.
Pictures: 417 PNGs, kept outside the repository (screenshots are review evidence, not files to commit). They are re-rendered with `--screenshot` and the hooks listed below; the file names in this note are those renders.

## How the pictures were made (and the data guard)

- Every run was `clipcraft --screenshot <png>` and nothing else. Each run was started through `env -i` with `HOME` and `CLIPCRAFT_DATA_DIR` both pointing at a fresh `mktemp -d` folder, removed afterwards. `CLIPCRAFT_ALLOW_REAL_DATA` was never set. No `--headless`, no other mode. All data in the pictures is the sample data (a "memory only (sample data)" line shows in Secrets and Backup & data). The real data folder, the keychain, `/Applications` and any installed or running ClipCraft were never touched. After the last run no `clipcraft` process was left.
- No app code was changed by the audit; this note is its record.
- Hooks used: `CLIPCRAFT_SIZE`, `CLIPCRAFT_DENSITY=compact|comfortable|spacious`, `CLIPCRAFT_SCALE=0.9|1.0|1.15|1.3`, `CLIPCRAFT_LANG=en|de`, `CLIPCRAFT_THEME`, `CLIPCRAFT_START_TAB`, `CLIPCRAFT_SELECT*`, `CLIPCRAFT_OPEN_DIALOG|POPOVER|POPUP|WELCOME|TOUR|PICKER`, `CLIPCRAFT_TAB`, `CLIPCRAFT_SETTINGS_SCROLL`, and the sample-data hooks (`CLIPCRAFT_COLORS`, `FILES`, `SMART`, `MARKS`, `RICH`, `XML`, `PINS`, `QUEUE`, `PICK*`, `SNIPPET_ITEMS`, `NESTED`, `EMPTY`, `PAUSED`, `AI_*`, `RULES`, `KEYMAP`, `UPDATE`, `TOAST`, `BANNER`, `HISTORY`, `SHOW_HINTS`, `SPLASH`, `GALLERY`).
- **Density and interface scale do have hooks** (`CLIPCRAFT_DENSITY`, `CLIPCRAFT_SCALE`), documented in `docs/dev/testing.md` "Window and look". No settings.json workaround was needed.

## Matrix design

- Sizes: default 1100x680, narrow 860x560, minimum 760x480 (`window::MIN_SIZE`, points; the screenshot PNG is 1x so px = pt at scale 1.0).
- Part A (60): 3 densities x 4 scales (0.9, 1.0, 1.15, 1.3), English, default size, for History, Snippets, Secrets, Settings > Appearance and the pop-up (720x480).
- Part B (104): 26 screens and states x narrow and minimum x English and German, comfortable, scale 1.0. Screens: History (text, picture, secret, no matches), Snippets, Insert picker, `{` list, Secrets, two dialogs, two welcome pages, all 14 Settings pages.
- Part C (142): every screen and its main states once at the default size in English (history item kinds, filters, banners, toasts, queue, hints strip, pop-up variants, snippet editor states, secrets states, 25 dialogs and pop-overs, AI confirmations and gallery, tour cards, welcome, splash, components gallery, 14 Settings pages).
- Part D (18): Light, High contrast and Sepia on History, Snippets, Secrets, Appearance, pop-up and a keyboard-focus picture.
- Part E (44): the smallest window at each non-default scale (684x432 at 0.9, 874x552 at 1.15, 988x624 at 1.3, since the app's own minimum grows with the scale) in English and German, and the pop-up at its "real" size per scale (see H1: the size is ignored for the pop-up).
- Part F (44): the part of each Settings page below the first screen (scroll 600 and 1300 in English at the default size; 600 in German at the minimum size) and the "Test a text" panel.
- Part G (4): "Test a text" of Settings > Privacy in English and German.
- Total: 417 pictures. "Other combinations only where a problem shows up": Part E and F were added after the first look showed where layouts change (the rail at 1.3, Settings scrolling).

## What was checked and the result in short

- **Contrast: no failure found.** Sampled from the pictures (anti-aliased worst pixel, so the real ratio is at least this): secondary text on dark 7.2:1, placeholder in dark 6.6:1 and in Light 6.4:1, selected-row secondary text 5.1:1, accent text 7.9:1, warning orange 8.7:1, status bar 11:1, Light secondary text 5.6:1, Sepia placeholder 7.5:1, High contrast 13.6:1. Matches `theme/tests/contrast.rs`, which asserts 4.5:1 and 3:1 across every palette.
- **Focus: visible everywhere it was reachable with `CLIPCRAFT_TAB`** (nav items, row pin and bin buttons, toggles, folder rows, Insert picker row, text fields). Ring colour against its background 6.6:1 in Dark; also visible in Light, Sepia and High contrast (`D-focus-*`).
- **Control sizes:** buttons, icon buttons and toggles are at least about 26 px tall at scale 1.0 in every picture; the smallest are the row pin and bin buttons that appear on hover and focus (about 26 px). Nothing below 24 px was found.
- **Overlap or clipping of controls:** none in the main window at any density, scale, size or language, except where listed under findings. The layout switches to an icon rail at about 850 pt wide and below, and to a folder drop-down on Snippets; this is deliberate and clean at every size checked.
- Delete is moved into "More actions" when the detail panel is narrow (history, snippets, secrets at scale 1.3, and the narrow pop-up); this is documented in `detail.rs::action_row`, so it is not a finding.
- Long texts that are cut (list rows, folder names, snippet descriptions) end in an ellipsis in every picture; whether they carry a tooltip cannot be seen in a still picture (see "Could not render").

## Findings

| id | severity | title | pictures |
|---|---|---|---|
| F1 | P3 | The keyboard shortcuts strip cuts five labels with an ellipsis | `C-history-hints.png` |
| F2 | P3 | Snippet pop-overs are not kept inside a small window | `B-snippets-insert-760x480-en.png`, `B-snippets-insert-760x480-de.png`, `B-snippets-insert-860x560-de.png`, `B-snippets-brace-860x560-en.png` |
| F3 | P3 | "Try a text" in the rule catalogue shows two "Finds" lines with different alignment | `C-dlg-rules-try.png` |
| F4 | P3 | German: space before "…" in six strings, and a language name left in English in a sentence | `G-rules-test-s500-de.png`, `B-set-appearance-760x480-de.png` |
| F5 | P3 | Settings: the section list does not show Backup & data, Help and About at 680 pt high | `C-set-general.png`, `A-appearance-compact-0.9.png`, `A-appearance-spacious-1.15.png` |
| F6 | P3 | Settings at the minimum size: the section drop-down and the page title say the same thing and take 100 pt of 480 | `B-set-general-760x480-en.png`, `B-set-history-760x480-de.png` |
| F7 | P3 | The welcome dialog keeps its height on short pages and leaves a 200 pt gap | `B-welcome3-860x560-en.png`, `C-welcome2.png` |
| F8 | P2 (to confirm) | Pop-up at Large and Larger interface size: footer buttons overlap and header buttons are clipped | `A-popup-comfortable-1.15.png`, `A-popup-comfortable-1.3.png`, `E-popup-1.15-en.png`, `E-popup-1.3-de.png` |
| H1 | P3 | Hook gap: `CLIPCRAFT_SIZE` is ignored for the pop-up | `E-popup-1.3-en.png` (720x480 although 936x624 was asked) |
| H2 | P3 | Hook gap: nothing opens the snippet "More actions" menu (Duplicate) | not renderable |
| H3 | P3 | Hook gap: `CLIPCRAFT_SETTINGS_SCROLL` past the end of a page shows an empty page | `F-set-general-s600-de-min.png`, `F-set-exclude-s600-en.png` |

### F1 (P3) The shortcuts strip cuts labels
`C-history-hints.png` (`CLIPCRAFT_SHOW_HINTS=1`, default size, English): in the "Keyboard shortcuts" strip these labels end in "...": "Copy link without tra...", "Copy link as Markdo...", "Move, keeping the sel...", "Clear the selection or...", "Copy color as HEX, ...". The strip is momentary (it shows while the key is held) so there is no tooltip to read the rest. Suggested fix: give the strip a column layout that wraps these labels to two lines or shortens the five labels.

### F2 (P3) Snippet pop-overs are not kept inside a small window
- `B-snippets-insert-760x480-en.png`: at the minimum size the Insert picker (opens above the button) is taller than the window; the date-format chips, the "{date+7d}" preview and its own Insert button are below the bottom edge and only reachable by scrolling inside the pop-over (the scrollbar is a thin line at its right edge).
- `B-snippets-insert-760x480-de.png`, `B-snippets-insert-860x560-de.png`: in German the descriptions wrap to more lines, so the cut comes earlier (the "Tage Wochen Monate Jahre" row is half cut at 760x480; the format chips are not visible at 860x560). In English at 860x560 the whole picker fits.
- `B-snippets-brace-860x560-en.png`: the `{` suggestion list is anchored under the caret and its last row sits on top of the status bar ("Open from any app" shows behind it).
Suggested fix: place and cap both pop-overs to the window (max height = window height minus the status bar, open below when there is more room, sticky footer for the Insert button).

### F3 (P3) "Try a text": two "Finds" lines
`C-dlg-rules-try.png`: an expanded rule shows "Finds Invoice for 529.982.247-25, call ..." (what it found in the typed text) and, two lines below, "Finds  CPF: 529.982.247-25" (a catalogue example). The two labels are the same word at different indents (268 px and 302 px / 355 px), so it reads as one broken table. Also "No rule matches this text." sits above "2 found" in the catalogue, which can read as a contradiction. Suggested fix: label the first "In your text" and align both value columns.

### F4 (P3) German polish
- Six German strings have a space before the ellipsis, 40 do not: `crates/clipcraft-i18n/locales/de.yml` lines 1795, 1842, 1843, 2074, 2085, 2089 ("Regel hinzufügen …", "Eigene Regel erstellen …", "{} bearbeiten …", "Speicher freigeben …", "Wird gemessen …", "Text im Bild wird gelesen …"). Seen in `G-rules-test-s500-de.png` ("Regel hinzufügen …" beside "Verlauf löschen..." style buttons).
- `B-set-appearance-760x480-de.png`: "Dieser Computer ist auf English eingestellt." The language name is inserted in English inside a German sentence ("Englisch"). Suggested fix: translate the language name there or phrase it without the name.

### F5 (P3) Settings section list is cut at 680 pt
At the default window height the 14 sections plus the group headings do not fit: "AI tools" is half faded and Backup & data, Help and About need a scroll in the list (`C-set-general.png`, `A-appearance-compact-0.9.png`, and every Settings picture at 680 pt or less). The list has a scrollbar but no cue that three sections are below. Suggested fix: let the list shrink its group spacing, or add a visible "more" fade and keep the active section scrolled into view.

### F6 (P3) Settings at the minimum size wastes height
At 760x480 (below about 850 pt the section list turns into a drop-down) the top shows "Settings [General v]" and then the page title "General" again; together with the page's own top spacing about 100 pt of 480 are used before the first setting (`B-set-general-760x480-en.png`, all 28 `B-set-*-760x480-*` pictures). Only about 330 pt of settings are visible. Suggested fix: drop the page title when the drop-down shows the same text, or put both in one row.

### F7 (P3) Welcome dialog gap
The welcome dialog has one fixed height. Page 2 ("Let ClipCraft paste for you") and page 3 ("Private by default") have two or four lines, so 200 pt of empty card sit between the text and the buttons (`C-welcome2.png`, `C-welcome3.png`, `B-welcome3-860x560-en.png`, `B-welcome3-760x480-de.png`). Not a defect for use. Suggested fix: size the card to the tallest page only when it fits, or centre the text block.

### F8 (P2, to confirm) Pop-up at Large and Larger interface size
`A-popup-comfortable-1.15.png`, `A-popup-comfortable-1.3.png` (and spacious/compact, and `E-popup-1.15-en.png`, `E-popup-1.3-en.png`, `E-popup-1.15-de.png`, `E-popup-1.3-de.png`): in the 720x480 frame the footer words "Settings..." and "Clear history..." overlap each other (at 1.3 also "Open ClipCraft": three words on top of each other), the 4th header button (window/size toggle) is cut at 1.15 and missing at 1.3, and the search placeholder reads "Search hist...". At 0.9 and 1.0 it is clean in English and German.
**Unconfirmed:** the screenshot run always draws the pop-up in 720x480 px whatever `CLIPCRAFT_SIZE` says (H1). The real pop-up sets its size in points (`popup_size`), and egui multiplies points by the zoom, so the real window may grow with the scale and be fine. I could not run a real pop-up (rules: screenshot mode only). Suggested fix: confirm with the real pop-up at Large and Larger on a small display; if it overlaps, size the pop-up by `popup_size() * zoom` or let the footer wrap.

### H1 (P3) Hook gap: pop-up size
`CLIPCRAFT_SIZE` has no effect on `CLIPCRAFT_OPEN_POPUP` (the PNG is always 720x480, or 380x480 with `CLIPCRAFT_POPUP_PREVIEW=off`; `E-popup-1.3-en.png` was requested at 936x624). So the pop-up cannot be pictured at its real size for an interface scale other than Normal. Fix: honour `CLIPCRAFT_SIZE` for the pop-up, or multiply the pop-up size by `CLIPCRAFT_SCALE` in the screenshot run; list it in docs/dev/testing.md "Window and look".

### H2 (P3) Hook gap: snippet More actions
No hook opens the Snippets "More actions" menu, so "Duplicate" (0.17.0) could not be pictured. History's More menu can be shown with `CLIPCRAFT_OPEN_TOUR=detail:2` and `CLIPCRAFT_TOUR_PHASE=shown`, Snippets has nothing like it. Fix: add e.g. `CLIPCRAFT_OPEN_POPOVER=snippet-more` and a line in docs/dev/testing.md. The row is "Not rendered" in the matrix notes below.

### H3 (P3) Hook gap: scroll past the end
`CLIPCRAFT_SETTINGS_SCROLL=600` on a page shorter than 600 pt (General at 760x480 German, Exclusions at 1100x680) draws an empty page below the title (`F-set-general-s600-de-min.png`, `F-set-exclude-s600-en.png`). A user can't scroll past the end, so this is only the hook; clamp the offset. Also the docs for `CLIPCRAFT_OPEN_DIALOG=rules-test` should say "Test a text" is below the first screen and needs `CLIPCRAFT_SETTINGS_SCROLL=500` to `700` (without it the picture shows no dialog, `C-dlg-rules-test.png`).

## Could not render

- Snippets "More actions" menu and the Duplicate entry (H2).
- The pop-up at its real size at interface sizes above Normal (H1).
- Hover and tooltip states (hooks cannot hover): whether cut list rows show their full text in a tooltip, and the hover look of row buttons.
- The tray and menu-bar menus, global-shortcut registration and a drag with the real pointer: `--screenshot` does not draw them.
- Windows and Linux look: this audit ran on macOS only (the screenshot uses the macOS build).
- The accessibility tree (`--screenshot` does not dump it): names and roles of hand-drawn controls were not checked.

## Notes on by-design behaviour (not findings)

- Scale 1.3 at 1100x680 drops the sidebar to an icon rail and the Snippets folder list to a drop-down, and moves Delete into More actions; the app's minimum window grows with the scale (`window.rs`), so 988x624 at 1.3 is the smallest real window (Part E: clean in English and German).
- Truncated rows end in "..."; the selected row is the one that matters for the full text, and its detail panel shows it in full.

---

## Issues opened

- Draft 1: [#409](https://github.com/MurilloMaia/clipcraft/issues/409)
- Draft 2: [#410](https://github.com/MurilloMaia/clipcraft/issues/410)
- Draft 3: [#411](https://github.com/MurilloMaia/clipcraft/issues/411)
- Draft 4: [#412](https://github.com/MurilloMaia/clipcraft/issues/412)
- Draft 5: [#413](https://github.com/MurilloMaia/clipcraft/issues/413)
- Draft 6: [#414](https://github.com/MurilloMaia/clipcraft/issues/414)
- Draft 7: [#415](https://github.com/MurilloMaia/clipcraft/issues/415)
- Draft 8: [#416](https://github.com/MurilloMaia/clipcraft/issues/416)
- Draft 9: [#417](https://github.com/MurilloMaia/clipcraft/issues/417)

Draft 1 (F8) is filed as P3 with `needs-repro`: the real pop-up sizes itself in points, which egui scales with the zoom, so the overlap is probably only in the screenshot hook's fixed 720×480 frame.

## Matrix (one row per picture; "OK" or a finding id)

The pictures for one row are named in the second column; the folder is ``.
Parts: A = density x scale (English, default size). B = minimum (760x480) and narrow (860x560) in English and German. C = every screen and state once. D = other themes. E = the smallest window per scale and the pop-up per scale. F = Settings pages below the first screen. G = Test a text.
Not rendered (no hook): Snippets "More actions" / Duplicate (H2); the pop-up at its real size at scale 1.15 and 1.3 (H1).

| # | picture | screen | state | density | scale | size | lang | theme | result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | `A-appearance-comfortable-0.9.png` | appearance | default | comfortable | 0.9 | 1100x680 | en | Dark | F5 |
| 2 | `A-appearance-comfortable-1.0.png` | appearance | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 3 | `A-appearance-comfortable-1.15.png` | appearance | default | comfortable | 1.15 | 1100x680 | en | Dark | F5 |
| 4 | `A-appearance-comfortable-1.3.png` | appearance | default | comfortable | 1.3 | 1100x680 | en | Dark | OK |
| 5 | `A-appearance-compact-0.9.png` | appearance | default | compact | 0.9 | 1100x680 | en | Dark | F5 |
| 6 | `A-appearance-compact-1.0.png` | appearance | default | compact | 1.0 | 1100x680 | en | Dark | F5 |
| 7 | `A-appearance-compact-1.15.png` | appearance | default | compact | 1.15 | 1100x680 | en | Dark | F5 |
| 8 | `A-appearance-compact-1.3.png` | appearance | default | compact | 1.3 | 1100x680 | en | Dark | OK |
| 9 | `A-appearance-spacious-0.9.png` | appearance | default | spacious | 0.9 | 1100x680 | en | Dark | F5 |
| 10 | `A-appearance-spacious-1.0.png` | appearance | default | spacious | 1.0 | 1100x680 | en | Dark | F5 |
| 11 | `A-appearance-spacious-1.15.png` | appearance | default | spacious | 1.15 | 1100x680 | en | Dark | F5 |
| 12 | `A-appearance-spacious-1.3.png` | appearance | default | spacious | 1.3 | 1100x680 | en | Dark | OK |
| 13 | `A-history-comfortable-0.9.png` | history | text item selected | comfortable | 0.9 | 1100x680 | en | Dark | OK |
| 14 | `A-history-comfortable-1.0.png` | history | text item selected | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 15 | `A-history-comfortable-1.15.png` | history | text item selected | comfortable | 1.15 | 1100x680 | en | Dark | OK |
| 16 | `A-history-comfortable-1.3.png` | history | text item selected | comfortable | 1.3 | 1100x680 | en | Dark | OK |
| 17 | `A-history-compact-0.9.png` | history | text item selected | compact | 0.9 | 1100x680 | en | Dark | OK |
| 18 | `A-history-compact-1.0.png` | history | text item selected | compact | 1.0 | 1100x680 | en | Dark | OK |
| 19 | `A-history-compact-1.15.png` | history | text item selected | compact | 1.15 | 1100x680 | en | Dark | OK |
| 20 | `A-history-compact-1.3.png` | history | text item selected | compact | 1.3 | 1100x680 | en | Dark | OK |
| 21 | `A-history-spacious-0.9.png` | history | text item selected | spacious | 0.9 | 1100x680 | en | Dark | OK |
| 22 | `A-history-spacious-1.0.png` | history | text item selected | spacious | 1.0 | 1100x680 | en | Dark | OK |
| 23 | `A-history-spacious-1.15.png` | history | text item selected | spacious | 1.15 | 1100x680 | en | Dark | OK |
| 24 | `A-history-spacious-1.3.png` | history | text item selected | spacious | 1.3 | 1100x680 | en | Dark | OK |
| 25 | `A-popup-comfortable-0.9.png` | popup | temporary item selected | comfortable | 0.9 | 720x480 | en | Dark | OK |
| 26 | `A-popup-comfortable-1.0.png` | popup | temporary item selected | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 27 | `A-popup-comfortable-1.15.png` | popup | temporary item selected | comfortable | 1.15 | 720x480 | en | Dark | F8 |
| 28 | `A-popup-comfortable-1.3.png` | popup | temporary item selected | comfortable | 1.3 | 720x480 | en | Dark | F8 |
| 29 | `A-popup-compact-0.9.png` | popup | temporary item selected | compact | 0.9 | 720x480 | en | Dark | OK |
| 30 | `A-popup-compact-1.0.png` | popup | temporary item selected | compact | 1.0 | 720x480 | en | Dark | OK |
| 31 | `A-popup-compact-1.15.png` | popup | temporary item selected | compact | 1.15 | 720x480 | en | Dark | F8 |
| 32 | `A-popup-compact-1.3.png` | popup | temporary item selected | compact | 1.3 | 720x480 | en | Dark | F8 |
| 33 | `A-popup-spacious-0.9.png` | popup | temporary item selected | spacious | 0.9 | 720x480 | en | Dark | OK |
| 34 | `A-popup-spacious-1.0.png` | popup | temporary item selected | spacious | 1.0 | 720x480 | en | Dark | OK |
| 35 | `A-popup-spacious-1.15.png` | popup | temporary item selected | spacious | 1.15 | 720x480 | en | Dark | F8 |
| 36 | `A-popup-spacious-1.3.png` | popup | temporary item selected | spacious | 1.3 | 720x480 | en | Dark | F8 |
| 37 | `A-secrets-comfortable-0.9.png` | secrets | default | comfortable | 0.9 | 1100x680 | en | Dark | OK |
| 38 | `A-secrets-comfortable-1.0.png` | secrets | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 39 | `A-secrets-comfortable-1.15.png` | secrets | default | comfortable | 1.15 | 1100x680 | en | Dark | OK |
| 40 | `A-secrets-comfortable-1.3.png` | secrets | default | comfortable | 1.3 | 1100x680 | en | Dark | OK |
| 41 | `A-secrets-compact-0.9.png` | secrets | default | compact | 0.9 | 1100x680 | en | Dark | OK |
| 42 | `A-secrets-compact-1.0.png` | secrets | default | compact | 1.0 | 1100x680 | en | Dark | OK |
| 43 | `A-secrets-compact-1.15.png` | secrets | default | compact | 1.15 | 1100x680 | en | Dark | OK |
| 44 | `A-secrets-compact-1.3.png` | secrets | default | compact | 1.3 | 1100x680 | en | Dark | OK |
| 45 | `A-secrets-spacious-0.9.png` | secrets | default | spacious | 0.9 | 1100x680 | en | Dark | OK |
| 46 | `A-secrets-spacious-1.0.png` | secrets | default | spacious | 1.0 | 1100x680 | en | Dark | OK |
| 47 | `A-secrets-spacious-1.15.png` | secrets | default | spacious | 1.15 | 1100x680 | en | Dark | OK |
| 48 | `A-secrets-spacious-1.3.png` | secrets | default | spacious | 1.3 | 1100x680 | en | Dark | OK |
| 49 | `A-snippets-comfortable-0.9.png` | snippets | default | comfortable | 0.9 | 1100x680 | en | Dark | OK |
| 50 | `A-snippets-comfortable-1.0.png` | snippets | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 51 | `A-snippets-comfortable-1.15.png` | snippets | default | comfortable | 1.15 | 1100x680 | en | Dark | OK |
| 52 | `A-snippets-comfortable-1.3.png` | snippets | default | comfortable | 1.3 | 1100x680 | en | Dark | OK |
| 53 | `A-snippets-compact-0.9.png` | snippets | default | compact | 0.9 | 1100x680 | en | Dark | OK |
| 54 | `A-snippets-compact-1.0.png` | snippets | default | compact | 1.0 | 1100x680 | en | Dark | OK |
| 55 | `A-snippets-compact-1.15.png` | snippets | default | compact | 1.15 | 1100x680 | en | Dark | OK |
| 56 | `A-snippets-compact-1.3.png` | snippets | default | compact | 1.3 | 1100x680 | en | Dark | OK |
| 57 | `A-snippets-spacious-0.9.png` | snippets | default | spacious | 0.9 | 1100x680 | en | Dark | OK |
| 58 | `A-snippets-spacious-1.0.png` | snippets | default | spacious | 1.0 | 1100x680 | en | Dark | OK |
| 59 | `A-snippets-spacious-1.15.png` | snippets | default | spacious | 1.15 | 1100x680 | en | Dark | OK |
| 60 | `A-snippets-spacious-1.3.png` | snippets | default | spacious | 1.3 | 1100x680 | en | Dark | OK |
| 61 | `B-dlg-clear-760x480-de.png` | dlg-clear | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 62 | `B-dlg-clear-760x480-en.png` | dlg-clear | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 63 | `B-dlg-clear-860x560-de.png` | dlg-clear | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 64 | `B-dlg-clear-860x560-en.png` | dlg-clear | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 65 | `B-dlg-secret-760x480-de.png` | dlg-secret | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 66 | `B-dlg-secret-760x480-en.png` | dlg-secret | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 67 | `B-dlg-secret-860x560-de.png` | dlg-secret | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 68 | `B-dlg-secret-860x560-en.png` | dlg-secret | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 69 | `B-history-760x480-de.png` | history | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 70 | `B-history-760x480-en.png` | history | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 71 | `B-history-860x560-de.png` | history | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 72 | `B-history-860x560-en.png` | history | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 73 | `B-history-image-760x480-de.png` | history-image | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 74 | `B-history-image-760x480-en.png` | history-image | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 75 | `B-history-image-860x560-de.png` | history-image | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 76 | `B-history-image-860x560-en.png` | history-image | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 77 | `B-history-nomatch-760x480-de.png` | history-nomatch | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 78 | `B-history-nomatch-760x480-en.png` | history-nomatch | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 79 | `B-history-nomatch-860x560-de.png` | history-nomatch | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 80 | `B-history-nomatch-860x560-en.png` | history-nomatch | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 81 | `B-history-secret-760x480-de.png` | history-secret | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 82 | `B-history-secret-760x480-en.png` | history-secret | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 83 | `B-history-secret-860x560-de.png` | history-secret | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 84 | `B-history-secret-860x560-en.png` | history-secret | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 85 | `B-secrets-760x480-de.png` | secrets | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 86 | `B-secrets-760x480-en.png` | secrets | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 87 | `B-secrets-860x560-de.png` | secrets | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 88 | `B-secrets-860x560-en.png` | secrets | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 89 | `B-set-about-760x480-de.png` | set-about | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 90 | `B-set-about-760x480-en.png` | set-about | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 91 | `B-set-about-860x560-de.png` | set-about | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 92 | `B-set-about-860x560-en.png` | set-about | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 93 | `B-set-aitools-760x480-de.png` | set-aitools | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 94 | `B-set-aitools-760x480-en.png` | set-aitools | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 95 | `B-set-aitools-860x560-de.png` | set-aitools | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 96 | `B-set-aitools-860x560-en.png` | set-aitools | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 97 | `B-set-appearance-760x480-de.png` | set-appearance | default | comfortable | 1.0 | 760x480 | de | Dark | F4, F6 |
| 98 | `B-set-appearance-760x480-en.png` | set-appearance | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 99 | `B-set-appearance-860x560-de.png` | set-appearance | default | comfortable | 1.0 | 860x560 | de | Dark | F4 |
| 100 | `B-set-appearance-860x560-en.png` | set-appearance | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 101 | `B-set-data-760x480-de.png` | set-data | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 102 | `B-set-data-760x480-en.png` | set-data | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 103 | `B-set-data-860x560-de.png` | set-data | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 104 | `B-set-data-860x560-en.png` | set-data | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 105 | `B-set-exclude-760x480-de.png` | set-exclude | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 106 | `B-set-exclude-760x480-en.png` | set-exclude | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 107 | `B-set-exclude-860x560-de.png` | set-exclude | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 108 | `B-set-exclude-860x560-en.png` | set-exclude | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 109 | `B-set-general-760x480-de.png` | set-general | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 110 | `B-set-general-760x480-en.png` | set-general | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 111 | `B-set-general-860x560-de.png` | set-general | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 112 | `B-set-general-860x560-en.png` | set-general | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 113 | `B-set-help-760x480-de.png` | set-help | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 114 | `B-set-help-760x480-en.png` | set-help | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 115 | `B-set-help-860x560-de.png` | set-help | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 116 | `B-set-help-860x560-en.png` | set-help | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 117 | `B-set-history-760x480-de.png` | set-history | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 118 | `B-set-history-760x480-en.png` | set-history | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 119 | `B-set-history-860x560-de.png` | set-history | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 120 | `B-set-history-860x560-en.png` | set-history | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 121 | `B-set-menu-760x480-de.png` | set-menu | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 122 | `B-set-menu-760x480-en.png` | set-menu | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 123 | `B-set-menu-860x560-de.png` | set-menu | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 124 | `B-set-menu-860x560-en.png` | set-menu | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 125 | `B-set-pasting-760x480-de.png` | set-pasting | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 126 | `B-set-pasting-760x480-en.png` | set-pasting | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 127 | `B-set-pasting-860x560-de.png` | set-pasting | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 128 | `B-set-pasting-860x560-en.png` | set-pasting | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 129 | `B-set-popup-760x480-de.png` | set-popup | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 130 | `B-set-popup-760x480-en.png` | set-popup | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 131 | `B-set-popup-860x560-de.png` | set-popup | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 132 | `B-set-popup-860x560-en.png` | set-popup | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 133 | `B-set-privacy-760x480-de.png` | set-privacy | default | comfortable | 1.0 | 760x480 | de | Dark | F4, F6 |
| 134 | `B-set-privacy-760x480-en.png` | set-privacy | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 135 | `B-set-privacy-860x560-de.png` | set-privacy | default | comfortable | 1.0 | 860x560 | de | Dark | F4 |
| 136 | `B-set-privacy-860x560-en.png` | set-privacy | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 137 | `B-set-shortcuts-760x480-de.png` | set-shortcuts | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 138 | `B-set-shortcuts-760x480-en.png` | set-shortcuts | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 139 | `B-set-shortcuts-860x560-de.png` | set-shortcuts | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 140 | `B-set-shortcuts-860x560-en.png` | set-shortcuts | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 141 | `B-set-types-760x480-de.png` | set-types | default | comfortable | 1.0 | 760x480 | de | Dark | F6 |
| 142 | `B-set-types-760x480-en.png` | set-types | default | comfortable | 1.0 | 760x480 | en | Dark | F6 |
| 143 | `B-set-types-860x560-de.png` | set-types | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 144 | `B-set-types-860x560-en.png` | set-types | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 145 | `B-snippets-760x480-de.png` | snippets | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 146 | `B-snippets-760x480-en.png` | snippets | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 147 | `B-snippets-860x560-de.png` | snippets | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 148 | `B-snippets-860x560-en.png` | snippets | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 149 | `B-snippets-brace-760x480-de.png` | snippets-brace | default | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 150 | `B-snippets-brace-760x480-en.png` | snippets-brace | default | comfortable | 1.0 | 760x480 | en | Dark | OK |
| 151 | `B-snippets-brace-860x560-de.png` | snippets-brace | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 152 | `B-snippets-brace-860x560-en.png` | snippets-brace | default | comfortable | 1.0 | 860x560 | en | Dark | F2 |
| 153 | `B-snippets-insert-760x480-de.png` | snippets-insert | default | comfortable | 1.0 | 760x480 | de | Dark | F2 |
| 154 | `B-snippets-insert-760x480-en.png` | snippets-insert | default | comfortable | 1.0 | 760x480 | en | Dark | F2 |
| 155 | `B-snippets-insert-860x560-de.png` | snippets-insert | default | comfortable | 1.0 | 860x560 | de | Dark | F2 |
| 156 | `B-snippets-insert-860x560-en.png` | snippets-insert | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 157 | `B-welcome1-760x480-de.png` | welcome1 | default | comfortable | 1.0 | 760x480 | de | Dark | F7 |
| 158 | `B-welcome1-760x480-en.png` | welcome1 | default | comfortable | 1.0 | 760x480 | en | Dark | F7 |
| 159 | `B-welcome1-860x560-de.png` | welcome1 | default | comfortable | 1.0 | 860x560 | de | Dark | OK |
| 160 | `B-welcome1-860x560-en.png` | welcome1 | default | comfortable | 1.0 | 860x560 | en | Dark | OK |
| 161 | `B-welcome3-760x480-de.png` | welcome3 | default | comfortable | 1.0 | 760x480 | de | Dark | F7 |
| 162 | `B-welcome3-760x480-en.png` | welcome3 | default | comfortable | 1.0 | 760x480 | en | Dark | F7 |
| 163 | `B-welcome3-860x560-de.png` | welcome3 | default | comfortable | 1.0 | 860x560 | de | Dark | F7 |
| 164 | `B-welcome3-860x560-en.png` | welcome3 | default | comfortable | 1.0 | 860x560 | en | Dark | F7 |
| 165 | `C-ai-confirm.png` | ai-confirm | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 166 | `C-ai-confirm-batch.png` | ai-confirm-batch | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 167 | `C-ai-confirm-delete.png` | ai-confirm-delete | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 168 | `C-ai-gallery.png` | ai-gallery | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 169 | `C-ai-gallery-confirm.png` | ai-gallery-confirm | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 170 | `C-ai-gallery-steps.png` | ai-gallery-steps | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 171 | `C-ai-tools-empty.png` | ai-tools-empty | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 172 | `C-ai-tools-on.png` | ai-tools-on | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 173 | `C-dlg-change-value.png` | dlg-change-value | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 174 | `C-dlg-clear.png` | dlg-clear | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 175 | `C-dlg-clipy.png` | dlg-clipy | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 176 | `C-dlg-edit-text.png` | dlg-edit-text | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 177 | `C-dlg-import.png` | dlg-import | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 178 | `C-dlg-lower.png` | dlg-lower | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 179 | `C-dlg-old-items.png` | dlg-old-items | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 180 | `C-dlg-picker.png` | dlg-picker | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 181 | `C-dlg-replace-value.png` | dlg-replace-value | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 182 | `C-dlg-reset.png` | dlg-reset | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 183 | `C-dlg-reset-everything.png` | dlg-reset-everything | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 184 | `C-dlg-restore.png` | dlg-restore | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 185 | `C-dlg-rules-catalogue.png` | dlg-rules-catalogue | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 186 | `C-dlg-rules-form.png` | dlg-rules-form | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 187 | `C-dlg-rules-search.png` | dlg-rules-search | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 188 | `C-dlg-rules-tags.png` | dlg-rules-tags | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 189 | `C-dlg-rules-test.png` | dlg-rules-test | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 190 | `C-dlg-rules-try.png` | dlg-rules-try | default | comfortable | 1.0 | 1100x680 | en | Dark | F3 |
| 191 | `C-dlg-secret.png` | dlg-secret | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 192 | `C-dlg-set-aside.png` | dlg-set-aside | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 193 | `C-dlg-still-running.png` | dlg-still-running | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 194 | `C-dlg-unrecognized.png` | dlg-unrecognized | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 195 | `C-gallery.png` | gallery | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 196 | `C-gallery-tall.png` | gallery-tall | default | comfortable | 1.0 | 1100x1400 | en | Dark | OK |
| 197 | `C-history-banner-keys.png` | history-banner-keys | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 198 | `C-history-banner-unreadable.png` | history-banner-unreadable | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 199 | `C-history-code.png` | history-code | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 200 | `C-history-color.png` | history-color | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 201 | `C-history-empty.png` | history-empty | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 202 | `C-history-files.png` | history-files | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 203 | `C-history-filter-images.png` | history-filter-images | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 204 | `C-history-filter-secrets.png` | history-filter-secrets | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 205 | `C-history-filter-temp.png` | history-filter-temp | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 206 | `C-history-hints.png` | history-hints | default | comfortable | 1.0 | 1100x680 | en | Dark | F1 |
| 207 | `C-history-image.png` | history-image | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 208 | `C-history-link.png` | history-link | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 209 | `C-history-marks.png` | history-marks | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 210 | `C-history-nomatch.png` | history-nomatch | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 211 | `C-history-paste-blocked.png` | history-paste-blocked | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 212 | `C-history-paused.png` | history-paused | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 213 | `C-history-pick.png` | history-pick | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 214 | `C-history-pins.png` | history-pins | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 215 | `C-history-queue.png` | history-queue | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 216 | `C-history-rich.png` | history-rich | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 217 | `C-history-search.png` | history-search | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 218 | `C-history-secret.png` | history-secret | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 219 | `C-history-smart.png` | history-smart | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 220 | `C-history-snippet-items.png` | history-snippet-items | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 221 | `C-history-tab14.png` | history-tab14 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 222 | `C-history-tab2.png` | history-tab2 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 223 | `C-history-tab5.png` | history-tab5 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 224 | `C-history-tab9.png` | history-tab9 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 225 | `C-history-temp.png` | history-temp | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 226 | `C-history-text.png` | history-text | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 227 | `C-history-xml.png` | history-xml | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 228 | `C-pop-language.png` | pop-language | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 229 | `C-pop-language-ger.png` | pop-language-ger | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 230 | `C-pop-tray-style.png` | pop-tray-style | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 231 | `C-pop-type-shortcut.png` | pop-type-shortcut | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 232 | `C-popup.png` | popup | default | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 233 | `C-popup-desc.png` | popup-desc | default | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 234 | `C-popup-empty.png` | popup-empty | default | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 235 | `C-popup-nopreview.png` | popup-nopreview | default | comfortable | 1.0 | 380x480 | en | Dark | OK |
| 236 | `C-popup-pictures-large.png` | popup-pictures-large | default | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 237 | `C-popup-snippets.png` | popup-snippets | default | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 238 | `C-secrets.png` | secrets | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 239 | `C-secrets-change.png` | secrets-change | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 240 | `C-secrets-change-confirm.png` | secrets-change-confirm | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 241 | `C-secrets-confirm-delete.png` | secrets-confirm-delete | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 242 | `C-secrets-empty.png` | secrets-empty | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 243 | `C-secrets-show.png` | secrets-show | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 244 | `C-secrets-tab3.png` | secrets-tab3 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 245 | `C-set-about.png` | set-about | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 246 | `C-set-about-downloading.png` | set-about-downloading | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 247 | `C-set-about-failed.png` | set-about-failed | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 248 | `C-set-about-install-failed.png` | set-about-install-failed | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 249 | `C-set-about-update.png` | set-about-update | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 250 | `C-set-aitools.png` | set-aitools | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 251 | `C-set-appearance.png` | set-appearance | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 252 | `C-set-data.png` | set-data | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 253 | `C-set-data-autobackup.png` | set-data-autobackup | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 254 | `C-set-data-autobackup-failed.png` | set-data-autobackup-failed | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 255 | `C-set-data-newer.png` | set-data-newer | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 256 | `C-set-exclude.png` | set-exclude | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 257 | `C-set-general.png` | set-general | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 258 | `C-set-help.png` | set-help | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 259 | `C-set-help-hub.png` | set-help-hub | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 260 | `C-set-history.png` | set-history | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 261 | `C-set-menu.png` | set-menu | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 262 | `C-set-pasting.png` | set-pasting | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 263 | `C-set-popup.png` | set-popup | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 264 | `C-set-privacy.png` | set-privacy | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 265 | `C-set-privacy-rules.png` | set-privacy-rules | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 266 | `C-set-shortcuts.png` | set-shortcuts | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 267 | `C-set-shortcuts-changed.png` | set-shortcuts-changed | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 268 | `C-set-shortcuts-clash.png` | set-shortcuts-clash | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 269 | `C-set-shortcuts-listening.png` | set-shortcuts-listening | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 270 | `C-set-types.png` | set-types | default | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 271 | `C-snippets.png` | snippets | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 272 | `C-snippets-ai.png` | snippets-ai | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 273 | `C-snippets-brace.png` | snippets-brace | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 274 | `C-snippets-brace-da.png` | snippets-brace-da | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 275 | `C-snippets-code.png` | snippets-code | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 276 | `C-snippets-confirm-folder.png` | snippets-confirm-folder | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 277 | `C-snippets-confirm-snippet.png` | snippets-confirm-snippet | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 278 | `C-snippets-drag.png` | snippets-drag | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 279 | `C-snippets-empty.png` | snippets-empty | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 280 | `C-snippets-folder-popover.png` | snippets-folder-popover | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 281 | `C-snippets-folder-record.png` | snippets-folder-record | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 282 | `C-snippets-insert.png` | snippets-insert | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 283 | `C-snippets-insert-code.png` | snippets-insert-code | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 284 | `C-snippets-insert-focus.png` | snippets-insert-focus | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 285 | `C-snippets-insert-help.png` | snippets-insert-help | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 286 | `C-snippets-keptfromai.png` | snippets-keptfromai | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 287 | `C-snippets-nested.png` | snippets-nested | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 288 | `C-snippets-pick.png` | snippets-pick | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 289 | `C-snippets-tab5.png` | snippets-tab5 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 290 | `C-snippets-tab9.png` | snippets-tab9 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 291 | `C-splash.png` | splash | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 292 | `C-toast-error.png` | toast-error | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 293 | `C-toast-success.png` | toast-success | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 294 | `C-toast-undo.png` | toast-undo | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 295 | `C-tour-appearance4.png` | tour-appearance4 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 296 | `C-tour-delete3-shown.png` | tour-delete3-shown | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 297 | `C-tour-detail2-shown.png` | tour-detail2-shown | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 298 | `C-tour-offer.png` | tour-offer | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 299 | `C-tour-popup2.png` | tour-popup2 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 300 | `C-tour-snippets3.png` | tour-snippets3 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 301 | `C-tour-welcome1.png` | tour-welcome1 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 302 | `C-tour-welcome4.png` | tour-welcome4 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 303 | `C-welcome-lang.png` | welcome-lang | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 304 | `C-welcome1.png` | welcome1 | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 305 | `C-welcome2.png` | welcome2 | default | comfortable | 1.0 | 1100x680 | en | Dark | F7 |
| 306 | `C-welcome3.png` | welcome3 | default | comfortable | 1.0 | 1100x680 | en | Dark | F7 |
| 307 | `D-appearance-high-contrast.png` | appearance | default | comfortable | 1.0 | 1100x680 | en | high-contrast | F5 |
| 308 | `D-appearance-light.png` | appearance | default | comfortable | 1.0 | 1100x680 | en | light | F5 |
| 309 | `D-appearance-sepia.png` | appearance | default | comfortable | 1.0 | 1100x680 | en | sepia | F5 |
| 310 | `D-focus-high-contrast.png` | focus | default | comfortable | 1.0 | 1100x680 | en | high-contrast | OK |
| 311 | `D-focus-light.png` | focus | default | comfortable | 1.0 | 1100x680 | en | light | OK |
| 312 | `D-focus-sepia.png` | focus | default | comfortable | 1.0 | 1100x680 | en | sepia | OK |
| 313 | `D-history-high-contrast.png` | history | default | comfortable | 1.0 | 1100x680 | en | high-contrast | OK |
| 314 | `D-history-light.png` | history | default | comfortable | 1.0 | 1100x680 | en | light | OK |
| 315 | `D-history-sepia.png` | history | default | comfortable | 1.0 | 1100x680 | en | sepia | OK |
| 316 | `D-popup-high-contrast.png` | popup | default | comfortable | 1.0 | 720x480 | en | high-contrast | OK |
| 317 | `D-popup-light.png` | popup | default | comfortable | 1.0 | 720x480 | en | light | OK |
| 318 | `D-popup-sepia.png` | popup | default | comfortable | 1.0 | 720x480 | en | sepia | OK |
| 319 | `D-secrets-high-contrast.png` | secrets | default | comfortable | 1.0 | 1100x680 | en | high-contrast | OK |
| 320 | `D-secrets-light.png` | secrets | default | comfortable | 1.0 | 1100x680 | en | light | OK |
| 321 | `D-secrets-sepia.png` | secrets | default | comfortable | 1.0 | 1100x680 | en | sepia | OK |
| 322 | `D-snippets-high-contrast.png` | snippets | default | comfortable | 1.0 | 1100x680 | en | high-contrast | OK |
| 323 | `D-snippets-light.png` | snippets | default | comfortable | 1.0 | 1100x680 | en | light | OK |
| 324 | `D-snippets-sepia.png` | snippets | default | comfortable | 1.0 | 1100x680 | en | sepia | OK |
| 325 | `E-dlg-clear-0.9-684x432-de.png` | dlg-clear | default | comfortable | 0.9 | 684x432 | de | Dark | OK |
| 326 | `E-dlg-clear-0.9-684x432-en.png` | dlg-clear | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 327 | `E-dlg-clear-1.15-874x552-de.png` | dlg-clear | default | comfortable | 1.15 | 874x552 | de | Dark | OK |
| 328 | `E-dlg-clear-1.15-874x552-en.png` | dlg-clear | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 329 | `E-dlg-clear-1.3-988x624-de.png` | dlg-clear | default | comfortable | 1.3 | 988x624 | de | Dark | OK |
| 330 | `E-dlg-clear-1.3-988x624-en.png` | dlg-clear | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 331 | `E-history-0.9-684x432-de.png` | history | default | comfortable | 0.9 | 684x432 | de | Dark | OK |
| 332 | `E-history-0.9-684x432-en.png` | history | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 333 | `E-history-1.15-874x552-de.png` | history | default | comfortable | 1.15 | 874x552 | de | Dark | OK |
| 334 | `E-history-1.15-874x552-en.png` | history | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 335 | `E-history-1.3-988x624-de.png` | history | default | comfortable | 1.3 | 988x624 | de | Dark | OK |
| 336 | `E-history-1.3-988x624-en.png` | history | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 337 | `E-popup-0.9-de.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 0.9 | 648x432 | de | Dark | OK |
| 338 | `E-popup-0.9-en.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 0.9 | 648x432 | en | Dark | OK |
| 339 | `E-popup-1.0-de.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.0 | 720x480 | de | Dark | OK |
| 340 | `E-popup-1.0-en.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.0 | 720x480 | en | Dark | OK |
| 341 | `E-popup-1.15-de.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.15 | 828x552 | de | Dark | F8 |
| 342 | `E-popup-1.15-en.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.15 | 828x552 | en | Dark | F8 |
| 343 | `E-popup-1.3-de.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.3 | 936x624 | de | Dark | F8 |
| 344 | `E-popup-1.3-en.png` | popup | requested size = 720x480 x scale; the run still renders 720x480 (see H1) | comfortable | 1.3 | 936x624 | en | Dark | F8 |
| 345 | `E-secrets-0.9-684x432-de.png` | secrets | default | comfortable | 0.9 | 684x432 | de | Dark | OK |
| 346 | `E-secrets-0.9-684x432-en.png` | secrets | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 347 | `E-secrets-1.15-874x552-de.png` | secrets | default | comfortable | 1.15 | 874x552 | de | Dark | OK |
| 348 | `E-secrets-1.15-874x552-en.png` | secrets | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 349 | `E-secrets-1.3-988x624-de.png` | secrets | default | comfortable | 1.3 | 988x624 | de | Dark | OK |
| 350 | `E-secrets-1.3-988x624-en.png` | secrets | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 351 | `E-set-appearance-0.9-684x432-de.png` | set-appearance | default | comfortable | 0.9 | 684x432 | de | Dark | F4 |
| 352 | `E-set-appearance-0.9-684x432-en.png` | set-appearance | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 353 | `E-set-appearance-1.15-874x552-de.png` | set-appearance | default | comfortable | 1.15 | 874x552 | de | Dark | F4 |
| 354 | `E-set-appearance-1.15-874x552-en.png` | set-appearance | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 355 | `E-set-appearance-1.3-988x624-de.png` | set-appearance | default | comfortable | 1.3 | 988x624 | de | Dark | F4 |
| 356 | `E-set-appearance-1.3-988x624-en.png` | set-appearance | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 357 | `E-set-general-0.9-684x432-de.png` | set-general | default | comfortable | 0.9 | 684x432 | de | Dark | OK |
| 358 | `E-set-general-0.9-684x432-en.png` | set-general | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 359 | `E-set-general-1.15-874x552-de.png` | set-general | default | comfortable | 1.15 | 874x552 | de | Dark | OK |
| 360 | `E-set-general-1.15-874x552-en.png` | set-general | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 361 | `E-set-general-1.3-988x624-de.png` | set-general | default | comfortable | 1.3 | 988x624 | de | Dark | OK |
| 362 | `E-set-general-1.3-988x624-en.png` | set-general | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 363 | `E-snippets-0.9-684x432-de.png` | snippets | default | comfortable | 0.9 | 684x432 | de | Dark | OK |
| 364 | `E-snippets-0.9-684x432-en.png` | snippets | default | comfortable | 0.9 | 684x432 | en | Dark | OK |
| 365 | `E-snippets-1.15-874x552-de.png` | snippets | default | comfortable | 1.15 | 874x552 | de | Dark | OK |
| 366 | `E-snippets-1.15-874x552-en.png` | snippets | default | comfortable | 1.15 | 874x552 | en | Dark | OK |
| 367 | `E-snippets-1.3-988x624-de.png` | snippets | default | comfortable | 1.3 | 988x624 | de | Dark | OK |
| 368 | `E-snippets-1.3-988x624-en.png` | snippets | default | comfortable | 1.3 | 988x624 | en | Dark | OK |
| 369 | `F-rules-test.png` | settings:privacy | Test a text, scrolled 1100 pt (end of page) | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 370 | `F-rules-test-de-min.png` | settings:privacy | Test a text, scrolled 1100 pt (end of page) | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 371 | `F-set-about-s1300-en.png` | settings:about | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 372 | `F-set-about-s600-de-min.png` | settings:about | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 373 | `F-set-about-s600-en.png` | settings:about | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 374 | `F-set-aitools-s1300-en.png` | settings:aitools | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 375 | `F-set-aitools-s600-de-min.png` | settings:aitools | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 376 | `F-set-aitools-s600-en.png` | settings:aitools | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 377 | `F-set-appearance-s1300-en.png` | settings:appearance | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 378 | `F-set-appearance-s600-de-min.png` | settings:appearance | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 379 | `F-set-appearance-s600-en.png` | settings:appearance | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 380 | `F-set-data-s1300-en.png` | settings:data | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 381 | `F-set-data-s600-de-min.png` | settings:data | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 382 | `F-set-data-s600-en.png` | settings:data | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 383 | `F-set-exclude-s1300-en.png` | settings:exclude | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 384 | `F-set-exclude-s600-de-min.png` | settings:exclude | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 385 | `F-set-exclude-s600-en.png` | settings:exclude | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 386 | `F-set-general-s1300-en.png` | settings:general | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 387 | `F-set-general-s600-de-min.png` | settings:general | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 388 | `F-set-general-s600-en.png` | settings:general | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 389 | `F-set-help-s1300-en.png` | settings:help | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 390 | `F-set-help-s600-de-min.png` | settings:help | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 391 | `F-set-help-s600-en.png` | settings:help | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 392 | `F-set-history-s1300-en.png` | settings:history | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 393 | `F-set-history-s600-de-min.png` | settings:history | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 394 | `F-set-history-s600-en.png` | settings:history | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 395 | `F-set-menu-s1300-en.png` | settings:menu | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 396 | `F-set-menu-s600-de-min.png` | settings:menu | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 397 | `F-set-menu-s600-en.png` | settings:menu | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 398 | `F-set-pasting-s1300-en.png` | settings:pasting | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 399 | `F-set-pasting-s600-de-min.png` | settings:pasting | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 400 | `F-set-pasting-s600-en.png` | settings:pasting | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 401 | `F-set-popup-s1300-en.png` | settings:popup | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 402 | `F-set-popup-s600-de-min.png` | settings:popup | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 403 | `F-set-popup-s600-en.png` | settings:popup | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 404 | `F-set-privacy-s1300-en.png` | settings:privacy | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 405 | `F-set-privacy-s600-de-min.png` | settings:privacy | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 406 | `F-set-privacy-s600-en.png` | settings:privacy | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 407 | `F-set-shortcuts-s1300-en.png` | settings:shortcuts | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 408 | `F-set-shortcuts-s600-de-min.png` | settings:shortcuts | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 409 | `F-set-shortcuts-s600-en.png` | settings:shortcuts | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 410 | `F-set-types-s1300-en.png` | settings:types | scrolled 1300 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 411 | `F-set-types-s600-de-min.png` | settings:types | scrolled 600 pt | comfortable | 1.0 | 760x480 | de | Dark | OK |
| 412 | `F-set-types-s600-en.png` | settings:types | scrolled 600 pt | comfortable | 1.0 | 1100x680 | en | Dark | F5 |
| 413 | `G-rules-test-s500-de.png` | settings:privacy | Test a text, scrolled 500 pt | comfortable | 1.0 | 1100x680 | de | Dark | F4 |
| 414 | `G-rules-test-s500-en.png` | settings:privacy | Test a text, scrolled 500 pt | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 415 | `G-rules-test-s700-de.png` | settings:privacy | Test a text, scrolled 700 pt | comfortable | 1.0 | 1100x680 | de | Dark | F4 |
| 416 | `G-rules-test-s700-en.png` | settings:privacy | Test a text, scrolled 700 pt | comfortable | 1.0 | 1100x680 | en | Dark | OK |
| 417 | `t.png` | t | default | comfortable | 1.0 | 1100x680 | en | Dark | OK |
