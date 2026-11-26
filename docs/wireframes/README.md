# ClipCraft "Slate": a proposed new interface

A design proposal for ClipCraft 0.4.3, made in FigCraft. It covers every screen, dialog, menu
and state of today's app. Nothing is removed: [FEATURES.md](FEATURES.md) maps each feature to
the frame where it lives.

This folder is a proposal only. No app code changes with it.

| File | What it is |
|---|---|
| [`clipcraft-slate.figcraft`](clipcraft-slate.figcraft) | The FigCraft document: 14 pages, 95 frames, 61 variables (39 colours in 6 theme modes, 5 accent colours in 12 accent modes, 17 sizes), 17 styles, 11 components, about 2 250 accessible-name annotations |
| `png/` | One PNG per frame at 1.5×, exported by FigCraft, in a folder per page |
| [`FEATURES.md`](FEATURES.md) | The feature inventory, each feature mapped to its frame |
| [`CONTRAST.md`](CONTRAST.md) | Contrast ratio of all 88 checked colour pairs in the six themes, and of the 26 accent pairs for the six accents in Light and Dark |
| `tools/` | The scripts that build the document with FigCraft commands, and the contrast check |

## Why change

Today's look ("Cryo Console") is a dark, glowing instrument panel with a top tab bar. It works,
but three things hold it back:

1. **Room.** History filters, snippet folders and settings sections each take their own column
   or row inside the screen. In Portuguese the filter chips do not fit and must scroll.
2. **It looks like its own world.** The glow, glass and moving grid sit far from what macOS,
   Windows and GNOME / KDE apps look like.
3. **Colour carries a lot.** Selection, focus and kinds lean on tint and glow.

"Slate" is calm and plain: flat surfaces, hairlines, one accent colour, and a sidebar that
every desktop system knows. State is always shown by shape or text as well as colour.

## Main changes compared with today

| Today | Slate | Why |
|---|---|---|
| Top bar with four tabs | Left sidebar (208 pt), an icon rail (52 pt) in a narrow window | A sidebar is native on all three systems and leaves the full height to lists |
| History filter chips above the list | Filters are sub-items of History in the sidebar, with counts | They fit in Portuguese; the list gains a row. In the narrow window they are one "All ▾" button |
| Snippets: folders column + list + editor (three columns) | Folders are sub-items of Snippets in the sidebar, each with its snippet count and, on a second line, its shortcut; list + editor | Two columns instead of three. Today a folder shows its shortcut or its count; now it shows both |
| Settings: its own section list beside the content | The ten sections are sub-items of Settings in the sidebar | One navigation pattern for the whole app |
| "Saving copies" pill in the top bar | A labelled switch at the foot of the sidebar | A switch says on / off without colour |
| "NEW" badge in the settings list | A dot in the sidebar and the "NEW" badge beside the section title | The badge did not fit beside "Privacidade e secrets" |
| Preview actions: Paste, Copy only, Pin, More ▾, Delete | Same order; More is an icon button "More actions" | Fits in 340 pt in both languages |
| Shortcut badges inline | Badges sit on the corner of each control | Buttons keep their width while ⌘ / Ctrl is held |
| Glow, glass, moving grid | Kept, and working in Light, Dark, Midnight, Sepia and Forest. The frames are drawn with them off, except `04-02-appearance`, `11-03-history-midnight`, `11-09-history-light-effects` and `11-10-history-dark-effects` | See "Effects" below |
| Light and dark themes with six accents | Light and dark, six accents, plus four optional colour themes | The owner asked for optional colour themes |
| Chips 26 pt, some controls under 32 pt | Every control is at least 32 pt, rows 40 pt, text never under 11 pt | Kept and tightened from 0.4.0 |

What did not change: the three-part History screen (list, detail), every action and shortcut,
the status bar, the pop-up's structure, every dialog's wording, the tray menu's order.

### Effects: glow, glass panels, background grid

The three settings of today's look are kept and keep working in both base themes, as in
`src/theme.rs` today, and in Midnight, Sepia and Forest. Only the new High contrast theme draws
none of them (its effect tokens are fully transparent or opaque).

| Setting | What it draws in Slate | Token |
|---|---|---|
| Glow (Off / Soft / Normal / Strong) | A soft light in the accent colour around the selected row's bar, the primary button and the keyboard focus ring. The setting scales its alpha | `fx/glow` |
| Glass panels (slider) | The sidebar and the detail panel become slightly see-through, so the grid shows through them | `fx/glass-sidebar`, `fx/glass-surface` |
| Background (Moving grid / Still grid / Plain) | 1 pt lines every 32 pt behind the content, every fourth one stronger | `fx/grid`, `fx/grid-major` |

Text on a glass panel sits on a colour between the panel's own colour and the window colour.
Both ends are checked pairs, so the contrast stays between the two checked values. The grid
lines are at 4 % and 9 % alpha; they are not counted in the contrast numbers.

Most frames are drawn with the effects off, so the structure is easy to read. Which defaults
to ship (today: glow Normal, glass half, moving grid) is the owner's call; the design works
with either.

