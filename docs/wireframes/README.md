# ClipCraft "Slate": a proposed new interface

> **Status: built.** This proposal (made for 0.4.3, 2026-11-26) was approved and became the "Slate"
> interface in 0.6; [docs/specs/slate.md](../specs/slate.md) is the implementation spec. The frames
> and the text below are kept as proposed and are not updated as the app changes. Two parts are
> still live: `tools/tokens.py` is the source of the colour values (a test in
> `apps/clipcraft/src/theme.rs` compares the app's palette with it), and
> [CONTRAST.md](CONTRAST.md) is generated from it.

A design proposal for ClipCraft 0.4.3, made in FigCraft. It covers every screen, dialog, menu
and state of today's app. Nothing is removed: [FEATURES.md](FEATURES.md) maps each feature to
the frame where it lives.

This folder is a proposal only. No app code changes with it.

| File | What it is |
|---|---|
| [`clipcraft-slate.figcraft`](clipcraft-slate.figcraft) | The FigCraft document: 14 pages, 104 frames, 75 variables (39 colours in 6 theme modes, 5 accent colours in 12 accent modes, 31 sizes in 4 system modes), 12 styles (9 text styles with line heights, 3 elevation styles), a Button component set (5 kinds × 5 states) and 7 more components, 2 537 accessible-name annotations |
| `png/` | One PNG per frame at 1.5×, exported by FigCraft, in a folder per page |
| [`FEATURES.md`](FEATURES.md) | The feature inventory, each feature mapped to its frame |
| [`CONTRAST.md`](CONTRAST.md) | Contrast ratio of all 89 checked colour pairs in the six themes (plus 10 glass-composited pairs and the lightness-apart pairs), and of the 26 accent pairs for the seven accents in Light and Dark |
| [`CRITIQUE.md`](CRITIQUE.md) | The adversarial critique this revision answers; see [Changes after critique](#changes-after-critique) |
| `tools/` | The scripts that build the document with FigCraft commands, and the contrast check |

## Why change

Today's look ("Cryo Console") is a dark, glowing instrument panel with a top tab bar. It works,
but three things hold it back:

1. **Room.** History filters, snippet folders and settings sections each take their own column
   or row inside the screen. In Portuguese the filter chips do not fit and must scroll.
2. **It looks like its own world.** The glow, glass and moving grid sit far from what macOS,
   Windows and GNOME / KDE apps look like.
3. **Colour carries a lot.** Selection, focus and kinds lean on tint and glow.

"Slate" is calm and plain: flat surfaces, few lines, one accent colour, and a sidebar that
every desktop system knows. State is always shown by shape or text as well as colour.

The rules that keep it calm (all applied after the critique):

- **Lines only where they are the affordance.** `border/control` is on fields, selects, checkboxes, radios, the
  switch-off track, secondary and icon buttons and the segmented track. Keycaps, toasts, banners, settings groups,
  content previews and stat lists have none. Panes are split by one hairline.
- **Accent means three things:** the selection (tint + bar), the one filled button of a window (Paste, or a dialog's
  confirm), and switches / checkboxes. Kind colours (pinned, temporary, secret) live in the 24 pt tile only; titles and
  headers are never coloured. Danger shows on hover, focus and while confirming.
- **Say each thing once.** Counts live in the sidebar; there is no brand row (the title bar names the app); a settings
  page never repeats its title as a group title or row label.
- **One scale.** Space 2 4 8 12 16 20 24 32, radius 2 4 6 8 12 full, five type steps with fixed line heights. The
  generator refuses nothing silently: it reports any off-scale value, and the build reports none.

## Main changes compared with today

| Today | Slate | Why |
|---|---|---|
| Top bar with four tabs | Left sidebar (224 pt), an icon rail (52 pt) in a narrow window | A sidebar is native on all three systems and leaves the full height to lists. 224 pt is what "Privacidade e secrets" needs beside its icon |
| History filter chips above the list | Filters are sub-items of History in the sidebar, each with its kind icon and count | They fit in Portuguese; the list gains a row. In the narrow window they are one button (funnel, "All 18") |
| Snippets: folders column + list + editor (three columns) | Folders are sub-items of Snippets in the sidebar, each with its snippet count and, on a second line, its shortcut; list + editor | Two columns instead of three. Today a folder shows its shortcut or its count; now it shows both |
| Settings: its own section list beside the content | The ten sections are sub-items of Settings in the sidebar | One navigation pattern for the whole app |
| "Saving copies" pill in the top bar | A plain 32 pt row with a switch at the foot of the sidebar | A switch says on / off without colour; paused adds a pause icon and the word |
| "NEW" badge in the settings list | The "NEW" badge beside the section title | The badge did not fit beside "Privacidade e secrets" |
| Preview actions: Paste, Copy only, Pin, More ▾, Delete | Same order; More is an icon button "More actions" | Fits in 340 pt in both languages |
| Shortcut badges inline | 16 pt neutral badges, absolute, centred on the top edge of each control; row numbers become keycaps in the same 20 pt slot; the strip overlays the bottom of the content | Nothing moves or re-truncates while ⌘ / Ctrl is held |
| Glow, glass, moving grid | Kept, and working in Light, Dark, Midnight, Sepia and Forest. The frames are drawn with them off, except `04-02-appearance`, `11-03-history-midnight`, `11-09-history-light-effects` and `11-10-history-dark-effects` | See "Effects" below |
| Light and dark themes with seven accents | One Theme grid: System, Light, Dark, Midnight, Sepia, Forest, High contrast; seven accents for Light and Dark | The owner asked for optional colour themes; one control instead of three |
| Chips 26 pt, some controls under 32 pt | Every control is at least 32 pt (status-bar button and segments included), rows 40 pt in the window and the pop-up, text never under 11 pt | Kept and tightened from 0.4.0 |
| Status bar with four counts | Status bar with the last-copy line or the key hint, the global shortcut and the keyboard button | Counts are in the sidebar; each thing is said once |
| Settings groups | No cards: a Heading 15 title and rows, 24 pt between groups, a 600 pt column, a 200 pt label column | Hierarchy from type and space, not boxes |

What did not change: the three-part History screen (list, detail), every action and shortcut,
every setting, and the tray menu's order. What moved one click away is listed in
[Changes after critique](#changes-after-critique) and in [FEATURES.md](FEATURES.md).

### Effects: glow, glass panels, background grid

The three settings of today's look are kept and keep working in both base themes, as in
`src/theme.rs` today, and in Midnight, Sepia and Forest. Only the new High contrast theme draws
none of them (its effect tokens are fully transparent or opaque).

| Setting | What it draws in Slate | Token |
|---|---|---|
| Glow (Off / Soft / Normal / Strong) | A soft light in the accent colour around the selected row's bar, the primary button and the keyboard focus ring: always outside the shape, never behind text. The setting scales its alpha | `fx/glow` |
| Glass panels (slider with its value, Solid … Clear) | The sidebar, the detail panel and the settings pane become slightly see-through, so the grid shows through them | `fx/glass-sidebar`, `fx/glass-surface` |
| Background (Moving grid / Still grid / Plain) | 1 pt lines every 32 pt behind the content, every fourth one stronger | `fx/grid`, `fx/grid-major` |

Text on a glass panel is checked against the panel fill composited over the window colour with
a major grid line behind it (`tools/tokens.py`, the "over window + grid" rows of CONTRAST.md).
Selected and hovered rows are opaque fills, so glass never lowers their contrast.

Most frames are drawn with the effects off, so the structure is easy to read. Which defaults
to ship (today: glow Normal, glass half, moving grid) is the owner's call; the design works
with either.

## Design tokens

All colours are FigCraft variables in the collection **Theme**, with one mode per theme.
A frame switches theme by switching its mode, so every screen can be rendered in every theme.
Sizes are in the collection **Metrics**, which has one mode per system (macOS, Windows, GNOME, KDE):
`radius/control` is 6 on macOS and GNOME and 4 on Windows and KDE. Every auto-layout gap, padding and
corner radius in the document is bound to a Metrics variable, every text layer to a text style, and
every shadow to an elevation style whose colour is bound to `shadow/color`.

### Palettes

Light and Dark are the base themes; "System" follows the computer. Midnight, Sepia, Forest and
High contrast are optional. All seven are cards of one Theme grid (Settings → Appearance).

| Token | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| `bg/window` | `#F6F7F9` | `#16181D` | `#0B1020` | `#F4ECDD` | `#101A16` | `#000000` |
| `bg/sidebar` | `#ECEEF2` | `#111317` | `#070A12` | `#EADFCB` | `#0B1310` | `#000000` |
| `bg/surface` | `#FFFFFF` | `#1E2128` | `#121A30` | `#FBF6EA` | `#17241E` | `#0A0A0A` |
| `bg/raised` | `#FFFFFF` | `#262A33` | `#1A2440` | `#FFFBF2` | `#1E2F27` | `#141414` |
| `bg/hover` | `#E4E7EC` | `#2A2E38` | `#1C2747` | `#E6DAC3` | `#1F2F26` | `#262626` |
| `bg/selected` | `#DCE8FB` | `#293346` | `#10334B` | `#E8D09B` | `#173A2C` | `#00306B` |
| `border/subtle` | `#DADEE5` | `#2D323C` | `#223052` | `#D9CBB0` | `#263A30` | `#5C5C5C` |
| `border/control` | `#737C8B` | `#7C8698` | `#6C82B5` | `#786A4F` | `#7A9C8B` | `#FFFFFF` |
| `text/primary` | `#14181F` | `#F1F3F7` | `#EAF2FF` | `#2B2317` | `#ECF5EF` | `#FFFFFF` |
| `text/secondary` | `#414956` | `#C2C8D2` | `#B4C0DC` | `#4D4232` | `#BFD0C6` | `#F0F0F0` |
| `text/tertiary` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5A4E3B` | `#9DB3A7` | `#D6D6D6` |
| `accent/fill` | `#1F5FD0` | `#7DB0FF` | `#56BFD8` | `#9A4B12` | `#5FD9A3` | `#FFD60A` |
| `accent/on-fill` | `#FFFFFF` | `#0B1626` | `#04121C` | `#FFFFFF` | `#06231A` | `#000000` |
| `accent/text` | `#1B55BD` | `#8CBBFF` | `#7AD7EC` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `focus/ring` | `#1F5FD0` | `#8CBBFF` | `#7AD7EC` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `kind/pinned` | `#7D5200` | `#F2BE5C` | `#FFC24A` | `#734D00` | `#F2C45C` | `#FFC83D` |
| `kind/pinned-bg` | `#FBF0D9` | `#3A2F14` | `#3A2D10` | `#F6EBCF` | `#3A3415` | `#3D2E00` |
| `kind/temporary` | `#9A430A` | `#FF9D5C` | `#FF9A57` | `#873A0A` | `#FFA366` | `#FFA057` |
| `kind/temporary-bg` | `#FCE9DC` | `#40281A` | `#3F2414` | `#F6DCC6` | `#3D2A1B` | `#401E00` |
| `kind/secret` | `#5B3FD6` | `#B7A4FF` | `#B59CFF` | `#6B3F5A` | `#C0AEFF` | `#C9B8FF` |
| `kind/secret-bg` | `#ECE8FC` | `#2B2550` | `#261F52` | `#ECDCD8` | `#2A2C4A` | `#1F1250` |
| `state/danger` | `#B4233C` | `#FF8093` | `#FF7A90` | `#9C2136` | `#FF8A8A` | `#FF8A9A` |
| `state/danger-bg` | `#FBE6EA` | `#45202A` | `#451C28` | `#F5D9D6` | `#44221F` | `#4A0012` |
| `state/danger-fill` | `#B4233C` | `#FF6B6B` | `#FF6B6B` | `#9C2136` | `#FF6B6B` | `#FF8A9A` |
| `state/on-danger` | `#FFFFFF` | `#2A0A10` | `#2A0A10` | `#FFFFFF` | `#2A0A0A` | `#000000` |
| `state/success` | `#0B6E45` | `#5FD9A3` | `#3DF5A0` | `#275C27` | `#7BE0A0` | `#5CF0A8` |
| `state/success-bg` | `#DFF3EA` | `#17382B` | `#0E3A2A` | `#DCE8CC` | `#1A3C2A` | `#003D22` |
| `code/keyword` | `#8A2DA8` | `#D69CFF` | `#C9A2FF` | `#8A2D8A` | `#D6A8FF` | `#E0B0FF` |
| `code/string` | `#0B6E45` | `#7BD8A8` | `#5BEFB0` | `#275C27` | `#9BE0A0` | `#7DF0B0` |
| `code/number` | `#9A430A` | `#FFAE78` | `#FFB070` | `#873A0A` | `#FFB680` | `#FFB070` |
| `code/comment` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5A4E3B` | `#9DB3A7` | `#D6D6D6` |
| `overlay/scrim` | `#14181F66` | `#00000099` | `#00000099` | `#2B231766` | `#00000099` | `#000000B3` |
| `shadow/color` | `#14181F2E` | `#00000073` | `#00000080` | `#2B23172E` | `#00000073` | `#00000000` |
| `fx/glow` | `#1F5FD047` | `#7DB0FF73` | `#56BFD873` | `#9A4B1247` | `#5FD9A373` | `#00000000` |
| `fx/grid` | `#14181F0A` | `#FFFFFF0A` | `#FFFFFF0A` | `#2B23170A` | `#FFFFFF0A` | `#00000000` |
| `fx/grid-major` | `#14181F17` | `#FFFFFF17` | `#FFFFFF17` | `#2B231717` | `#FFFFFF17` | `#00000000` |
| `fx/glass-sidebar` | `#ECEEF2EB` | `#111317E1` | `#070A12E1` | `#EADFCBEB` | `#0B1310E1` | `#000000FF` |
| `fx/glass-surface` | `#FFFFFFEB` | `#1E2128E1` | `#121A30E1` | `#FBF6EAEB` | `#17241EE1` | `#0A0A0AFF` |
| `desktop` | `#C9D2E0` | `#0A0B0E` | `#04060C` | `#D6C7A8` | `#070C0A` | `#1A1A1A` |

`desktop` is only the backdrop of the frames, not part of the app.

### Contrast (WCAG 2.x, AA)

`tools/tokens.py` computes the ratio of 89 foreground / background pairs in each
theme: every text colour on every surface it is drawn on (4.5:1), and every control border,
focus ring and filled control against the surfaces around it (3:1). After the critique it also
enforces: headroom on the selected row (`text/tertiary` on `bg/selected` at 5.0 or more,
`border/control` on `bg/selected` at 3.3 or more, in every theme and with every accent); the ten
glass-composited pairs; and a lightness difference of 1.08:1 between same-hue fills (selected,
hover, pinned badge) in Sepia, Forest and Midnight. Everything passes.

What changed in the palette to get there: `bg/selected` in Dark (`#293346`), Midnight (`#10334B`)
and Sepia (`#E8D09B`); `bg/hover` in Sepia and Forest; Sepia's `border/control`, `text/tertiary`,
pinned badge fill and its kind / state colours, remapped to earth hues (the secret tint is a plum,
not a violet); Midnight's accent, a calmer cyan (`#56BFD8` instead of `#22E4FF`); and
`state/danger-fill` in Dark, Midnight and Forest (`#FF6B6B`, a red, not a pink).

| Lowest ratio | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 5.10 | 5.17 | 5.08 | 4.86 | 5.52 | 5.72 |
| control / non-text pairs (need 3.0) | 3.40 | 3.45 | 3.44 | 3.51 | 4.15 | 8.21 |
| `text/tertiary` on `bg/selected` (need 5.0) | 5.14 | 5.17 | 5.08 | 5.38 | 5.63 | 8.84 |
| `border/control` on `bg/selected` (need 3.3) | 3.41 | 3.45 | 3.44 | 3.51 | 4.15 | 12.84 |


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

The app's seven accents (`Accent::ALL` in `src/theme.rs`: Coral, Cyan, Blue, Violet, Emerald,
Amber, Rose) apply to the Light and Dark themes. Each has four values per mode:
the fill, the text on the fill, the accent text (also the focus ring in Dark; in Light the
ring is the fill), and the selected-row tint. Coral is the new-install default and echoes the illustrated clipboard icon. Blue remains the base Light/Dark palette accent (`#1F5FD0` / `#7DB0FF`); its values are retained.
The other three are derived from the fill. `tools/tokens.py` runs the 26 pairs that involve an
accent token or the selected tint for every accent in both modes: all 364 pass, so no fill had
to be changed. In Dark the selected tint is the window colour mixed with a little of the accent (Coral 18 %, Cyan 16 %,
Blue 18 %, Violet 18 %, Emerald 14 %, Amber 16 %, Rose 20 %): chosen so that weak text on a selected
row reaches 5.0:1 and control borders 3.3:1, with headroom, not the bare 4.5 / 3.0. The row keeps its
bar, which carries the selection. Frame: `00-05-accents`. Full table in [CONTRAST.md](CONTRAST.md).

| Token | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `accent/fill` | `#B83F2F` | `#F08070` | `#006BA1` | `#22E4FF` | `#1F5FD0` | `#7DB0FF` | `#6247EB` | `#B59CFF` | `#0B7449` | `#3DF5A0` | `#8B5B00` | `#FFC24A` | `#BF285D` | `#FF7AA8` |
| `accent/on-fill` | `#FFFFFF` | `#2A1410` | `#FFFFFF` | `#041B1F` | `#FFFFFF` | `#0B1626` | `#FFFFFF` | `#16131F` | `#FFFFFF` | `#071D13` | `#FFFFFF` | `#1F1709` | `#FFFFFF` | `#1F0F14` |
| `accent/text` | `#AE3A2E` | `#FF9A8D` | `#006091` | `#3DE7FF` | `#1B55BD` | `#8CBBFF` | `#5840D4` | `#BEA8FF` | `#0A6842` | `#54F6AB` | `#7D5200` | `#FFC960` | `#AC2454` | `#FF8AB2` |
| `bg/selected` | `#F8E4E0` | `#4A2926` | `#DBEAF2` | `#183941` | `#DCE8FB` | `#293346` | `#E9E5FC` | `#333046` | `#DDECE6` | `#1B372F` | `#EFE8DB` | `#3B3324` | `#F6E1E8` | `#452C39` |

| Foreground on background | Needs | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `text/primary` on `bg/selected` | 4.5:1 | 14.54 | 11.55 | 14.46 | 11.12 | 14.39 | 11.41 | 14.47 | 11.44 | 14.59 | 11.57 | 14.60 | 11.22 | 14.28 | 11.30 |
| `text/secondary` on `bg/selected` | 4.5:1 | 7.42 | 7.63 | 7.38 | 7.34 | 7.34 | 7.54 | 7.39 | 7.56 | 7.45 | 7.64 | 7.45 | 7.41 | 7.29 | 7.47 |
| `text/tertiary` on `bg/selected` | 5.0:1 | 5.20 | 5.23 | 5.17 | 5.03 | 5.14 | 5.17 | 5.17 | 5.18 | 5.21 | 5.24 | 5.22 | 5.08 | 5.10 | 5.12 |
| `accent/text` on `bg/window` | 4.5:1 | 5.69 | 8.68 | 6.36 | 11.90 | 6.36 | 9.02 | 6.32 | 8.65 | 6.38 | 12.81 | 6.36 | 11.65 | 6.25 | 8.06 |
| `accent/text` on `bg/sidebar` | 4.5:1 | 5.25 | 9.08 | 5.87 | 12.46 | 5.87 | 9.45 | 5.83 | 9.06 | 5.89 | 13.41 | 5.87 | 12.20 | 5.77 | 8.44 |
| `accent/text` on `bg/surface` | 4.5:1 | 6.10 | 7.87 | 6.81 | 10.80 | 6.82 | 8.18 | 6.78 | 7.85 | 6.84 | 11.62 | 6.82 | 10.57 | 6.70 | 7.31 |
| `accent/text` on `bg/raised` | 4.5:1 | 6.10 | 7.02 | 6.81 | 9.63 | 6.82 | 7.30 | 6.78 | 7.00 | 6.84 | 10.36 | 6.82 | 9.43 | 6.70 | 6.52 |
| `accent/text` on `bg/hover` | 4.5:1 | 4.92 | 6.63 | 5.50 | 9.10 | 5.50 | 6.90 | 5.47 | 6.62 | 5.51 | 9.80 | 5.50 | 8.91 | 5.40 | 6.16 |
| `accent/text` on `bg/selected` | 4.5:1 | 4.98 | 6.27 | 5.54 | 8.28 | 5.51 | 6.44 | 5.51 | 6.20 | 5.60 | 9.27 | 5.60 | 8.18 | 5.38 | 5.70 |
| `kind/pinned` on `bg/selected` | 4.5:1 | 5.58 | 7.51 | 5.54 | 7.23 | 5.51 | 7.42 | 5.55 | 7.44 | 5.59 | 7.52 | 5.60 | 7.30 | 5.47 | 7.35 |
| `kind/temporary` on `bg/selected` | 4.5:1 | 5.40 | 6.25 | 5.36 | 6.02 | 5.34 | 6.18 | 5.37 | 6.19 | 5.41 | 6.26 | 5.42 | 6.07 | 5.30 | 6.12 |
| `kind/secret` on `bg/selected` | 4.5:1 | 5.49 | 5.97 | 5.46 | 5.74 | 5.43 | 5.90 | 5.46 | 5.91 | 5.51 | 5.98 | 5.51 | 5.80 | 5.39 | 5.84 |
| `state/danger` on `bg/selected` | 4.5:1 | 5.29 | 5.35 | 5.26 | 5.15 | 5.23 | 5.29 | 5.26 | 5.30 | 5.30 | 5.36 | 5.31 | 5.20 | 5.19 | 5.24 |
| `state/success` on `bg/selected` | 4.5:1 | 5.15 | 7.30 | 5.12 | 7.02 | 5.10 | 7.21 | 5.13 | 7.23 | 5.17 | 7.31 | 5.18 | 7.09 | 5.06 | 7.14 |
| `accent/on-fill` on `accent/fill` | 4.5:1 | 5.54 | 6.66 | 5.80 | 11.52 | 5.82 | 8.23 | 5.80 | 7.99 | 5.82 | 12.37 | 5.84 | 11.03 | 5.71 | 7.57 |
| `focus/ring` on `bg/window` | 3.0:1 | 5.17 | 8.68 | 5.42 | 11.90 | 5.43 | 9.02 | 5.41 | 8.65 | 5.43 | 12.81 | 5.45 | 11.65 | 5.33 | 8.06 |
| `accent/fill` on `bg/window` | 3.0:1 | 5.17 | 6.79 | 5.42 | 11.51 | 5.43 | 8.06 | 5.41 | 7.75 | 5.43 | 12.49 | 5.45 | 11.05 | 5.33 | 7.27 |
| `focus/ring` on `bg/sidebar` | 3.0:1 | 4.77 | 9.08 | 5.00 | 12.46 | 5.01 | 9.45 | 4.99 | 9.06 | 5.01 | 13.41 | 5.03 | 12.20 | 4.92 | 8.44 |
| `accent/fill` on `bg/sidebar` | 3.0:1 | 4.77 | 7.11 | 5.00 | 12.05 | 5.01 | 8.44 | 4.99 | 8.11 | 5.01 | 13.08 | 5.03 | 11.57 | 4.92 | 7.62 |
| `focus/ring` on `bg/surface` | 3.0:1 | 5.54 | 7.87 | 5.80 | 10.80 | 5.82 | 8.18 | 5.80 | 7.85 | 5.82 | 11.62 | 5.84 | 10.57 | 5.71 | 7.31 |
| `accent/fill` on `bg/surface` | 3.0:1 | 5.54 | 6.16 | 5.80 | 10.44 | 5.82 | 7.31 | 5.80 | 7.03 | 5.82 | 11.33 | 5.84 | 10.03 | 5.71 | 6.60 |
| `focus/ring` on `bg/raised` | 3.0:1 | 5.54 | 7.02 | 5.80 | 9.63 | 5.82 | 7.30 | 5.80 | 7.00 | 5.82 | 10.36 | 5.84 | 9.43 | 5.71 | 6.52 |
| `accent/fill` on `bg/raised` | 3.0:1 | 5.54 | 5.49 | 5.80 | 9.31 | 5.82 | 6.52 | 5.80 | 6.27 | 5.82 | 10.10 | 5.84 | 8.94 | 5.71 | 5.89 |
| `focus/ring` on `bg/selected` | 3.0:1 | 4.53 | 6.27 | 4.72 | 8.28 | 4.71 | 6.44 | 4.72 | 6.20 | 4.77 | 9.27 | 4.80 | 8.18 | 4.58 | 5.70 |
| `accent/fill` on `bg/selected` | 3.0:1 | 4.53 | 4.91 | 4.72 | 8.00 | 4.71 | 5.75 | 4.72 | 5.55 | 4.77 | 9.04 | 4.80 | 7.76 | 4.58 | 5.14 |
| `border/control` on `bg/selected` | 3.3:1 | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |

| Lowest ratio | Coral Light | Coral Dark | Cyan Light | Cyan Dark | Blue Light | Blue Dark | Violet Light | Violet Dark | Emerald Light | Emerald Dark | Amber Light | Amber Dark | Rose Light | Rose Dark |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| text pairs (need 4.5) | 4.92 | 5.23 | 5.12 | 5.03 | 5.10 | 5.17 | 5.13 | 5.18 | 5.17 | 5.24 | 5.18 | 5.08 | 5.06 | 5.12 |
| control / non-text pairs (need 3.0) | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |
| `text/tertiary` on `bg/selected` (need 5.0) | 5.20 | 5.23 | 5.17 | 5.03 | 5.14 | 5.17 | 5.17 | 5.18 | 5.21 | 5.24 | 5.22 | 5.08 | 5.10 | 5.12 |
| `border/control` on `bg/selected` (need 3.3) | 3.44 | 3.50 | 3.42 | 3.36 | 3.41 | 3.45 | 3.43 | 3.46 | 3.45 | 3.50 | 3.46 | 3.39 | 3.38 | 3.42 |

### Type, space, shape

| Token | Value |
|---|---|
| Interface font | Inter (bundle Regular, Medium, Semi Bold), then the system font |
| Monospace font | Menlo / Cascadia Mono / DejaVu Sans Mono. Only for code, colour codes, shown secrets, `{date}` templates and regex fields; never for prose |
| Text styles (size / line height) | Title 20 / 28 Semi Bold (page title) · Heading 15 / 20 Semi Bold (group, panel, dialog and empty-state titles) · Body 13 / 18 Regular and Medium · Label 12 / 16 Regular and Medium (field labels, helper text in `text/secondary`) · Caption 11 / 14 Regular and Medium (times, counts, units, keycaps) · Mono 12 / 18 |
| Smallest text | 11 pt |
| Spacing (`space/*`) | 2, 4, 8, 12, 16, 20, 24, 32. Controls are padded 8 (buttons 12), panels and the sidebar 12 or 16, the settings pane 24, groups are 24 apart |
| Radii (`radius/*`) | bar 2, badge 4, control 6 (4 on Windows and KDE), card 8, dialog 12, full (switch, radio, dots). The window's own corner is the system's |
| Heights | control 32, status bar 32, row 40 in the window and the pop-up (compact 32, spacious 48), sidebar item 32, toast 36, banner 40 |
| Widths | sidebar 224, rail 52, detail panel 340 (300 narrow), pop-up list 380 + the same 340 panel, dialogs 400 (confirm) and 480 (form, picker, welcome), settings column 600 with a 200 label column |
| Strokes | hairline 1, focus ring 2 (outside the control, radius + 2) |
| Elevation | Window (0, 16, blur 40), Pop-over (0, 8, blur 24), Card (0, 1, blur 2): three effect styles, colour bound to `shadow/color` (warm in Sepia, none in High contrast) |
| Motion | `motion/fast` 90 ms, `motion/base` 140 ms, `motion/slow` 220 ms; see "Motion" |

### The row

One row for the window, the pop-up, snippets and secrets (`row()` in `tools/ui.py`):

`[selection bar 3] [index 20, right-aligned; a keycap with the ⌘ digit while ⌘ is held] [tile 24] [title, fills] [badge] [pin slot 12] [time 44, right-aligned]`

Empty slots keep their width, so pins and times line up down the list. The title weight never changes
on selection. Times are short ("32 s", "2 min", "1 d", "now"): number, no-break space, unit, in both
languages. In the pop-up the source app's icon is a 12 pt overlay on the tile's corner.

### Components

Real FigCraft components (page "Components"): a **Button** component set with the properties
Kind (Primary, Secondary, Danger, Danger fill, Ghost) and State (Default, Hover, Pressed, Focus,
Disabled) and a text property Label; Toggle (On, Off), Checkbox (On, Off), Radio (On, Off) and
Keycap. Every label-only button and every keycap, switch, checkbox and radio on the screens is an
instance. The parts that take an icon or slots (icon buttons, buttons with an icon, fields, selects,
segmented control, badges, list rows, sidebar items, menus, toasts, dialogs, banners) are built by
one function each in `tools/ui.py`, named by role, so they are the same everywhere;
`00-03-components` shows them all with their Default, Hover, Pressed / selected, Focus and Disabled
states. Promoting those to components with slots is left for the build phase (see "Limits").

### Motion

Frame: `00-06-motion`. Easing `cubic-bezier(0.2, 0, 0, 1)` for enter and move; linear for the countdown.

| What moves | How | Timing |
|---|---|---|
| Hover, press | fill cross-fade | fast, 90 ms |
| Selection (row, sidebar) | fill and bar fade; no slide | fast |
| Detail panel content | cross-fade | fast |
| Sidebar group opens | height | base, 140 ms |
| Banner, in-place confirm | height + fade | base |
| Toast | fade + 8 pt rise in, fade out; a new toast replaces the one showing, they never stack. Success and info stay 1.6 s plus 50 ms per character over 12, at most 4 s; errors 4 s; undo 6 s | base in, fast out |
| Rail collapse (224 → 52) | width; labels fade in the first 90 ms | slow, 220 ms |
| Shortcut badges and strip | appear after a 300 ms hold; the strip overlays the bottom of the content and never resizes the list | fade, fast |
| Countdown bar | linear width; one colour change in the last 10 s; no pulse | linear |
| Reduce motion | every duration 0 except opacity at 90 ms; the grid is still; the countdown steps once per second | |

## Per system

Frames: `10-01` to `10-05`, `09-01` to `09-03`.

| | macOS | Windows | Linux |
|---|---|---|---|
| Window frame | The system's title bar with the traffic lights | The system's title bar, caption buttons on the right | GNOME header bar, KDE Breeze title bar |
| Shortcuts shown as | Symbols in Apple's order, ⌃ ⌥ ⇧ ⌘ then the key ("⇧⌘V"); the key is Return | Words in the order Ctrl+Alt+Shift+key; the key is Enter | Same as Windows |
| Control radius | 6 | 4 | GNOME 6, KDE 4 |
| Dialog buttons (right-aligned) | [Cancel] [Confirm] | [Confirm] [Cancel] | GNOME [Cancel] [Confirm], KDE [Confirm] [Cancel] |
| Wording | "menu-bar", "Return", "Hold ⌥" | "tray", "Enter", "Hold Alt" | Same as Windows |
| Tray | Menu-bar extra, menu opens downwards | Notification area, menu opens upwards | AppIndicator / StatusNotifierItem |
| Settings section name | Menu bar | Tray menu | Tray menu |
| Secrets live in | Keychain | Credential Manager | Secret Service keyring |
| Font fallback | SF Pro, Menlo | Segoe UI Variable, Cascadia Mono | Cantarell / Noto Sans, DejaVu Sans Mono |
| Only here | Paste permission (banner, welcome step 2, About), Dock icon, confidential and other-device marks | — | Wayland note in Exclude apps |

One formatter (`K()` and `osx()` in `tools/lib.py`, `theme::sc` in the app) writes every chord and
every per-system word; the interface never shows "X / Y" for two systems. A third, safer or different
action of a dialog ("Clear everything", "Save a backup first…", "Browse…") sits at the far left on
every system (`07-13-button-order-per-system`). The Wayland note of Exclude apps is shown on Linux only.

The app draws nothing in the title bar, so each system keeps its own. Keycaps grow with the
word ("Ctrl", "Shift"), which is why shortcut columns are wider on Windows and Linux
(`10-04-window-kde`, where the shortcut reference is two columns with a 132 pt key column).

The frames use Inter everywhere, because Segoe UI and Cantarell are not installed on the Mac
that rendered them. With the fallback fonts the widths differ by a few percent; the layouts
have that slack (the tightest is the detail action row: about 286 of 308 pt in English, about 300 in Portuguese with "Apenas copiar").

The tray menus (`09-*`) are drawn by the system. The frames show the order and grouping, in
each system's menu style: radius, row height and selection colour come from the system. They are
not pixel copies of the system menus.

## Accessibility

- **Names.** Every control carries its screen-reader name, role and state as an annotation in
  the `.figcraft` file (category "Accessible name"). `12-01-screen-reader-names` shows twelve
  of them on the window. Hidden items read "Hidden item"; secrets read their name only.
- **Focus.** A whole 2 pt ring outside the control in `focus/ring`, at the control's radius + 2, at
  least 3:1 on every surface. Lists keep a 2 pt inset inside their clip, so a focused row's ring is
  never cut. `focus/ring` means keyboard focus and nothing else: a chosen theme card has an accent
  stroke and a check badge, a chosen accent swatch a `text/primary` ring and a check. Tab order is
  reading order (`12-02-focus-order-and-targets`).
- **Sizes.** Text is 11 pt or more. Controls are 32 pt or more, including the status-bar keyboard
  button (32 × 32) and each segment of a segmented control (a 32 pt target around a 28 pt chip). The
  switch (36×20) and the checkbox (18×18) sit in a 32 pt high click target.
- **Not colour alone.** Selection has a tint and a bar (and says "selected"); a chosen segment has a
  raised chip and a check; the saving state has a switch, a word and, when paused, a pause icon;
  kinds have an icon; every status line starts with its icon (warning triangle, check or info), in
  dialogs, the welcome, settings and banners.
- **Portuguese.** The Portuguese frames use the app's own strings from `src/i18n_pt.rs`.
  Words new to this design, the strings reworded after the critique and the localised sample
  content have a Portuguese form in `tools/lib.py` that would need adding to the table. The
  glossary of `src/i18n_pt.rs` is kept: "Secrets" / "o secret" (#23), "apps ignorados" (#22),
  "Pausado" / "o salvamento" (#20). The About credits line now names the
  "Slate" design instead of "Cryo Console"; that string needs changing in the app too.

## Mapping to egui and `src/theme.rs`

| Design | egui / code |
|---|---|
| Colour tokens | Fields of `theme::Palette`. Today it is built from `dark: bool` and `Accent`; add `ColorTheme { Default, Midnight, Sepia, Forest, HighContrast }` to `ThemeLook` and build the palette from (theme choice, colour theme, accent). The token table above is the data. |
| `accent/fill`, `accent/text`, `accent/on-fill`, `bg/selected` | `Accent::colors()` already returns two colours per mode; add the text on the fill and the selected tint from the accent table (`ACCENTS` in `tools/tokens.py`) |
| `fx/glow`, `fx/grid`, `fx/glass-*` | `pal.glow`, `grid_alpha()`, `panel_fill_ctx()` in `theme.rs`, unchanged in principle; new alphas |
| Sidebar | `egui::SidePanel::left` at 224 pt, 52 pt when the window is under about 820 pt wide. Replaces the top `TopBottomPanel` tabs. Items are custom-painted rows like today's settings nav |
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
28 000 commands (`node.create`, `instance.create`, `variable.*`, `style.*`,
`annotation.add`), and `figcraft-cli run` executes it in a headless FigCraft session and
saves the `.figcraft` file. `figcraft-cli export` renders the PNGs. The result was opened and
checked through the FigCraft MCP tools (`open_file`, `inspect_document`, `screenshot`).

```sh
python3 tools/tokens.py            # contrast check, fails if any pair is below AA
S=../../.claude/figcraft-out/slate # a scratch folder inside the repository
tools/run.sh $S                    # builds $S/out.figcraft (three passes), prints any off-scale value
tools/export.sh $S/out.figcraft png
```

The Settings frames are taller than the window so that each shows its whole section. The first
pass lets FigCraft lay them out and measures them (`tools/heights.json`). In the app the
content scrolls. The second pass measures every artboard (`tools/sizes.json`) and the third
places them so that none overlap; artboards have 64 pt of padding and clip, so every PNG holds its
whole window shadow on one background.

## Limits of this proposal

- Not tested with people, and not built: sizes come from the layout engine of FigCraft, not
  from egui.
- The frames are static. Hover, pressed, focus and disabled are drawn for the components
  (`00-03-components`); motion is specified in "Motion" and `00-06-motion`, not animated.
- Only Button, Toggle, Checkbox, Radio and Keycap are FigCraft components. Rows, sidebar items,
  fields, selects, segmented controls, toasts, dialogs and menu items are frames built by one
  function each; making them components with slots is build-phase work.
- Emoji icons (Settings → Icons → Emoji) are kept as a setting; the set reuses today's emoji glyphs
  unchanged, so it is not redrawn.
- With the reserved pin and time slots, a History title has about 160 pt in the 900 pt window (about
  25 characters) before it truncates; the detail panel shows the whole text.
- The four optional colour themes use their own accent; the seven accents are defined for Light and Dark only.
- The code colours are a small sample (keyword, string, number, comment), not all 21 languages.
- Tray menus and title bars are approximations of each system.

## Changes after critique

[CRITIQUE.md](CRITIQUE.md) lists 4 Critical, 23 Major and 18 Minor findings. All four Critical and all
23 Major findings were applied, three of them in part (C3, M15, M18), and all 18 Minor findings, one in
part (m17). The deviations are in the right-hand column.

Fixed in review: shortcut badges are measured per glyph, so none is wider than its control (the delete
button shows "⌫" alone; the pop-up's preview button has no badge, because even "Space" does not fit, and
the strip names the chord); the narrow detail panel puts "Open in Secrets" under "Remove from history"
when both do not fit, so neither language is cut; "Clear everything" keeps a danger outline beside the
danger-filled "Keep pinned, clear the rest"; the PT pop-up placeholder is translated; the Heights and
Radii labels in `00-02` fit their boxes.

Frames added: `00-06-motion`, `01-17-history-loading`, `01-18-history-error`,
`02-10-snippets-delete-confirm`, `03-06-secrets-vault-locked`, `06-07-welcome-paste-permission`,
`06-08-welcome-privacy`, `07-12-app-picker-loading`, `07-13-button-order-per-system`. No frame was
removed or renamed; `06-01`, `06-02` and `06-03` keep their names and now show pages of the three-page welcome.

| ID | Finding | What was done |
|---|---|---|
| C1 | Focus ring clipped on rows; ring colour also meant "selected" | Lists keep a 2 pt inset inside their clip, so the ring is whole (`01-13`, `12-02`). The ring is a 2 pt stroke outside the control at radius + 2. `focus/ring` is used for focus only: the chosen theme card has an accent stroke and a check badge, the chosen swatch a `text/primary` ring and a check (`04-02`); the pop-up field has the ring only while it has focus (`05-02` shows it without). Deviation: the ring is the control's own outside stroke, not a separate layer; the layout DSL cannot size an absolute layer to a fill-width parent, and the drawn result is the same |
| C2 | Two selection styles in one sidebar | One style, used once: the current item has the tint, the 3 × 16 bar and Medium weight; the parent of an open group has primary text and an accent icon and no fill; hover is `bg/hover`. Children are indented 16 pt (icon at 28, label at 52) with 16 pt icons; the dots are gone |
| C3 | Tokens are not what the document uses | Applied in part. Spacing 2 4 8 12 16 20 24 32 and radii 2 4 6 8 12 full are enforced by the generator (it reports any other value; the build reports none) and every gap, padding and radius is bound to a Metrics variable. Nine text styles with line heights; no unstyled text. Elevation styles are filled and bound to `shadow/color`. `size/sidebar` is true (224). Rows are 40 pt in the pop-up too. Button is a component set (Kind × State). Not done: rows, sidebar items, fields, selects, segmented controls, toasts, dialogs and menu items are still generated frames (named by role), because instances of them would need nested overrides the command script cannot address; their states are drawn in `00-03` |
| C4 | State by colour alone; a control under 32 pt | `status()` puts the icon first on every status line (dialogs, welcome, settings, About, banners). Status bar and its keyboard button are 32 pt. Each segment is a 32 pt target |
| M1 | Dark accents pass with no margin | Dark tints lowered to the suggested values; headroom targets 5.0 / 3.3 added to `tools/tokens.py` for themes and accents; glass-composited pairs added. Lowest selected-row pair is now 5.03 / 3.36 |
| M2 | Invisible NEW badge in `00-05-accents` | Both badges are built by `badge()`, bound to the accent set: NEW on `accent-set/fill`, `py` on `accent-set/selected` |
| M3 | Too many outlines | `border/control` only on real inputs and buttons. No stroke on keycaps, toasts (hairline), the undo button, the pop-up edge (hairline), the Saving row, the content preview, settings groups, stat lists, banners (a 3 pt state bar only) and the title bar |
| M4 | Kind colours leak | Titles are always `text/primary`; kind is carried by the tile; headers, pin glyphs and filter icons are neutral; the code tile and the language badge are neutral; status-bar dots are gone; delete is neutral at rest |
| M5 | Repeated numbers and names | Counts only in the sidebar (an open group shows them on its children; zeros are hidden) and in About. No brand row. One-section lists have no header. Settings groups renamed (Shortcut, Search, Position, Apps, Confidential copies, Network) and single-setting groups have no row label |
| M6 | Snippets column is a form on a list | One 32 pt header (folder, shortcut keycaps, ···) and one row (search + New snippet). Folder name, recorder, "show in the menu", Import, Export and Delete folder are in the "Folder" pop-over (`02-05`, `02-07`, beside `02-03`) |
| M7 | Banners shove content down | One 40 pt one-line banner with a text button; the blocked banner opens in place on "Fix…" (drawn beside `01-11`). In-place confirms put the question on its own line above right-aligned buttons |
| M8 | Primary and danger overused | One filled accent button per window. "New secret", "New snippet", "Resume", "Ask for permission", "Open the release page" are secondary. Delete is always a neutral 32 pt icon button at the trailing end, danger only while confirming. Destructive confirms are always danger-fill |
| M9 | Row and panel anatomy drift | One `row()` and one `detail()` for window and pop-up; fixed pin and time slots; weight never changes; one metadata vocabulary (Copied, Last used, Times used, Size, From). Deviation: the time slot is 44 pt, not 56, and the pin slot 12, because times are now short ("10 min", not "10 min ago") and the title needs the room |
| M10 | Prose in monospace | Plain text is Body 13; the setting is drawn off; mono only for code, colour codes, shown secrets, templates and regex; row numbers are Inter |
| M11 | Flat type hierarchy | Five steps: Title 20 / 28, Heading 15 / 20, Body 13 / 18, Label 12 / 16, Caption 11 / 14. Sidebar children are Body 13. Instructions are Label 12 `text/secondary`; Caption `text/tertiary` is for times, counts and units |
| M12 | Shortcut overlay moves and collides | Rows swap the digit for a keycap in the same 20 pt slot; tabs keep their count; badges are absolute, 16 pt, centred on the top edge, never wider than their control; the strip is an overlay with neutral keycaps and one legend |
| M13 | A Mac layout with three title bars | One chord formatter (⌃⌥⇧⌘ on macOS; Ctrl+Alt+Shift elsewhere), per-system wording (Return / Enter, menu-bar / tray, ⌥ / Alt), no emoji in labels, button order and control radius per system (`07-13`, `10-02`, `10-04`, `10-05`), two-column shortcut reference. The Wayland note is drawn on Linux only (no Linux frame of Exclude apps exists, so it is listed in `10-05`) |
| M14 | Design notes drawn as product copy | Notes moved beside the windows (`04-02`, `04-03`, `04-05`, `05-04`); option lists are drawn as opened menus beside the frame; one spelling, "color", in the English interface |
| M15 | Three theme controls; weak non-default themes | Applied in part. One Theme grid of seven; the accent is disabled with a caption when the theme has its own (beside `04-02`). Dark `state/danger-fill` is `#FF6B6B`. Sepia's selected, hover and pinned fills are told apart (1.09, 1.27, 1.17) and its kind tints are earth hues. Midnight's accent is a calmer cyan. Accent fills appear only on the primary button, switches and checkboxes. Not changed: High contrast keeps its navy selection with the yellow bar |
| M16 | Five dialog widths; welcome too tall | Two widths (400, 480), no title icons, one structure. The welcome is three pages in a 480 × 400 sheet with page dots, Back / Next and Skip on every page. "Type the shortcut" has its modifiers in one row, Cancel, and sits under its row (432 pt wide, to hold four named modifiers) |
| M17 | Empty, loading and error states | One centred message per window (24 pt line icon, Heading 15, one line, one action), the detail panel hidden. Consistent punctuation and wording. Added loading and error frames (`01-17`, `01-18`, `03-06`, `07-12`) |
| M18 | Portuguese | Applied in part. Done: "Remover do histórico", "Return para colar" on macOS, one time format, "Automático (sistema)", "Apps ignorados", all sample content localised. Not done: translating "Secrets" to "Segredos": `src/i18n_pt.rs` records the owner's decision (#23) that "Secrets" / "o secret" stay in English. For the same reason "Retomar o salvamento" (#20) replaces the critique's "Retomar gravação". "Copiar sem colar" does not fit the action row with real metrics (318 of 308 pt), so Copy only is "Apenas copiar" |
| M19 | English microcopy | "By hand" is the keyboard icon button "Type the shortcut"; "Keep"; destructive verbs are Delete / Clear / Remove ("Delete secret"); one unit style; "21 characters"; toasts without full stops; "Using an item" is a three-row table; the out-of-order sample dates are gone |
| M20 | Motion not specified | "Motion" in this README and `00-06-motion`; `motion/*` variables |
| M21 | Settings are stacked cards | No cards; 24 pt between groups; 600 pt column; label column 200; helper text under its control; inline sentences are label + field + unit; the clear slot of recorders is reserved in Settings; 40 pt row pitch; "How it works" behind a disclosure; "Updates" is "Network" |
| M22 | Iconography | Strokes are 1.5 (1.75 for the check inside the checkbox). New icons: wrench (Advanced), menubar, funnel, contrast (Appearance), indent (Format), link (URL kind), rows (All); All snippets uses stack; filters use kind icons. The rail has no logo; its saving control is a dot (saving) or a pause glyph (paused). The emoji set reuses today's glyphs |
| M23 | Pop-up chrome | One header row (search, History / Snippets as two icon segments, Preview, Window), one 32 pt footer bar with Clear history… last, whole rows, the window's detail panel with Paste and Copy only, hairline edge, a six-key strip. Deviation: the switch is icon-only so the search field keeps its width; the placeholder names the scope |
| m1 | Export artefacts | Artboards have 64 pt padding, clip, and are placed from measured sizes so none overlap; composite boards have one background |
| m2 | Selection changes weight | Row titles stay Regular |
| m3 | Permanent hint line | Moved to the status bar ("↑ ↓ to move, Return to paste") |
| m4 | Keycaps in the search field | One quiet "⌘F" text hint, hidden when the field has text |
| m5 | Saving card; "paused" three times | A plain 32 pt row under a hairline; paused is the row (icon + word) and the one-line banner; the status-bar suffix is gone |
| m6 | Toasts are pills in pills | One 36 pt toast, radius 8, hairline, pop-over shadow, at the bottom centre of the list column; Undo is a text button with a quiet key; duration rule in "Motion" |
| m7 | Segmented control | Track radius 8 with the control border; chosen segment radius 6, surface fill, card shadow, Medium and a check |
| m8 | Slider has no value | Slider + value field everywhere; "Solid" / "Clear" end labels |
| m9 | Appearance preview | Three real rows and the real action row |
| m10 | Update and health signs | Info icon for "nothing published" and "checks are off"; the button is aligned to the text column; "Open the release page" is secondary |
| m11 | Error in Exclude apps | Shown under an invalid sample with a danger stroke and a status line ("Not a valid pattern: missing }"); "Add by name" is a labelled row |
| m12 | About | Stats are a two-column definition list; "Your privacy" and "Beyond a classic clipboard manager" are disclosures (opened beside the window); one update dot, on About |
| m13 | Tray menu | A "Pinned" header above pinned rows; paused reads "Resume saving" with no tick; radius and row height come from the system |
| m14 | Secrets list | Rows show "last used"; no one-section header; the note names its subject |
| m15 | "Show as" and the `{}` button | A labelled "Format" button, unavailable for plain text; template chips have no stroke |
| m16 | Metadata column | Label column 104 pt, gap 12, in both languages |
| m17 | Layer hygiene | Applied in part. Every frame has a name: its role where one is given, otherwise Row, Column or Box (no "Frame N"). Raw hex remains only on system chrome (traffic lights, the systems' own tray bars and their icons), app-icon placeholders and sample swatches |
| m18 | Narrow window | The filter button is a funnel with the filter name and its count; the counts no longer live in the bar, so nothing is dropped |

## Screen index

### 00 Design system

| Frame | What it shows |
|---|---|
| [`00-01-colour-tokens`](png/00-design-system/00-01-colour-tokens.png) | All colour tokens in the six themes |
| [`00-02-type-space-radius`](png/00-design-system/00-02-type-space-radius.png) | Five type steps with line heights and where each is used, spacing, radii, heights, elevation, font fallbacks |
| [`00-03-components`](png/00-design-system/00-03-components.png) | Components in light and dark, with their states (default, hover, pressed / selected, focus, disabled): buttons, fields, choices, badges, keycaps, status lines, sidebar items, rows, banners, menu, toasts, dialog |
| [`00-04-icons`](png/00-design-system/00-04-icons.png) | The line-icon set |
| [`00-05-accents`](png/00-design-system/00-05-accents.png) | The seven accents in Light and Dark, with their values and contrast (the NEW and `py` badges are the real badge) |
| [`00-06-motion`](png/00-design-system/00-06-motion.png) | Motion tokens and what moves |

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
| [`01-08-history-no-match`](png/01-history/01-08-history-no-match.png) | Search with no match: one centred message; the other wordings beside the window |
| [`01-09-history-empty`](png/01-history/01-09-history-empty.png) | Nothing copied yet |
| [`01-10-history-paused`](png/01-history/01-10-history-paused.png) | Saving paused: switch off, banner with Resume, status line |
| [`01-11-history-paste-blocked`](png/01-history/01-11-history-paste-blocked.png) | Pasting blocked by macOS: one-line banner with "Fix…"; the opened banner (steps, both buttons) beside the window |
| [`01-12-history-shortcut-overlay`](png/01-history/01-12-history-shortcut-overlay.png) | Shortcut badges, digit keycaps and the strip (an overlay) while ⌘ / Ctrl is held |
| [`01-13-history-keyboard-focus`](png/01-history/01-13-history-keyboard-focus.png) | Keyboard focus ring on a filter and on a row |
| [`01-14-history-narrow-760x480`](png/01-history/01-14-history-narrow-760x480.png) | Narrow window 760×480: icon rail, filter button |
| [`01-15-history-pt`](png/01-history/01-15-history-pt.png) | History in Portuguese |
| [`01-16-history-narrow-pt`](png/01-history/01-16-history-narrow-pt.png) | Narrow window in Portuguese |
| [`01-17-history-loading`](png/01-history/01-17-history-loading.png) | History loading: skeleton rows |
| [`01-18-history-error`](png/01-history/01-18-history-error.png) | "Couldn't open the history" with Try again |

### 02 Snippets

| Frame | What it shows |
|---|---|
| [`02-01-snippets-text`](png/02-snippets/02-01-snippets-text.png) | Snippets: folder, list, editor |
| [`02-02-snippets-code-description`](png/02-snippets/02-02-snippets-code-description.png) | A code snippet with a description |
| [`02-03-snippets-all-search`](png/02-snippets/02-03-snippets-all-search.png) | All snippets, searching every folder |
| [`02-04-snippets-empty`](png/02-snippets/02-04-snippets-empty.png) | No folders yet (one message); the empty-folder wording beside the window |
| [`02-05-snippets-folder-edit`](png/02-snippets/02-05-snippets-folder-edit.png) | The "Folder" pop-over (··· button): name, recording a shortcut with the already-used error, where it shows, Import, Export, Delete |
| [`02-06-snippets-pt`](png/02-snippets/02-06-snippets-pt.png) | Snippets in Portuguese |
| [`02-07-snippets-delete-folder`](png/02-snippets/02-07-snippets-delete-folder.png) | Delete folder, asked in place inside the pop-over (question, then Cancel + Delete folder) |
| [`02-08-snippets-narrow-760x480`](png/02-snippets/02-08-snippets-narrow-760x480.png) | Snippets in the narrow window: folders as a pop-up button, its menu open with counts and shortcuts |
| [`02-09-snippets-narrow-pt`](png/02-snippets/02-09-snippets-narrow-pt.png) | Narrow Snippets in Portuguese |
| [`02-10-snippets-delete-confirm`](png/02-snippets/02-10-snippets-delete-confirm.png) | Delete snippet, asked in place in the editor |

### 03 Secrets

| Frame | What it shows |
|---|---|
| [`03-01-secrets`](png/03-secrets/03-01-secrets.png) | Secrets: list and one secret |
| [`03-02-secrets-shown`](png/03-secrets/03-02-secrets-shown.png) | Value shown, with the hide countdown |
| [`03-03-secrets-delete-confirm`](png/03-secrets/03-03-secrets-delete-confirm.png) | Delete for good, asked in place |
| [`03-04-secrets-empty`](png/03-secrets/03-04-secrets-empty.png) | No secrets yet |
| [`03-05-secrets-pt`](png/03-secrets/03-05-secrets-pt.png) | Secrets in Portuguese |
| [`03-06-secrets-vault-locked`](png/03-secrets/03-06-secrets-vault-locked.png) | "The system vault is locked" with Unlock… |

### 04 Settings

| Frame | What it shows |
|---|---|
| [`04-01-general`](png/04-settings/04-01-general.png) | Settings → General |
| [`04-02-appearance`](png/04-settings/04-02-appearance.png) | Settings → Appearance: live preview with real rows, one Theme grid of seven, accent; drawn with glow, glass and grid on; reviewer notes and the disabled accent beside the window |
| [`04-03-popup`](png/04-settings/04-03-popup.png) | Settings → Pop-up |
| [`04-04-menu-bar`](png/04-settings/04-04-menu-bar.png) | Settings → Menu bar (Tray menu on Windows and Linux) |
| [`04-05-types`](png/04-settings/04-05-types.png) | Settings → Types |
| [`04-06-exclude-apps`](png/04-settings/04-06-exclude-apps.png) | Settings → Exclude apps |
| [`04-07-shortcuts`](png/04-settings/04-07-shortcuts.png) | Settings → Shortcuts, with the full keyboard list |
| [`04-08-privacy`](png/04-settings/04-08-privacy.png) | Settings → Privacy & secrets; "How ClipCraft spots sensitive text" is a disclosure, opened beside the window |
| [`04-09-advanced`](png/04-settings/04-09-advanced.png) | Settings → Advanced |
| [`04-10-about`](png/04-settings/04-10-about.png) | Settings → About, an update available |
| [`04-11-about-update-states`](png/04-settings/04-11-about-update-states.png) | About: every update state, and the paste-permission warning |
| [`04-12-general-pt`](png/04-settings/04-12-general-pt.png) | General in Portuguese |
| [`04-13-settings-narrow`](png/04-settings/04-13-settings-narrow.png) | Settings in the narrow window |

### 05 Quick pop-up

| Frame | What it shows |
|---|---|
| [`05-01-popup-preview`](png/05-pop-up/05-01-popup-preview.png) | Pop-up with the preview panel (Paste and Copy only in it), one header row, one footer bar, whole rows |
| [`05-02-popup-compact`](png/05-pop-up/05-02-popup-compact.png) | Pop-up without the preview panel; the focus has moved to the list, so the search field shows no ring |
| [`05-03-popup-snippets-description`](png/05-pop-up/05-03-popup-snippets-description.png) | Pop-up on Snippets with a description beside the list |
| [`05-04-popup-minimal`](png/05-pop-up/05-04-popup-minimal.png) | Pop-up with search field, app icons and footer switched off: the typed text is a filter chip |
| [`05-05-popup-empty-nomatch`](png/05-pop-up/05-05-popup-empty-nomatch.png) | Pop-up: empty history, no match, no snippets |
| [`05-06-popup-shortcuts`](png/05-pop-up/05-06-popup-shortcuts.png) | Pop-up with shortcut badges and the strip (six keys in two columns, "All shortcuts…") |
| [`05-07-popup-pt`](png/05-pop-up/05-07-popup-pt.png) | Pop-up in Portuguese |

### 06 Welcome

| Frame | What it shows |
|---|---|
| [`06-01-welcome`](png/06-welcome/06-01-welcome.png) | Welcome, page 1 of 3: language and the shortcut (a 480 × 400 sheet) |
| [`06-02-welcome-clipy`](png/06-welcome/06-02-welcome-clipy.png) | Welcome, page 3 with the Clipy import open |
| [`06-03-welcome-pt`](png/06-welcome/06-03-welcome-pt.png) | The three welcome pages in Portuguese |
| [`06-04-still-running`](png/06-welcome/06-04-still-running.png) | “ClipCraft is still running” hint |
| [`06-05-welcome-clipy-not-found`](png/06-welcome/06-05-welcome-clipy-not-found.png) | Welcome: Clipy's settings weren't found |
| [`06-06-welcome-clipy-no-match`](png/06-welcome/06-06-welcome-clipy-no-match.png) | Welcome: Clipy's settings file found, but nothing matched |
| [`06-07-welcome-paste-permission`](png/06-welcome/06-07-welcome-paste-permission.png) | Welcome, page 2: paste permission (blocked; allowed beside the window) |
| [`06-08-welcome-privacy`](png/06-welcome/06-08-welcome-privacy.png) | Welcome, page 3: privacy, with the Clipy import closed |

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
| [`07-10-shortcut-by-hand`](png/07-dialogs/07-10-shortcut-by-hand.png) | "Type the shortcut" pop-over (was "By hand"), under the row it edits |
| [`07-11-dialogs-pt`](png/07-dialogs/07-11-dialogs-pt.png) | Clear history? in Portuguese (the tightest dialog) |
| [`07-12-app-picker-loading`](png/07-dialogs/07-12-app-picker-loading.png) | App picker while the list of applications loads |
| [`07-13-button-order-per-system`](png/07-dialogs/07-13-button-order-per-system.png) | Dialog button order and control radius: macOS / GNOME and Windows / KDE |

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