## Design tokens

All colours are FigCraft variables in the collection **Theme**, with one mode per theme.
A frame switches theme by switching its mode, so every screen can be rendered in every theme.
Sizes are in the collection **Metrics**.

### Palettes

Light and Dark are the base themes (Theme: Match system / Light / Dark). Midnight, Sepia,
Forest and High contrast are optional (Settings → Appearance → Colour theme).

| Token | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| `bg/window` | `#F6F7F9` | `#16181D` | `#0B1020` | `#F4ECDD` | `#101A16` | `#000000` |
| `bg/sidebar` | `#ECEEF2` | `#111317` | `#070A12` | `#EADFCB` | `#0B1310` | `#000000` |
| `bg/surface` | `#FFFFFF` | `#1E2128` | `#121A30` | `#FBF6EA` | `#17241E` | `#0A0A0A` |
| `bg/raised` | `#FFFFFF` | `#262A33` | `#1A2440` | `#FFFBF2` | `#1E2F27` | `#141414` |
| `bg/hover` | `#E4E7EC` | `#2A2E38` | `#1C2747` | `#E3D6BD` | `#223529` | `#262626` |
| `bg/selected` | `#DCE8FB` | `#1F3558` | `#123A55` | `#EBD9B0` | `#173A2C` | `#00306B` |
| `border/subtle` | `#DADEE5` | `#2D323C` | `#223052` | `#D9CBB0` | `#263A30` | `#5C5C5C` |
| `border/control` | `#737C8B` | `#7C8698` | `#6C82B5` | `#857558` | `#7A9C8B` | `#FFFFFF` |
| `text/primary` | `#14181F` | `#F1F3F7` | `#EAF2FF` | `#2B2317` | `#ECF5EF` | `#FFFFFF` |
| `text/secondary` | `#414956` | `#C2C8D2` | `#B4C0DC` | `#4D4232` | `#BFD0C6` | `#F0F0F0` |
| `text/tertiary` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5F5340` | `#9DB3A7` | `#D6D6D6` |
| `accent/fill` | `#1F5FD0` | `#7DB0FF` | `#22E4FF` | `#9A4B12` | `#5FD9A3` | `#FFD60A` |
| `accent/on-fill` | `#FFFFFF` | `#0B1626` | `#04121C` | `#FFFFFF` | `#06231A` | `#000000` |
| `accent/text` | `#1B55BD` | `#8CBBFF` | `#4DE9FF` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `focus/ring` | `#1F5FD0` | `#8CBBFF` | `#4DE9FF` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `kind/pinned` | `#7D5200` | `#F2BE5C` | `#FFC24A` | `#734D00` | `#F2C45C` | `#FFC83D` |
| `kind/pinned-bg` | `#FBF0D9` | `#3A2F14` | `#3A2D10` | `#F3E2B8` | `#3A3415` | `#3D2E00` |
| `kind/temporary` | `#9A430A` | `#FF9D5C` | `#FF9A57` | `#93400B` | `#FFA366` | `#FFA057` |
| `kind/temporary-bg` | `#FCE9DC` | `#40281A` | `#3F2414` | `#F6DCC6` | `#3D2A1B` | `#401E00` |
| `kind/secret` | `#5B3FD6` | `#B7A4FF` | `#B59CFF` | `#5A3FB8` | `#C0AEFF` | `#C9B8FF` |
| `kind/secret-bg` | `#ECE8FC` | `#2B2550` | `#261F52` | `#E6DDF2` | `#2A2C4A` | `#1F1250` |
| `state/danger` | `#B4233C` | `#FF8093` | `#FF7A90` | `#A8243A` | `#FF8A8A` | `#FF8A9A` |
| `state/danger-bg` | `#FBE6EA` | `#45202A` | `#451C28` | `#F5D9D6` | `#44221F` | `#4A0012` |
| `state/danger-fill` | `#B4233C` | `#FF8093` | `#FF7A90` | `#A8243A` | `#FF8A8A` | `#FF8A9A` |
| `state/on-danger` | `#FFFFFF` | `#2A0A10` | `#2A0A10` | `#FFFFFF` | `#2A0A0A` | `#000000` |
| `state/success` | `#0B6E45` | `#5FD9A3` | `#3DF5A0` | `#2F6B2F` | `#7BE0A0` | `#5CF0A8` |
| `state/success-bg` | `#DFF3EA` | `#17382B` | `#0E3A2A` | `#DCE8CC` | `#1A3C2A` | `#003D22` |
| `code/keyword` | `#8A2DA8` | `#D69CFF` | `#C9A2FF` | `#8A2D8A` | `#D6A8FF` | `#E0B0FF` |
| `code/string` | `#0B6E45` | `#7BD8A8` | `#5BEFB0` | `#2F6B2F` | `#9BE0A0` | `#7DF0B0` |
| `code/number` | `#9A430A` | `#FFAE78` | `#FFB070` | `#93400B` | `#FFB680` | `#FFB070` |
| `code/comment` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5F5340` | `#9DB3A7` | `#D6D6D6` |
| `overlay/scrim` | `#14181F66` | `#00000099` | `#00000099` | `#2B231766` | `#00000099` | `#000000B3` |
| `shadow/color` | `#14181F2E` | `#00000073` | `#00000080` | `#2B23172E` | `#00000073` | `#00000000` |
| `fx/glow` | `#1F5FD047` | `#7DB0FF73` | `#22E4FF73` | `#9A4B1247` | `#5FD9A373` | `#00000000` |
| `fx/grid` | `#14181F0A` | `#FFFFFF0A` | `#FFFFFF0A` | `#2B23170A` | `#FFFFFF0A` | `#00000000` |
| `fx/grid-major` | `#14181F17` | `#FFFFFF17` | `#FFFFFF17` | `#2B231717` | `#FFFFFF17` | `#00000000` |
| `fx/glass-sidebar` | `#ECEEF2EB` | `#111317E1` | `#070A12E1` | `#EADFCBEB` | `#0B1310E1` | `#000000FF` |
| `fx/glass-surface` | `#FFFFFFEB` | `#1E2128E1` | `#121A30E1` | `#FBF6EAEB` | `#17241EE1` | `#0A0A0AFF` |
| `desktop` | `#C9D2E0` | `#0A0B0E` | `#04060C` | `#D6C7A8` | `#070C0A` | `#1A1A1A` |

`desktop` is only the backdrop of the frames, not part of the app.

### Contrast (WCAG 2.x, AA)

`tools/tokens.py` computes the ratio of 88 foreground / background pairs in each
theme: every text colour on every surface it is drawn on (4.5:1), and every control border,
focus ring and filled control against the surfaces around it (3:1). The first palette had two
failures, both in Forest (`text/tertiary` on `bg/selected` at 4.35, `border/control` on
`bg/selected` at 2.83). Those two tokens and `bg/selected` were changed and all pairs pass.

| Lowest ratio | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 5.10 | 5.01 | 4.61 | 4.62 | 5.52 | 5.72 |
| control / non-text pairs (need 3.0) | 3.40 | 3.35 | 3.12 | 3.12 | 4.15 | 8.21 |


A selection of pairs (all of them are in [CONTRAST.md](CONTRAST.md)):

| Pair | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| `text/primary` on `bg/window` | 16.6 | 16.0 | 16.8 | 13.2 | 16.0 | 21.0 |
| `text/secondary` on `bg/window` | 8.5 | 10.6 | 10.4 | 8.4 | 11.0 | 18.4 |
| `text/tertiary` on `bg/sidebar` | 5.5 | 7.6 | 7.6 | 5.7 | 8.5 | 14.4 |
| `text/tertiary` on `bg/selected` | 5.1 | 5.0 | 4.6 | 5.4 | 5.6 | 8.8 |
| `accent/text` on `bg/selected` | 5.5 | 6.2 | 8.2 | 5.3 | 7.7 | 9.1 |
| `accent/on-fill` on `accent/fill` | 5.8 | 8.2 | 12.3 | 6.2 | 9.5 | 14.9 |
| `kind/pinned` on `bg/window` | 6.4 | 10.4 | 11.8 | 6.4 | 10.9 | 13.6 |
| `kind/temporary` on `bg/surface` | 6.6 | 7.8 | 8.2 | 6.5 | 8.2 | 9.8 |
| `kind/secret` on `bg/selected` | 5.4 | 5.7 | 5.2 | 5.3 | 6.4 | 7.2 |
| `state/danger` on `bg/surface` | 6.5 | 6.7 | 6.9 | 6.5 | 7.1 | 8.8 |
| `state/success` on `bg/window` | 5.9 | 10.1 | 13.3 | 5.5 | 11.0 | 14.5 |
| `border/control` on `bg/surface` | 4.2 | 4.4 | 4.5 | 4.2 | 5.3 | 19.8 |
| `border/control` on `bg/raised` | 4.2 | 3.9 | 4.0 | 4.3 | 4.7 | 18.4 |
| `focus/ring` on `bg/window` | 5.4 | 9.0 | 13.0 | 6.2 | 11.0 | 14.9 |
| `focus/ring` on `bg/selected` | 4.7 | 6.2 | 8.2 | 5.3 | 7.7 | 9.1 |
| `accent/fill` on `bg/sidebar` | 5.0 | 8.4 | 12.8 | 4.7 | 10.7 | 14.9 |

Not covered by the numbers: disabled buttons (45 % opacity, exempt), the grid lines, and the
system's own tray bars and title-bar buttons.

### Accents

The app's six accents (`Accent::ALL` in `src/theme.rs`: Cyan, Blue, Violet, Emerald, Amber,
Rose) apply to the Default colour theme, in Light and in Dark. Each has four values per mode:
the fill, the text on the fill, the accent text (also the focus ring in Dark; in Light the
ring is the fill), and the selected-row tint. The fills are the app's own values, unchanged,
except Blue, which uses Slate's base blue (`#1F5FD0` / `#7DB0FF`) instead of today's
`#2E59E5` / `#6E9BFF` (`Accent::colors()` in `src/theme.rs`).
The other three are derived from the fill. `tools/tokens.py` runs the 26 pairs that involve an
accent token or the selected tint for every accent in both modes: all 312 pass, so no fill had
to be changed. In Dark the selected tint is the window colour mixed with a little of the accent (Cyan 20 %,
Violet 24 %, Emerald 18 %, Amber 20 %, Rose 26 %): the strongest mix, in 2 % steps, at which
weak text on a selected row stays at 4.5:1. Frame:
`00-05-accents`. Full table in [CONTRAST.md](CONTRAST.md).

| Token | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `accent/fill` | `#006BA1` | `#22E4FF` | `#1F5FD0` | `#7DB0FF` | `#6247EB` | `#B59CFF` | `#0B7449` | `#3DF5A0` | `#8B5B00` | `#FFC24A` | `#BF285D` | `#FF7AA8` |
| `accent/on-fill` | `#FFFFFF` | `#041B1F` | `#FFFFFF` | `#0B1626` | `#FFFFFF` | `#16131F` | `#FFFFFF` | `#071D13` | `#FFFFFF` | `#1F1709` | `#FFFFFF` | `#1F0F14` |
| `accent/text` | `#006091` | `#3DE7FF` | `#1B55BD` | `#8CBBFF` | `#5840D4` | `#BEA8FF` | `#0A6842` | `#54F6AB` | `#7D5200` | `#FFC960` | `#AC2454` | `#FF8AB2` |
| `bg/selected` | `#DBEAF2` | `#18414A` | `#DCE8FB` | `#1F3558` | `#E9E5FC` | `#3C3853` | `#DDECE6` | `#1D4035` | `#EFE8DB` | `#453A26` | `#F6E1E8` | `#533141` |

| Lowest ratio | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 5.12 | 4.52 | 5.10 | 5.01 | 5.13 | 4.54 | 5.17 | 4.66 | 5.18 | 4.54 | 5.06 | 4.54 |
| control / non-text pairs (need 3.0) | 3.42 | 3.02 | 3.41 | 3.35 | 3.43 | 3.04 | 3.45 | 3.11 | 3.46 | 3.03 | 3.38 | 3.04 |


### Type, space, shape

| Token | Value |
|---|---|
| Interface font | Inter (bundle Regular, Medium, Semi Bold), then the system font |
| Monospace font | Menlo / Cascadia Mono / DejaVu Sans Mono |
| Text styles | Title 20 and 16 Semi Bold, Heading 14 Semi Bold, Body 13 (Regular, Medium, Semi Bold), Label 12, Caption 11, Overline 11 Semi Bold +0.6, Mono 12 and 11 |
| Smallest text | 11 pt |
| Spacing | 4, 8, 12, 16, 24 |
| Radii | badge 4, control 6, card 8, dialog 12, chip / toast = half the height |
| Heights | status bar 28, control 32, row 40 (compact 32, spacious 48), sidebar item 32 |
| Widths | sidebar 208, rail 52, detail panel 340 (300 narrow), pop-up list 380 + panel 300 |
| Strokes | hairline 1, focus ring 2 (outside the control) |
| Shadows | window (0, 18, blur 44), pop-over (0, 8, blur 24), card (0, 1, blur 3) |

### Components

Real FigCraft components (page "Components"): Button (Primary, Secondary, Danger, Danger
fill), Toggle (On, Off), Checkbox (On, Off), Radio (On, Off), Keycap. Every screen uses
instances of these. The parts that take an icon or change shape (icon buttons, fields,
selects, segmented control, chips, badges, list rows, sidebar items, menus, toasts, dialogs,
banners, the focus ring) are built by one function each in `tools/ui.py`, so they are the same
everywhere; `00-03-components` shows them all.

## Per system

Frames: `10-01` to `10-05`, `09-01` to `09-03`.

| | macOS | Windows | Linux |
|---|---|---|---|
| Window frame | The system's title bar with the traffic lights | The system's title bar, caption buttons on the right | GNOME header bar, KDE Breeze title bar |
| Shortcuts shown as | ⌘ ⇧ ⌥ ⌃ ⏎ ⌫ symbols | Ctrl, Shift, Alt, Enter, Backspace words | Same as Windows |
| Tray | Menu-bar extra, menu opens downwards | Notification area, menu opens upwards | AppIndicator / StatusNotifierItem |
| Settings section name | Menu bar | Tray menu | Tray menu |
| Secrets live in | Keychain | Credential Manager | Secret Service keyring |
| Font fallback | SF Pro, Menlo | Segoe UI Variable, Cascadia Mono | Cantarell / Noto Sans, DejaVu Sans Mono |
| Only here | Paste permission (banner, welcome step 2, About), Dock icon, confidential and other-device marks | — | Wayland note in Exclude apps |

The app draws nothing in the title bar, so each system keeps its own. Keycaps grow with the
word ("Ctrl", "Shift"), which is why shortcut columns are wider on Windows and Linux
(`10-04-window-kde`).

The frames use Inter everywhere, because Segoe UI and Cantarell are not installed on the Mac
that rendered them. With the fallback fonts the widths differ by a few percent; the layouts
have that slack (the tightest is the detail action row, about 280 of 308 pt in English).

The tray menus (`09-*`) are drawn by the system. The frames show the order and grouping, in
each system's menu style. They are not pixel copies of the system menus.

## Accessibility

- **Names.** Every control carries its screen-reader name, role and state as an annotation in
  the `.figcraft` file (category "Accessible name"). `12-01-screen-reader-names` shows twelve
  of them on the window. Hidden items read "Hidden item"; secrets read their name only.
- **Focus.** A 2 pt ring outside the control in `focus/ring`, at least 3:1 on every surface
  (lowest: 4.7 in Light on a selected row). Tab order is reading order
  (`12-02-focus-order-and-targets`).
- **Sizes.** Text is 11 pt or more. Controls are 32 pt or more. The switch (36×20) and the
  checkbox (18×18) sit in a 32 pt high click target.
- **Not colour alone.** Selection has a bar and a weight change; the saving state has a switch
  and a word; kinds have an icon; errors have an icon and text.
- **Portuguese.** The Portuguese frames use the app's own strings from `src/i18n_pt.rs`.
  Words new to this design ("Colour theme" and the theme names) have a Portuguese form in
  `tools/lib.py` that would need adding to the table. The About credits line now names the
  "Slate" design instead of "Cryo Console"; that string needs changing in the app too.

## Mapping to egui and `src/theme.rs`

| Design | egui / code |
|---|---|
| Colour tokens | Fields of `theme::Palette`. Today it is built from `dark: bool` and `Accent`; add `ColorTheme { Default, Midnight, Sepia, Forest, HighContrast }` to `ThemeLook` and build the palette from (theme choice, colour theme, accent). The token table above is the data. |
| `accent/fill`, `accent/text`, `accent/on-fill`, `bg/selected` | `Accent::colors()` already returns two colours per mode; add the text on the fill and the selected tint from the accent table (`ACCENTS` in `tools/tokens.py`) |
| `fx/glow`, `fx/grid`, `fx/glass-*` | `pal.glow`, `grid_alpha()`, `panel_fill_ctx()` in `theme.rs`, unchanged in principle; new alphas |
| Sidebar | `egui::SidePanel::left` at 208 pt, 52 pt when the window is under about 820 pt wide. Replaces the top `TopBottomPanel` tabs. Items are custom-painted rows like today's settings nav |
| Sub-items | History: the `Filter` enum (the `chip_shown` rule stays). Snippets: the folder list. Settings: `settings_ui::Section::ALL` |
| List rows | Already custom-painted (`allocate_exact_size` + painter); only colours and metrics change |
| Detail panel | `SidePanel::right`, 340 pt |
| Status bar | `TopBottomPanel::bottom`, 28 pt, as today |
| Buttons, fields | `theme::ghost_button`, `field_scope` and friends with new fills and strokes; no glow or sheen to draw |
| Switch, checkbox, radio, segmented control | Custom widgets (the switch exists). Segmented control = today's chip row with a shared track |
| Focus ring | Paint `rect.expand(2.0)` with a 2 pt stroke, `StrokeKind::Outside`, only when `response.has_focus()` and the focus came from the keyboard |
| Dialogs | `theme::dialog` (`egui::Modal`) unchanged; new frame colours |
| Toasts | `toast.rs` and the undo toast in `views.rs`; same timings |
| Shortcut badges | `theme::Hint` already paints them; move the paint position to the control's corner |
| Key labels | `theme::sc` already picks symbols or words |
| Interface size, density | Unchanged: scale factor and row height |

### What is hard

1. **Fonts.** egui cannot use variable fonts, so Inter means three static files (Regular,
   Medium, Semi Bold) added to the binary (size not measured here), and egui picks a weight by font family
   name, not by a weight number. If that is too much, keep today's font: the layouts do not
   depend on Inter.
2. **Two-level sidebar and the keyboard.** Tab order, arrow keys inside the sidebar, and the
   AccessKit roles (a tree, or tabs plus lists) need care. `⌥⌘1–4` and `⌥⌘↑ ↓` keep working.
3. **Settings in the sidebar at small heights.** Four tabs plus ten sections need about 480 pt. At
   480 pt high the rail is used and the section becomes a pop-up button (`04-13`). Between the
   two, the sidebar must scroll.
4. **Truncation.** Rows and sidebar items cut text with "…". egui's `Label::truncate` does it,
   but the custom-painted rows need `Galley` with a width limit, as today.
5. **Wrapping button rows** in the detail panel (`horizontal_wrapped`) when a label is long.
6. **High contrast.** Every control needs its border drawn (white, 1 pt), also the ones that
   are borderless in other themes. Shadows are off.
7. **Hairlines** must be snapped to physical pixels at 1.15× and 1.3×.
8. **Effects on flat surfaces.** Glow, glass and the grid stay, but the glow now sits on fewer
   things (selection bar, primary button, focus ring) and the grid must stay faint under
   opaque cards. The per-theme alphas in the `fx/*` tokens need tuning on a real screen.
9. **Native title bar colour.** egui does not paint it, so in Sepia or Forest the title bar
   keeps the system's light or dark colour. The frames show it tinted; expect the system colour.
10. **Theme preview cards** in Appearance each need a small palette of their own, not the
    active one.

## How the file was made

Every layer was created by a FigCraft command. `tools/main.py` writes a script of about
25 500 commands (`node.create`, `instance.create`, `variable.*`, `style.*`,
`annotation.add`), and `figcraft-cli run` executes it in a headless FigCraft session and
saves the `.figcraft` file. `figcraft-cli export` renders the PNGs. The result was opened and
checked through the FigCraft MCP tools (`open_file`, `inspect_document`, `screenshot`).

```sh
python3 tools/tokens.py            # contrast check, fails if any pair is below AA
tools/run.sh /tmp/slate            # builds /tmp/slate/out.figcraft (two passes)
tools/export.sh /tmp/slate/out.figcraft png
```

The Settings frames are taller than the window so that each shows its whole section. The first
pass lets FigCraft lay them out and measures them (`tools/heights.json`). In the app the
content scrolls.

## Limits of this proposal

- Not tested with people, and not built: sizes come from the layout engine of FigCraft, not
  from egui.
- The frames are static. Hover, press and motion are not drawn; the timings of
  `design/fable-design.md` can stay.
- Emoji icons (Settings → Icons → Emoji) are kept as a setting but not drawn.
- The four optional colour themes use their own accent; the six accents are defined for Light and Dark only.
- The code colours are a small sample (keyword, string, number, comment), not all 21 languages.
- Tray menus and title bars are approximations of each system.

## Screen index

### 00 Design system

| Frame | What it shows |
|---|---|
| [`00-01-colour-tokens`](png/00-design-system/00-01-colour-tokens.png) | All colour tokens in the six themes |
| [`00-02-type-space-radius`](png/00-design-system/00-02-type-space-radius.png) | Type scale, spacing, radii, heights, font fallbacks |
| [`00-03-components`](png/00-design-system/00-03-components.png) | Components in light and dark: buttons, fields, choices, chips, badges, keycaps, navigation, rows, menu, toasts, dialog, focus ring |
| [`00-04-icons`](png/00-design-system/00-04-icons.png) | The line-icon set |
| [`00-05-accents`](png/00-design-system/00-05-accents.png) | The six accents in Light and Dark, with their values and contrast |

### 01 History

| Frame | What it shows |
|---|---|
| [`01-01-history-text`](png/01-history/01-01-history-text.png) | History, a text item selected |
| [`01-02-history-code`](png/01-history/01-02-history-code.png) | A code item: language, Format, coloured code |
| [`01-03-history-image`](png/01-history/01-03-history-image.png) | A picture: preview, name, dimensions |
| [`01-04-history-colour`](png/01-history/01-04-history-colour.png) | A colour code with its swatch |
| [`01-05-history-temporary`](png/01-history/01-05-history-temporary.png) | A hidden, temporary item (card number) with its countdown |
| [`01-06-history-secret`](png/01-history/01-06-history-secret.png) | A secret: name only, Show, Open in Secrets |
| [`01-07-history-more-menu`](png/01-history/01-07-history-more-menu.png) | The More menu with its two submenus |
| [`01-08-history-no-match`](png/01-history/01-08-history-no-match.png) | Search with no match, and the other wordings |
| [`01-09-history-empty`](png/01-history/01-09-history-empty.png) | Nothing copied yet |
| [`01-10-history-paused`](png/01-history/01-10-history-paused.png) | Saving paused: switch off, banner with Resume, status line |
| [`01-11-history-paste-blocked`](png/01-history/01-11-history-paste-blocked.png) | Pasting blocked by macOS: banner with both buttons |
| [`01-12-history-shortcut-overlay`](png/01-history/01-12-history-shortcut-overlay.png) | Shortcut badges and the strip while ⌘ / Ctrl is held |
| [`01-13-history-keyboard-focus`](png/01-history/01-13-history-keyboard-focus.png) | Keyboard focus ring on a filter and on a row |
| [`01-14-history-narrow-760x480`](png/01-history/01-14-history-narrow-760x480.png) | Narrow window 760×480: icon rail, filter button |
| [`01-15-history-pt`](png/01-history/01-15-history-pt.png) | History in Portuguese |
| [`01-16-history-narrow-pt`](png/01-history/01-16-history-narrow-pt.png) | Narrow window in Portuguese |

### 02 Snippets

| Frame | What it shows |
|---|---|
| [`02-01-snippets-text`](png/02-snippets/02-01-snippets-text.png) | Snippets: folder, list, editor |
| [`02-02-snippets-code-description`](png/02-snippets/02-02-snippets-code-description.png) | A code snippet with a description |
| [`02-03-snippets-all-search`](png/02-snippets/02-03-snippets-all-search.png) | All snippets, searching every folder |
| [`02-04-snippets-empty`](png/02-snippets/02-04-snippets-empty.png) | No folders yet |
| [`02-05-snippets-folder-edit`](png/02-snippets/02-05-snippets-folder-edit.png) | Recording a folder shortcut (with the already-used error) and the in-place delete-snippet question |
| [`02-06-snippets-pt`](png/02-snippets/02-06-snippets-pt.png) | Snippets in Portuguese |
| [`02-07-snippets-delete-folder`](png/02-snippets/02-07-snippets-delete-folder.png) | Delete folder, asked in place (Cancel + Delete folder) |
| [`02-08-snippets-narrow-760x480`](png/02-snippets/02-08-snippets-narrow-760x480.png) | Snippets in the narrow window: folders as a pop-up button, its menu open with counts and shortcuts |
| [`02-09-snippets-narrow-pt`](png/02-snippets/02-09-snippets-narrow-pt.png) | Narrow Snippets in Portuguese |

### 03 Secrets

| Frame | What it shows |
|---|---|
| [`03-01-secrets`](png/03-secrets/03-01-secrets.png) | Secrets: list and one secret |
| [`03-02-secrets-shown`](png/03-secrets/03-02-secrets-shown.png) | Value shown, with the hide countdown |
| [`03-03-secrets-delete-confirm`](png/03-secrets/03-03-secrets-delete-confirm.png) | Delete for good, asked in place |
| [`03-04-secrets-empty`](png/03-secrets/03-04-secrets-empty.png) | No secrets yet |
| [`03-05-secrets-pt`](png/03-secrets/03-05-secrets-pt.png) | Secrets in Portuguese |

### 04 Settings

| Frame | What it shows |
|---|---|
| [`04-01-general`](png/04-settings/04-01-general.png) | Settings → General |
| [`04-02-appearance`](png/04-settings/04-02-appearance.png) | Settings → Appearance, with the new colour themes; drawn with glow, glass and grid on |
| [`04-03-popup`](png/04-settings/04-03-popup.png) | Settings → Pop-up |
| [`04-04-menu-bar`](png/04-settings/04-04-menu-bar.png) | Settings → Menu bar (Tray menu on Windows and Linux) |
| [`04-05-types`](png/04-settings/04-05-types.png) | Settings → Types |
| [`04-06-exclude-apps`](png/04-settings/04-06-exclude-apps.png) | Settings → Exclude apps |
| [`04-07-shortcuts`](png/04-settings/04-07-shortcuts.png) | Settings → Shortcuts, with the full keyboard list |
| [`04-08-privacy`](png/04-settings/04-08-privacy.png) | Settings → Privacy & secrets |
| [`04-09-advanced`](png/04-settings/04-09-advanced.png) | Settings → Advanced |
| [`04-10-about`](png/04-settings/04-10-about.png) | Settings → About, an update available |
| [`04-11-about-update-states`](png/04-settings/04-11-about-update-states.png) | About: every update state, and the paste-permission warning |
| [`04-12-general-pt`](png/04-settings/04-12-general-pt.png) | General in Portuguese |
| [`04-13-settings-narrow`](png/04-settings/04-13-settings-narrow.png) | Settings in the narrow window |

### 05 Quick pop-up

| Frame | What it shows |
|---|---|
| [`05-01-popup-preview`](png/05-pop-up/05-01-popup-preview.png) | Pop-up with the preview panel |
| [`05-02-popup-compact`](png/05-pop-up/05-02-popup-compact.png) | Pop-up without the preview panel |
| [`05-03-popup-snippets-description`](png/05-pop-up/05-03-popup-snippets-description.png) | Pop-up on Snippets with a description beside the list |
| [`05-04-popup-minimal`](png/05-pop-up/05-04-popup-minimal.png) | Pop-up with search field, app icons and footer switched off |
| [`05-05-popup-empty-nomatch`](png/05-pop-up/05-05-popup-empty-nomatch.png) | Pop-up: empty history, no match, no snippets |
| [`05-06-popup-shortcuts`](png/05-pop-up/05-06-popup-shortcuts.png) | Pop-up with shortcut badges and the keys strip |
| [`05-07-popup-pt`](png/05-pop-up/05-07-popup-pt.png) | Pop-up in Portuguese |

### 06 Welcome

| Frame | What it shows |
|---|---|
| [`06-01-welcome`](png/06-welcome/06-01-welcome.png) | Welcome, three steps |
| [`06-02-welcome-clipy`](png/06-welcome/06-02-welcome-clipy.png) | Welcome with the Clipy import open |
| [`06-03-welcome-pt`](png/06-welcome/06-03-welcome-pt.png) | Welcome in Portuguese |
| [`06-04-still-running`](png/06-welcome/06-04-still-running.png) | “ClipCraft is still running” hint |
| [`06-05-welcome-clipy-not-found`](png/06-welcome/06-05-welcome-clipy-not-found.png) | Welcome: Clipy's settings weren't found |
| [`06-06-welcome-clipy-no-match`](png/06-welcome/06-06-welcome-clipy-no-match.png) | Welcome: Clipy's settings file found, but nothing matched |

### 07 Dialogs

| Frame | What it shows |
|---|---|
| [`07-01-clear-history`](png/07-dialogs/07-01-clear-history.png) | Clear history? |
| [`07-02-restore-factory`](png/07-dialogs/07-02-restore-factory.png) | Restore factory settings |
| [`07-03-restore-everything-confirm`](png/07-dialogs/07-03-restore-everything-confirm.png) | Restore everything: type RESET |
| [`07-04-save-to-secrets`](png/07-dialogs/07-04-save-to-secrets.png) | Save to Secrets |
| [`07-05-change-secret-value`](png/07-dialogs/07-05-change-secret-value.png) | Change a secret's value |
| [`07-06-replace-value-confirm`](png/07-dialogs/07-06-replace-value-confirm.png) | Replace the saved value? |
| [`07-07-lower-history-limit`](png/07-dialogs/07-07-lower-history-limit.png) | Lower the history limit? |
| [`07-08-remove-old-items`](png/07-dialogs/07-08-remove-old-items.png) | Remove old items? |
| [`07-09-app-picker`](png/07-dialogs/07-09-app-picker.png) | Choose apps to exclude |
| [`07-10-shortcut-by-hand`](png/07-dialogs/07-10-shortcut-by-hand.png) | Build the shortcut by hand |
| [`07-11-dialogs-pt`](png/07-dialogs/07-11-dialogs-pt.png) | Clear history? in Portuguese (the tightest dialog) |

### 08 Toasts

| Frame | What it shows |
|---|---|
| [`08-01-toasts`](png/08-toasts/08-01-toasts.png) | Toasts: success, info, error, undo; status-bar messages |
| [`08-02-toast-undo-in-context`](png/08-toasts/08-02-toast-undo-in-context.png) | The undo toast in the window |

### 09 Menu-bar / tray menu

| Frame | What it shows |
|---|---|
| [`09-01-tray-macos`](png/09-tray-menu/09-01-tray-macos.png) | Menu-bar menu on macOS, with a submenu and the icon styles |
| [`09-02-tray-windows`](png/09-tray-menu/09-02-tray-windows.png) | Tray menu on Windows 11 |
| [`09-03-tray-linux`](png/09-tray-menu/09-03-tray-linux.png) | Tray menu on GNOME and on KDE Plasma |
| [`09-04-tray-states`](png/09-tray-menu/09-04-tray-states.png) | Tray menu: paused, update available, empty |

### 10 Per system

| Frame | What it shows |
|---|---|
| [`10-01-window-macos`](png/10-systems/10-01-window-macos.png) | Window on macOS |
| [`10-02-window-windows`](png/10-systems/10-02-window-windows.png) | Window on Windows 11 (Ctrl keys, Credential Manager) |
| [`10-03-window-gnome`](png/10-systems/10-03-window-gnome.png) | Window on GNOME |
| [`10-04-window-kde`](png/10-systems/10-04-window-kde.png) | Window on KDE Plasma (Settings → Shortcuts with Ctrl / Alt labels) |
| [`10-05-keys-and-fonts`](png/10-systems/10-05-keys-and-fonts.png) | Key labels per system, what changes per system, pop-up with Ctrl labels |

### 11 Themes

| Frame | What it shows |
|---|---|
| [`11-01-history-light`](png/11-themes/11-01-history-light.png) | Light (base) |
| [`11-02-history-dark`](png/11-themes/11-02-history-dark.png) | Dark (base) |
| [`11-03-history-midnight`](png/11-themes/11-03-history-midnight.png) | Midnight (optional), with glow, glass and grid on |
| [`11-04-history-sepia`](png/11-themes/11-04-history-sepia.png) | Sepia (optional) |
| [`11-05-history-forest`](png/11-themes/11-05-history-forest.png) | Forest (optional) |
| [`11-06-history-high-contrast`](png/11-themes/11-06-history-high-contrast.png) | High contrast (optional) |
| [`11-07-popups-all-themes`](png/11-themes/11-07-popups-all-themes.png) | The pop-up in all six themes |
| [`11-08-components-all-themes`](png/11-themes/11-08-components-all-themes.png) | Buttons, choices, badges, rows, toast and dialog in all six themes |
| [`11-09-history-light-effects`](png/11-themes/11-09-history-light-effects.png) | Light with Glow, Glass panels and the grid on |
| [`11-10-history-dark-effects`](png/11-themes/11-10-history-dark-effects.png) | Dark with Glow, Glass panels and the grid on |

### 12 Accessibility

| Frame | What it shows |
|---|---|
| [`12-01-screen-reader-names`](png/12-accessibility/12-01-screen-reader-names.png) | Screen-reader names, numbered on the window |
| [`12-02-focus-order-and-targets`](png/12-accessibility/12-02-focus-order-and-targets.png) | Focus ring, Tab order, smallest sizes |
