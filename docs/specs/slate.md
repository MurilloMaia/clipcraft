# Slate: implementation spec

> **Status: built.** Phases 1 to 9 shipped as the 0.6 releases, and the code cites these sections
> (`docs/specs/slate.md §…`). The text is kept as written: where it and the code differ, the code
> wins, and [ARCHITECTURE.md](../../ARCHITECTURE.md#theme-and-design-system) describes the code. The
> final check against the feature inventory is in the archive
> ([slate-audit](../archive/slate-audit-2026-11.md)).

The single source of truth for building the "Slate" interface (milestone **0.6 Slate redesign**).
It turns the approved proposal in [`docs/wireframes/`](../wireframes/README.md) into code changes,
phase by phase. It replaces [`docs/archive/cryo-console-design-2026-11.md`](../archive/cryo-console-design-2026-11.md) ("Cryo Console").

Written against `main` at 5ffdc2f (app version 0.4.4, eframe / egui 0.37). Line numbers below are
from that commit and will drift; the function names will not.

**How to read it.** Sections 1 to 8 say *what* the result is. Section 9 says *in which order* it is
built: nine phases, each a mergeable PR with its own issue. Section 10 lists the owner's open
questions, each with the default this spec uses until the owner says otherwise.

Inputs, in order of authority when they disagree:

1. This spec (it records the decisions taken where the inputs left a choice).
2. [`docs/wireframes/tools/tokens.py`](../wireframes/tools/tokens.py): every colour value. The Rust
   constants must equal it, and a test checks that they do (§7.3).
3. [`docs/wireframes/README.md`](../wireframes/README.md) and its "Changes after critique",
   [`CONTRAST.md`](../wireframes/CONTRAST.md), [`CRITIQUE.md`](../wireframes/CRITIQUE.md).
4. The 104 PNGs in [`docs/wireframes/png/`](../wireframes/png/) and the generator in
   `docs/wireframes/tools/ui.py` (component metrics: `btn_frame`, `row`, `nav_item`, `seg`, …).
5. [`docs/wireframes/FEATURES.md`](../wireframes/FEATURES.md): the checklist of what must still exist.

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Design tokens](#2-design-tokens)
3. [Settings migration](#3-settings-migration)
4. [Components](#4-components)
5. [App shell](#5-app-shell)
6. [Screen by screen](#6-screen-by-screen)
7. [Accessibility and i18n](#7-accessibility-and-i18n)
8. [Testing and verification](#8-testing-and-verification)
9. [Phased plan](#9-phased-plan)
10. [Open questions](#10-open-questions)
11. [As built: where the app differs from this spec](#11-as-built-where-the-app-differs-from-this-spec)

---

## 1. Goals and non-goals

### Goals

- **Every screen, dialog, menu and state looks like its Slate frame**, in the six colour themes
  (Light, Dark, Midnight, Sepia, Forest, High contrast) plus "System", and with the seven accents in
  Light and Dark.
- **Nothing is removed.** [FEATURES.md](../wireframes/FEATURES.md) is the checklist: every row must
  still be reachable at the end (phase 9 audits it line by line). Things that moved behind a menu, a
  pop-over or a disclosure are listed there as "moved" and that is allowed.
- **Behaviour and stored data stay as they are.** Same actions, same shortcuts, same settings with
  the same stored values, same timings, same data files. The only new stored setting is the colour
  theme (§3). New *defaults* apply to new installs only (§3.4, open question Q2).
- **The four app areas share one structure:** a left sidebar (224 pt, a 52 pt icon rail in a
  narrow window), a list column, a 340 pt detail panel, a 32 pt status bar.
- **Accessibility stays at least where 0.4 left it:** every hand-drawn control has a screen-reader
  name, role and state; a visible keyboard focus ring; text 11 pt or larger; click targets 32 pt
  or larger; WCAG AA contrast in every theme and accent, now checked by tests over all of them.
- **Portuguese fits** in every frame, with the glossary of `src/i18n_pt.rs` (#20, #22, #23).
- **Glow, glass panels and the background grid keep working in Light and Dark** (and Midnight,
  Sepia, Forest), as the review required. Only High contrast draws none of them.

### Non-goals

- No custom title bars or client-side window decorations (§5.2). The system draws the frame.
- No new features beyond what the frames show as "(new)": the colour themes, the status-bar
  keyboard button, the loading / error / vault-locked states where the app has that state (Q8).
- No change to the clipboard watcher, storage, secrets vault, update check, tray backend or the
  global-shortcut code, other than the labels they show.
- No pixel-exact copy of the PNGs. The frames were laid out by FigCraft, not egui; the target is
  the same structure, sizes, colours and states, within a few points.
- No variable fonts, no animation library. egui's `animate_*` and the existing `theme::anim`
  helpers are enough.
- The tray menus are drawn by each system (muda / tray-icon). Only their order and labels change.

---

## 2. Design tokens

All values below are in egui points. They live in `src/theme.rs`: colours, palettes and motion at
the top level, sizes in a `theme::tok` submodule. The exact split is the implementer's choice, but
there must be **one** definition of each value, used by both the drawing code and the tests.

### 2.1 Spacing, radii, strokes

| Token | Value | Notes |
|---|---|---|
| `SPACE` | 2, 4, 8, 12, 16, 20, 24, 32 | The only gaps and paddings. Controls pad 8 (buttons 12); panels and the sidebar 12 or 16; the settings pane 24; settings groups 24 apart |
| `R_BAR` | 2 | Selection bar, progress bars |
| `R_BADGE` | 4 | Badges, keycaps, shortcut badges, menu items, checkboxes |
| `R_CONTROL` | 6 on macOS and GNOME, 4 on Windows and KDE | Buttons, fields, selects, rows, sidebar items, tiles. `theme::control_radius()` (§5.2) |
| `R_CARD` | 8 | Menus, toasts, segmented track, content preview, theme cards |
| `R_DIALOG` | 12 | Dialogs, the welcome sheet, pop-overs |
| `R_FULL` | 255 (egui `CornerRadius` is `u8`) | Switch track and knob, radio, dots |
| `HAIRLINE` | 1 physical-pixel-snapped line (`1.0 / pixels_per_point` wide when drawn as a divider) | Pane splits, dividers, toast and menu edges |
| `STROKE_CONTROL` | 1 | `border/control` on fields, selects, secondary and icon buttons, switch-off track, segmented track |
| `STROKE_CHECK_OFF` | 1.5 | Checkbox and radio when off |
| `STROKE_ICON` | 1.5 (1.75 for the check inside a checkbox) | Line icons (`src/icons.rs`) |
| `FOCUS_RING_W` | 2 | Outside the control, at the control's radius + 2 (§7.1). Replaces today's 1.5 inside |
| `BANNER_BAR` | 3 | The left state bar of a banner |

### 2.2 Type scale

Interface font: **Inter** Regular, Medium and Semi Bold, bundled (decision in Q1), then the symbol
subsets that ship today (`src/fonts.rs`). Monospace: egui's Hack, then the symbol subsets.

Inter is built into the app on **every** system, macOS included (the symbol subsets stay Linux and
Windows only). Like DejaVu and Noto, it ships with: its licence as `assets/fonts/LICENSE-Inter.txt`
(SIL Open Font License 1.1, with Inter's copyright line); an entry in the README's "Bundled fonts"
section (file names, "Inter, by The Inter Project Authors", OFL 1.1, link to the licence file),
whose opening sentence is reworded because Inter is not Linux / Windows only; and a reproducible
subset step (extend `scripts/make-symbol-fonts.sh` or add a sibling script) that records the source
version and the kept Unicode ranges. Copy the licence text exactly as Inter publishes it, and check
it for a Reserved Font Name before naming the subset files.

| Step | Size / line height | Weights | Used for |
|---|---|---|---|
| `Title` | 20 / 28 | Semi Bold | Settings page title, welcome page title |
| `Heading` | 15 / 20 | Semi Bold | Settings group titles, detail-panel title, dialog titles, empty-state titles |
| `Body` | 13 / 18 | Regular, Medium | All prose, row titles, sidebar items, buttons (Medium), menu items, field text |
| `Label` | 12 / 16 | Regular, Medium | Field labels, helper text (in `text/secondary`), menu shortcuts |
| `Caption` | 11 / 14 | Regular, Medium | Times, counts, units, keycaps, shortcut badges, section headers (Medium) |
| `Mono` | 12 / 18 | Regular | Code, colour codes, shown secrets, `{date}` templates, regex fields. Never prose |

- Nothing is drawn under 11 pt. A unit test asserts every step is ≥ 11.
- egui picks weights by family name: register `FontFamily::Name("inter-medium")` and
  `FontFamily::Name("inter-semibold")` and expose `theme::font(Step, Weight) -> FontId`.
  `RichText::strong()` must no longer be used for weight (it only changes colour in egui).
- Row titles never change weight on selection (critique m2).

### 2.3 Sizes

| Token | Value |
|---|---|
| `CONTROL_H` | 32 (buttons, icon buttons, fields, selects, number fields, segmented control, status-bar button). Replaces `FIELD_H` and every 26 / 30 / 34 height in use today |
| `ROW_H` | 40 in the window and the pop-up; × density: Compact 32, Comfortable 40, Spacious 48 (`density_factor` keeps 0.8 / 1.0 / 1.2) |
| `ROW_GAP` | 2 (unchanged; `app::ROW_GAP`) |
| `SIDEBAR_ITEM_H` | 32; 44 for a snippet folder with its shortcut on a second line |
| `SECTION_HEADER_H` | 24 |
| `STATUS_H` | 32 (today 26) |
| `TOAST_H` | 36 |
| `BANNER_H` | 40 (one line) |
| `BADGE_H` / `KEYCAP_H` / `HINT_H` | 20 / 20 / 16 |
| `TILE` | 24 (kind tile, thumbnail, swatch); app-icon overlay 12 |
| `SWITCH` | 36 × 20, knob 14 (on) / 12 (off), in a 32 pt high target |
| `CHECK` | 18 × 18, in a 32 pt high target |
| `SIDEBAR_W` / `RAIL_W` | 224 / 52 |
| `DETAIL_W` | 340 (300 in the narrow layout); resizable as today (Q9) |
| `POPUP_LIST_W` | 380, plus the same 340 detail panel |
| `DIALOG_W` | 400 (confirm), 480 (form, picker, welcome) |
| `POPOVER_W` | 320 (Folder pop-over), 432 ("Type the shortcut") |
| `SETTINGS_COL` / `SETTINGS_LABEL` | 600 / 200 |
| `META_LABEL` | 104 (detail-panel definition list), gap 12 |
| Row slots | selection bar 3 × 16, index 20, tile 24, pin 12, time 44 |
| `RAIL_BREAKPOINT` | 860 (§5.3; the README said "about 820", see Q6) |

### 2.4 Elevation and motion

| Token | Value |
|---|---|
| `ELEV_WINDOW` | offset (0, 16), blur 40, colour `shadow/color` (not drawn by the app: the system shadows the window) |
| `ELEV_POPOVER` | offset (0, 8), blur 24, colour `shadow/color`. Menus, toasts, dialogs, pop-overs |
| `ELEV_CARD` | offset (0, 1), blur 2, colour `shadow/color`. The chosen segment, theme cards |
| `MOTION_FAST` | 0.09 s: hover and press cross-fades, selection fade, detail content cross-fade, shortcut badges |
| `MOTION_BASE` | 0.14 s: sidebar group opening, banner and in-place confirm height, toast in |
| `MOTION_SLOW` | 0.22 s: rail collapse (labels fade in the first 0.09 s) |
| Easing | `cubic-bezier(0.2, 0, 0, 1)` for enter and move; linear for the countdown bar |

Reduce motion (unchanged setting): every duration 0 except opacity fades at `MOTION_FAST`; the grid
stands still; the countdown bar steps once a second. `theme::anim` / `follow` / `time` keep their
role; they gain the opacity exception. The sliding tab pill and the sheen sweep of today's primary
button are removed (no slides, critique M20).

### 2.5 Colours: the six themes

Every colour token is a field of `theme::Pal` (§2.7). Values are exactly those of
`docs/wireframes/tools/tokens.py` (`T`), copied here for reference.

| Token | `Pal` field | Light | Dark | Midnight | Sepia | Forest | High contrast |
|---|---|---|---|---|---|---|---|
| `bg/window` | `window` | `#F6F7F9` | `#16181D` | `#0B1020` | `#F4ECDD` | `#101A16` | `#000000` |
| `bg/sidebar` | `sidebar` | `#ECEEF2` | `#111317` | `#070A12` | `#EADFCB` | `#0B1310` | `#000000` |
| `bg/surface` | `surface` | `#FFFFFF` | `#1E2128` | `#121A30` | `#FBF6EA` | `#17241E` | `#0A0A0A` |
| `bg/raised` | `raised` | `#FFFFFF` | `#262A33` | `#1A2440` | `#FFFBF2` | `#1E2F27` | `#141414` |
| `bg/hover` | `hover` | `#E4E7EC` | `#2A2E38` | `#1C2747` | `#E6DAC3` | `#1F2F26` | `#262626` |
| `bg/selected` | `selected` | `#DCE8FB` | `#293346` | `#10334B` | `#E8D09B` | `#173A2C` | `#00306B` |
| `border/subtle` | `border_subtle` | `#DADEE5` | `#2D323C` | `#223052` | `#D9CBB0` | `#263A30` | `#5C5C5C` |
| `border/control` | `border_control` | `#737C8B` | `#7C8698` | `#6C82B5` | `#786A4F` | `#7A9C8B` | `#FFFFFF` |
| `text/primary` | `text_primary` | `#14181F` | `#F1F3F7` | `#EAF2FF` | `#2B2317` | `#ECF5EF` | `#FFFFFF` |
| `text/secondary` | `text_secondary` | `#414956` | `#C2C8D2` | `#B4C0DC` | `#4D4232` | `#BFD0C6` | `#F0F0F0` |
| `text/tertiary` | `text_tertiary` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5A4E3B` | `#9DB3A7` | `#D6D6D6` |
| `accent/fill` | `accent_fill` | `#1F5FD0` | `#7DB0FF` | `#56BFD8` | `#9A4B12` | `#5FD9A3` | `#FFD60A` |
| `accent/on-fill` | `accent_on_fill` | `#FFFFFF` | `#0B1626` | `#04121C` | `#FFFFFF` | `#06231A` | `#000000` |
| `accent/text` | `accent_text` | `#1B55BD` | `#8CBBFF` | `#7AD7EC` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `focus/ring` | `focus_ring` | `#1F5FD0` | `#8CBBFF` | `#7AD7EC` | `#8A4210` | `#6FE0AE` | `#FFD60A` |
| `kind/pinned` | `pinned` | `#7D5200` | `#F2BE5C` | `#FFC24A` | `#734D00` | `#F2C45C` | `#FFC83D` |
| `kind/pinned-bg` | `pinned_bg` | `#FBF0D9` | `#3A2F14` | `#3A2D10` | `#F6EBCF` | `#3A3415` | `#3D2E00` |
| `kind/temporary` | `temporary` | `#9A430A` | `#FF9D5C` | `#FF9A57` | `#873A0A` | `#FFA366` | `#FFA057` |
| `kind/temporary-bg` | `temporary_bg` | `#FCE9DC` | `#40281A` | `#3F2414` | `#F6DCC6` | `#3D2A1B` | `#401E00` |
| `kind/secret` | `secret` | `#5B3FD6` | `#B7A4FF` | `#B59CFF` | `#6B3F5A` | `#C0AEFF` | `#C9B8FF` |
| `kind/secret-bg` | `secret_bg` | `#ECE8FC` | `#2B2550` | `#261F52` | `#ECDCD8` | `#2A2C4A` | `#1F1250` |
| `state/danger` | `danger` | `#B4233C` | `#FF8093` | `#FF7A90` | `#9C2136` | `#FF8A8A` | `#FF8A9A` |
| `state/danger-bg` | `danger_bg` | `#FBE6EA` | `#45202A` | `#451C28` | `#F5D9D6` | `#44221F` | `#4A0012` |
| `state/danger-fill` | `danger_fill` | `#B4233C` | `#FF6B6B` | `#FF6B6B` | `#9C2136` | `#FF6B6B` | `#FF8A9A` |
| `state/on-danger` | `on_danger` | `#FFFFFF` | `#2A0A10` | `#2A0A10` | `#FFFFFF` | `#2A0A0A` | `#000000` |
| `state/success` | `success` | `#0B6E45` | `#5FD9A3` | `#3DF5A0` | `#275C27` | `#7BE0A0` | `#5CF0A8` |
| `state/success-bg` | `success_bg` | `#DFF3EA` | `#17382B` | `#0E3A2A` | `#DCE8CC` | `#1A3C2A` | `#003D22` |
| `code/keyword` | `code_keyword` | `#8A2DA8` | `#D69CFF` | `#C9A2FF` | `#8A2D8A` | `#D6A8FF` | `#E0B0FF` |
| `code/string` | `code_string` | `#0B6E45` | `#7BD8A8` | `#5BEFB0` | `#275C27` | `#9BE0A0` | `#7DF0B0` |
| `code/number` | `code_number` | `#9A430A` | `#FFAE78` | `#FFB070` | `#873A0A` | `#FFB680` | `#FFB070` |
| `code/comment` | `code_comment` | `#566070` | `#9DA6B5` | `#93A1C2` | `#5A4E3B` | `#9DB3A7` | `#D6D6D6` |
| `overlay/scrim` | `scrim` | `#14181F66` | `#00000099` | `#00000099` | `#2B231766` | `#00000099` | `#000000B3` |
| `shadow/color` | `shadow` | `#14181F2E` | `#00000073` | `#00000080` | `#2B23172E` | `#00000073` | `#00000000` |
| `fx/glow` | `fx_glow` | `#1F5FD047` | `#7DB0FF73` | `#56BFD873` | `#9A4B1247` | `#5FD9A373` | `#00000000` |
| `fx/grid` | `fx_grid` | `#14181F0A` | `#FFFFFF0A` | `#FFFFFF0A` | `#2B23170A` | `#FFFFFF0A` | `#00000000` |
| `fx/grid-major` | `fx_grid_major` | `#14181F17` | `#FFFFFF17` | `#FFFFFF17` | `#2B231717` | `#FFFFFF17` | `#00000000` |
| `fx/glass-sidebar` | `fx_glass_sidebar` | `#ECEEF2EB` | `#111317E1` | `#070A12E1` | `#EADFCBEB` | `#0B1310E1` | `#000000FF` |
| `fx/glass-surface` | `fx_glass_surface` | `#FFFFFFEB` | `#1E2128E1` | `#121A30E1` | `#FBF6EAEB` | `#17241EE1` | `#0A0A0AFF` |

`desktop` in `tokens.py` is the frames' backdrop only; it is not part of the app.

Hex with alpha is `#RRGGBBAA` (unmultiplied). In Rust write them with
`Color32::from_rgba_unmultiplied` (a `const fn hexa(u32)` beside today's `hex`), never as
premultiplied literals.

Base of each theme (for egui's `Theme`, the native title bar and the "System" card): Light and Sepia
are light; Dark, Midnight, Forest and High contrast are dark.

### 2.6 Colours: the seven accents (Light and Dark only)

The accents apply to the **Default colour theme** (the Light and Dark cards, and System). Midnight,
Sepia, Forest and High contrast bring their own accent; the accent picker is disabled there with the
caption "This theme has its own accent." and the stored accent is kept untouched (Q4).

Values exactly as `ACCENTS` in `tokens.py`:

| Accent | Mode | `accent_fill` | `accent_on_fill` | `accent_text` | `selected` |
|---|---|---|---|---|---|
| Coral | Light | `#B83F2F` | `#FFFFFF` | `#AE3A2E` | `#F8E4E0` |
| Coral | Dark | `#F08070` | `#2A1410` | `#FF9A8D` | `#4A2926` |
| Cyan | Light | `#006BA1` | `#FFFFFF` | `#006091` | `#DBEAF2` |
| Cyan | Dark | `#22E4FF` | `#041B1F` | `#3DE7FF` | `#183941` |
| Blue | Light | `#1F5FD0` | `#FFFFFF` | `#1B55BD` | `#DCE8FB` |
| Blue | Dark | `#7DB0FF` | `#0B1626` | `#8CBBFF` | `#293346` |
| Violet | Light | `#6247EB` | `#FFFFFF` | `#5840D4` | `#E9E5FC` |
| Violet | Dark | `#B59CFF` | `#16131F` | `#BEA8FF` | `#333046` |
| Emerald | Light | `#0B7449` | `#FFFFFF` | `#0A6842` | `#DDECE6` |
| Emerald | Dark | `#3DF5A0` | `#071D13` | `#54F6AB` | `#1B372F` |
| Amber | Light | `#8B5B00` | `#FFFFFF` | `#7D5200` | `#EFE8DB` |
| Amber | Dark | `#FFC24A` | `#1F1709` | `#FFC960` | `#3B3324` |
| Rose | Light | `#BF285D` | `#FFFFFF` | `#AC2454` | `#F6E1E8` |
| Rose | Dark | `#FF7AA8` | `#1F0F14` | `#FF8AB2` | `#452C39` |

Derived rules (as `accent_value()` in `tokens.py`):

- `focus_ring` = `accent_fill` in Light, `accent_text` in Dark.
- `fx_glow` with an accent = the accent's `accent_fill` at the theme's `fx/glow` alpha
  (Light `0x47`, Dark `0x73`).
- Every other token comes from the Light or Dark column of §2.5.
- Blue is Slate's base blue. Its Light and Dark sets are identical to the Light and Dark theme
  columns, so "Light + Blue" equals the Light theme exactly. Today's Blue (`#2E59E5` / `#6E9BFF`)
  is replaced. Coral is the new-install default and matches the illustrated clipboard icon;
  Cyan, Violet, Emerald, Amber and Rose keep today's fills.
- `Accent::colors()` (two colours, "bright / deep") is replaced by
  `Accent::tokens(dark: bool) -> AccentTokens { fill, on_fill, text, selected }`. There is no
  "deep" colour any more: no gradients.

### 2.7 How the tokens map into `src/theme.rs`

**What goes.** The two `Pal` constants `DARK` and `LIGHT` with Cryo values, `backdrop_colors`
(the indigo gradient), the aurora glows in `background()`, `gradient_rrect` buttons, the sheen,
`glass_card`, `SELECTED_TINT` / `PRESSED_TINT` / `selected_row_fills` (selection is now an opaque
`selected` fill), `list_hover_fill` / `egui_hover_fill` alpha tints (hover is the opaque `hover`
token), `chip_text` / `CHIP_TINT`, `readable_on` (no longer needed once every pair is tested).

**What comes.**

```rust
/// Settings → Appearance → Theme, beside `store::ThemeChoice` (System / Light / Dark).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
pub enum ColorTheme { #[default] Default, Midnight, Sepia, Forest, HighContrast }

impl ColorTheme {
    /// None: follows ThemeChoice (System / Light / Dark). Some(dark): fixed base.
    pub fn base_dark(self) -> Option<bool>;   // Midnight, Forest, HighContrast: Some(true); Sepia: Some(false)
    pub fn own_accent(self) -> bool;          // true for all but Default
    pub fn draws_effects(self) -> bool;       // false for HighContrast only
}

/// The look handed to the drawing code once per frame (today's `Prefs`, extended).
pub struct Prefs {
    pub color: ColorTheme,
    pub accent: Accent,
    pub glow: f32,       // 0, 0.6, 1.0, 1.5 as today
    pub glass: f32,      // 0..=1 as today
    pub backdrop: Backdrop,
    pub density: Density,
}

pub struct Pal { pub dark: bool, pub theme: ColorTheme, /* one field per token of §2.5 */, pub glow: f32 }

const LIGHT: Pal; const DARK: Pal; const MIDNIGHT: Pal; const SEPIA: Pal; const FOREST: Pal; const HIGH_CONTRAST: Pal;

/// The one function that builds a palette. Everything (drawing, egui style, tests) calls it.
pub fn palette_for(dark: bool, p: &Prefs) -> Pal;
```

`palette_for` rules:

1. `p.color == Default`: start from `LIGHT` or `DARK` (by `dark`), overwrite `accent_fill`,
   `accent_on_fill`, `accent_text`, `selected`, `focus_ring` and `fx_glow` from
   `p.accent.tokens(dark)` (§2.6).
2. Any other colour theme: return its constant; `dark` and `p.accent` are ignored (the theme's
   base is fixed and `Pal.dark` = its base).
3. Effects: `pal.glow = p.glow` scales `fx_glow`'s alpha (clamped to 255); High contrast's effect
   tokens are fully transparent or opaque, so it draws nothing whatever the settings say.

Derived helpers (all in `theme.rs`, all used by both the drawing code and the tests):

| Helper | Returns |
|---|---|
| `glow_color(pal)` | `fx_glow` with its alpha × `pal.glow` (0 when the theme draws no effects) |
| `glass_fill(pal, panel: Panel, glass: f32)` | `Panel::Sidebar` → `sidebar`, `Panel::Surface` → `surface`, with alpha lerped from 255 (glass 0, "Solid") to the token's alpha in `fx_glass_*` (glass 1, "Clear"). Replaces `panel_fill_ctx` |
| `grid_line(pal, major)` | `fx_grid` / `fx_grid_major`. Replaces `grid_alpha` / today's `grid_line(dark, major)` |
| `control_radius()` | §5.2 |

`background(ui, rect)`: fills `window`, then (unless Backdrop::Plain or the theme draws no
effects) the 1-pt grid every 32 pt with every fourth line major, pixel-snapped as today, drifting 4
pt/s when Backdrop::Animated and motion is not reduced (same 250 ms repaint rule as today).

**egui's own style** (`views::setup_style`, moves to `theme::apply_style` in phase 1): egui has
two style slots, Dark and Light. Fill the slot of the active theme's base with `palette_for` of the
current prefs, and the other slot with the Default theme's palette for that base. Map:
`panel_fill` = `window`, `window_fill` = `raised` (menus, tooltips), `faint_bg_color` = `surface`,
`extreme_bg_color` = `surface` (text edits), `window_stroke` = `border_subtle`, `hyperlink_color` =
`accent_text`, `weak_text_color` = `text_tertiary`, `selection.bg_fill` = `selected`,
`text_cursor` = `accent_fill`, widgets: `inactive.bg_stroke` = `border_control`,
`hovered.weak_bg_fill` = `hover`, `active.bg_stroke` = `focus_ring`, `noninteractive.fg_stroke` =
`text_secondary`; corner radii from `control_radius()` (widgets), `R_CARD` (menus), `R_DIALOG`
(windows); `menu_margin` 4; shadows `ELEV_POPOVER` in `shadow` colour. Restyle when (colour theme,
accent, base) changes: `app.applied_accent` becomes `applied_look: Option<(ColorTheme, Accent)>`.

**Transition aliases (phase 1 to phase 9).** So that phase 1 can land without touching every
screen, `Pal` keeps today's field names as plain fields filled from the new tokens, with a doc
comment "legacy alias, removed in phase 9" (no `#[deprecated]`: it would add warnings):

| Legacy field | Filled from |
|---|---|
| `bg0` | `window` |
| `bg1` | `surface` |
| `bg2` | `raised` |
| `hair` | `border_subtle` |
| `hair_strong` | `border_control` |
| `strong` | `text_primary` |
| `text` | `text_secondary` |
| `weak` | `text_tertiary` |
| `primary`, `primary_deep` | `accent_fill` |
| `on_primary` | `accent_on_fill` |
| `secret_text` | `secret` |
| `temp` | `temporary` |

`pinned`, `secret`, `danger` and `success` keep their names with the Slate values. The constants
`app::PRIVATE`, `app::PIN`, `app::SECRET` (hard-coded Cryo colours) are replaced by palette fields
in the phase that owns their screen; phase 9 deletes the aliases and fails the build if any is left.

### 2.8 The existing Appearance options

| Option (stored field) | In Slate | Notes |
|---|---|---|
| Theme (`theme`: System / Light / Dark) + **new** colour theme (`color_theme`) | One **Theme grid of seven cards**: System, Light, Dark, Midnight, Sepia, Forest, High contrast (§3.2) | Each card is a mini preview drawn with that theme's own palette, not the active one (README "hard" #10) |
| Accent colour (`accent`) | Six swatches, Light and Dark only | Disabled with a caption for the four optional themes; stored value kept |
| Glow (`glow`: 0 / 0.6 / 1.0 / 1.5) | Segmented: Off, Soft, Normal, Strong | Draws a soft light in `glow_color` *outside* the selection bar of the current row and sidebar item, the primary button and the focus ring. Never behind text. Works in Light, Dark, Midnight, Sepia, Forest |
| Glass panels (`glass`: 0..1) | Slider **plus a value field** (%), end labels "Solid" and "Clear" (critique m8) | Sidebar, detail panel and settings pane use `glass_fill`; selected and hovered rows stay opaque |
| Background (`backdrop`: Animated / Still / Plain) | Segmented: Moving grid, Still grid, Plain | The grid only; the gradient and aurora glows of Cryo are gone |
| Density (`density`) | Segmented: Compact, Comfortable, Spacious | Row 32 / 40 / 48, sidebar items stay 32 |
| Interface size (`ui_scale`: 0.9 / 1.0 / 1.15 / 1.3) | Segmented: Small, Normal, Large, Larger | Unchanged: egui zoom factor and `min_inner_size` |
| Icons (`emoji_icons`) | Segmented: Line icons, Emoji | Emoji set unchanged |
| Tab icons (`tab_icons`) | Checkbox "Icons in the sidebar" | Off hides the icons of the *wide* sidebar's items; the rail always shows icons (it has nothing else) |
| Text (`mono_previews`) | Checkbox, unchanged wording | Applies to plain-text previews only; code is always mono, prose UI never |
| Motion (`reduce_motion`) | Checkbox, unchanged | Semantics as §2.4 |
| Language (`language`) | Segmented: Match system ("Automático (sistema)" in pt), English, Português | |

In **High contrast** the Glow, Glass panels and Background rows are disabled with the caption
"High contrast draws no effects." (new string) and keep their stored values.

---

## 3. Settings migration

### 3.1 What changes in `settings.json`

One new field, nothing renamed or removed:

| Field | Type | Default | Old files |
|---|---|---|---|
| `color_theme` | `theme::ColorTheme` (`"Default"`, `"Midnight"`, `"Sepia"`, `"Forest"`, `"HighContrast"`) | `Default` | Missing → `Default`, so every old file shows exactly the theme it had (System, Light or Dark card) |

Everything else (`theme`, `accent`, `glow`, `glass`, `backdrop`, `density`, `ui_scale`,
`emoji_icons`, `tab_icons`, `mono_previews`, `reduce_motion`, `language`, `shortcut_badges`,
`shortcut_card`) keeps its type, values and meaning. `settings_rev` is **not** bumped: no stored
value is rewritten.

### 3.2 The Theme grid ↔ stored fields

A UI-only enum `ThemeCard { System, Light, Dark, Midnight, Sepia, Forest, HighContrast }` with
`ThemeCard::of(theme, color_theme)` and `ThemeCard::apply(self, &mut Settings)`:

| Card | Writes `theme` | Writes `color_theme` |
|---|---|---|
| System | `System` | `Default` |
| Light | `Light` | `Default` |
| Dark | `Dark` | `Default` |
| Midnight | `Dark` | `Midnight` |
| Sepia | `Light` | `Sepia` |
| Forest | `Dark` | `Forest` |
| High contrast | `Dark` | `HighContrast` |

Reading: if `color_theme != Default` the card is that theme, whatever `theme` says; otherwise the
card is `theme`. Writing the base into `theme` for the optional themes keeps a downgrade sensible:
an older ClipCraft ignores the unknown `color_theme` field (serde ignores unknown fields; `Settings`
has no `deny_unknown_fields`) and shows the matching Light or Dark look instead of resetting.

The effective egui theme (`app.rs`, today's `applied_theme` block in `logic()`): `ColorTheme::
base_dark()` when `Some`, otherwise `ThemeChoice` as today. `applied_theme` becomes
`Option<(ThemeChoice, ColorTheme)>`; the factory reset (`onboarding.rs` `factory_reset`) keeps
clearing it.

### 3.3 Forward safety

`Store::load` drops the **whole** `settings.json` back to defaults when any field fails to
deserialise (`if let Ok(v) = serde_json::from_slice::<Settings>`). A future colour theme
(say `"Ocean"`) read by 0.6 must not do that. `color_theme` uses a lenient deserializer
(`#[serde(deserialize_with = "lenient_color_theme")]`) that maps any unknown string or wrong type
to `Default`. (The same fragility exists for the other enums; fixing them is out of scope, note it
in the PR.)

### 3.4 Defaults for new installs

`Settings::default()` (used for new installs, factory reset of settings, and fields missing from
very old files) changes as below. Existing files keep their stored values (Q2, Q3).

| Field | Today | Slate default |
|---|---|---|
| `accent` | Cyan | Coral |
| `glow` | 1.0 (Normal) | 0.0 (Off) |
| `glass` | 0.5 | 0.0 (Solid) |
| `backdrop` | Animated | Plain |
| `mono_previews` | true | false |
| `color_theme` | — | Default |

`Settings::first_install()` keeps reading the system's reduce-motion setting. Every other default
stays as it is, in particular the owner's earlier decisions: `check_updates` on, `confirm_clear` on
(clearing asks), `auto_paste` on with the paste-permission help.

These defaults reach only files that lack the field. Every `settings.json` written by any release
holds all of these fields (they exist since 0.1.0, and `Store::save` writes the whole struct), so
existing users keep their accent, glow, glass, background and preview font; test 6 below proves it.

### 3.5 Tests (phase 1)

In `settings_ui.rs` tests (beside `old_settings_file_loads_with_every_choice_kept`) or `store.rs`:

1. `old_settings_load_with_the_default_color_theme`: `OLD_SETTINGS` loads, `color_theme ==
   Default`, `ThemeCard::of` gives System; re-saving writes every old field unchanged (the existing
   round-trip assertion) plus `color_theme`.
2. `theme_cards_round_trip`: for each card, `apply` then `of` gives the same card; JSON round trip.
3. `optional_theme_wins_over_an_inconsistent_base`: `{"theme":"Light","color_theme":"Midnight"}` →
   card Midnight, `palette_for(..).dark == true`, effective egui theme Dark.
4. `unknown_color_theme_keeps_the_other_settings`: `"color_theme":"Ocean"` and
   `"color_theme":5` → the rest of the file (e.g. `max_history: 300`) is kept, `color_theme ==
   Default`.
5. `older_builds_can_read_a_new_file`: a 0.6 file deserialises into a copy of the 0.4.4 `Settings`
   shape (test-only struct or `serde_json::Value` with `color_theme` removed) without error, and
   its `theme` is the card's base.
6. `new_install_defaults`: `Settings::default()` has the §3.4 values; an old file with `"accent":
   "Cyan","glow":1.0,"glass":0.5,"backdrop":"Animated"` keeps them.
7. The screenshot hook `CLIPCRAFT_THEME` maps each value of §8.2 to the right card.

---

## 4. Components

One function per component, named by role, in a new module **`src/widgets.rs`** (keeps `theme.rs`
for tokens, palettes, motion and accessibility helpers, and lets later phases work in parallel).
Every component:

- takes its text in English and translates it (`crate::i18n::t`), so the i18n scanner sees the
  literal: add each new function name to the translating-helper list in `src/i18n_check.rs`;
- reports name, role and state through `theme::accessible` (or `.named()` for icon-only buttons);
- draws the focus ring through `theme::focus_ring` (§7.1);
- allocates at least `CONTROL_H` (32) of height for anything clickable, except list rows at
  Compact density (32 anyway) and the 24 pt clear button inside a field (its 32 pt field is the
  target);
- in High contrast draws a 1 pt `border_control` edge even where other themes have none (primary
  and danger-fill buttons, badges, keycaps, toasts, selected rows, chosen segment), and no shadows;
- uses only §2 tokens. A unit test greps `src/widgets.rs` for `Color32::from_rgb` / `hex(` and
  fails if any raw colour appears there.

States (from `00-03-components` and `ui.py`): **Default, Hover, Pressed** (whole control at 0.8
opacity), **Focus** (ring), **Disabled** (0.45 opacity, no hover, `WidgetInfo` enabled = false).
Hover and press fade over `MOTION_FAST`.

### 4.1 Buttons

| Kind | Fill | Stroke | Text / icon | Hover | Used for |
|---|---|---|---|---|---|
| Primary | `accent_fill` | none | `accent_on_fill` | `accent_fill` with `accent_on_fill` at 10 % over it; glow outside when Glow is on | The **one** filled button of a window or dialog: Paste (or Copy when pasting isn't automatic), a dialog's confirm |
| Secondary | `surface` | `border_control` 1 | `text_primary` | `hover` | Copy only, New snippet, New secret, Resume, Ask for permission, Open the release page, Cancel |
| Ghost | none | none | `text_primary` | `hover` | Menu-like buttons in bars (pop-up footer, status bar) |
| Danger (outline) | `surface` | `danger` 1 | `danger` | `danger_bg` | "Clear everything" beside a danger-fill confirm |
| Danger fill | `danger_fill` | none | `on_danger` | `on_danger` at 10 % over it | Every destructive confirm: Delete secret, Delete folder, Delete snippet, Keep pinned, clear the rest, Restore |

Geometry: height 32, padding 12 left and right, gap 8 between a 16 pt icon and the label, radius
`control_radius()`, label `Body` Medium. Optional trailing chevron 16. Width = content (never
stretched unless the caller asks).

| New helper | Replaces |
|---|---|
| `widgets::button(ui, Kind, text) -> Response` and `button_icon(ui, Kind, Option<Icon>, text)` | `theme::primary_button`, `tinted_button`, `tinted_icon` (violet "Save to Secrets" becomes Secondary), `ghost_button`, `ghost_icon` with text |
| `widgets::icon_button(ui, Icon, name) -> Response` (32 × 32, Secondary look with the icon in `text_secondary`; `on` variant: `selected` fill + `accent_text` icon) | `ghost_icon(ui, Some(icon), "", danger)` + `.named()`, `app::row_icon_button` |
| `widgets::text_button(ui, text, quiet_key: Option<&str>)` (no fill, `accent_text` Medium, height 32, hover `hover`; optional quiet key in `Caption` `text_tertiary`) | Undo in the toast, Resume / Fix… in banners, Open in Secrets, Show all |

Delete is always a **neutral icon button** at the trailing end of an action row; it turns danger
only on hover, focus and while confirming (critique M8). During phase 2 the old function names stay
as thin wrappers around the new ones so every screen picks up the new look at once; phase 9 removes
the wrappers.

### 4.2 Chips

Filter chips leave the History screen (they become sidebar items, §5.1) and option chips in
Settings become segmented controls (§4.8). What remains is one quiet chip:

`widgets::chip(ui, text, on: bool) -> Response`: height 28 inside a 32 pt target, padding 8, radius
`control_radius()`, fill `hover` (on: `selected` with `accent_text`), no stroke, `Label` Medium.
Used for the snippet placeholders ({date}, {time}, {clipboard}, critique m15) and the typed filter
in the minimal pop-up (`05-04`). Replaces `theme::chip`, `chip_icon` and `hscroll_row` (the
scrolling chip row and its `‹ ›` buttons go away with the History chips; the
`tab_onto_a_hidden_chip_scrolls_it_into_view` test is retired with it in phase 3).

### 4.3 List rows

One row for History, the pop-up, Snippets and Secrets (`row()` in `ui.py`, critique M9):

`[bar 3] [index 20, right-aligned] [tile 24] [title, fills] [badge] [pin slot 12] [time 44, right-aligned]`

- Height `ROW_H` × density; padding 0 / 8 / 0 / 4; gap 8; radius `control_radius()`.
- Fills: selected `selected` (opaque, so glass and grid never lower its contrast), hover `hover`,
  pressed = selected at 0.8 opacity. Selection bar 3 × 16, radius 2, `accent_fill`, at x = 4,
  vertically centred; glow outside it when Glow is on.
- Index: `Caption` `text_tertiary`; while ⌘ / Ctrl is held it becomes a keycap with the digit in
  the same 20 pt slot (§4.12), so nothing moves.
- Tile (§4.11) is the **only** place a kind colour appears. Titles are always `text_primary`
  `Body` Regular, cut with "…" by measured width (`theme::text_elided`, unchanged).
- Masked values: "••••••" in `text_tertiary` after the name. Secrets read their name only.
- Badge slot: language badge (`py`, neutral) or none.
- Pin slot 12 (pin icon 12, `text_tertiary`) and time slot 44 (`Caption` `text_tertiary`, short
  form "32 s", "2 min", "1 d", "now", number + no-break space + unit) keep their width when empty,
  so pins and times line up. Temporary items show a timer icon 12 + countdown in `temporary`
  `Caption` Medium in the time slot.
- Pop-up rows: the source app's icon as a 12 pt overlay on the tile's bottom-right corner (when
  "app icons" is on).
- Snippet rows: title, then the first line as `Label` `text_tertiary` in the title's slot when there
  is room; Secrets rows: lock tile, name, "last used" time (critique m14).
- Row buttons (pin and bin on hover, today's `row_icon_button`): kept, 24 pt icons in a 32 pt high
  hit area at the trailing end, shown on hover and focus, so Tab still reaches them (FEATURES §2).

New helper: `widgets::list_row(ui, &RowSpec) -> RowResponse` (painted with `allocate_exact_size` +
painter as today). Replaces the painting parts of `app.rs` `row()` (2295), `popup.rs` `popup_row`
(766), `snippets_ui.rs` `snippet_row` (666) and the Secrets list rows. Keeps
`app::list_row_height`, `item_height` and their tests (`list_row_heights_match_the_drawn_rows`,
`list_rows_are_two_points_apart`) true.

### 4.4 Section headers

`Caption` Medium, `text_tertiary`, sentence case ("Pinned", "Recent"; today's all-caps and counts
go: counts live in the sidebar, critique M5), height 24, padding left 12, no rule. One-section
lists have no header. The folding variant (chevron that turns, `views::fold_section`) keeps its
behaviour with the same look plus a 12 pt chevron; it is the "disclosure" of §4.16.

Replaces `views::section_header` / `paint_section_header` (504, 518); the test
`section_header_and_fold` stays.

### 4.5 Inputs

| Component | Spec | Replaces |
|---|---|---|
| Text field `widgets::field(edit)` | Height 32, padding 8, radius `control_radius()`, fill `surface`, 1 pt `border_control`, text `Body` `text_primary`, placeholder `text_tertiary`. Optional leading 16 pt icon in `text_tertiary`; optional quiet trailing hint ("⌘F", `Caption` `text_tertiary`) hidden while the field has text; clear button (✕, 24 pt) while it has text. Error: `danger` stroke and a status line (§4.15) under it. Focus: the ring (§7.1) | `theme::field`, the hand-drawn search boxes in `app.rs` (search glass box, around 2050), `snippets_ui.rs`, `secrets_ui.rs`, `popup.rs` |
| Multi-line text box | Same box, padding 8, `Body` (or `Mono` for code / templates) | The snippet editor text box |
| Number field | Width 56, right-aligned text, same box; unit after it as `Body` `text_secondary` ("days", "s") | `settings_ui::number`, `committed_number` keep their commit logic (tests `typing_commits_only_on_enter`, …); only the frame changes |
| Select (dropdown) `widgets::select(ui, id, current_text, add_menu)` | Same box with a 16 pt chevron in `text_secondary`, gap 8; opens a menu (§4.10) | `egui::ComboBox` uses inside `field_scope` |
| Slider + value | egui slider with track `hover`, filled part `accent_fill`, knob `surface` with `border_control`; a number field with "%" beside it; end labels "Solid" / "Clear" | The Glass slider |

### 4.6 Switches, checkboxes, radios

| Component | Spec | Replaces |
|---|---|---|
| Switch `widgets::switch(ui, &mut bool, name)` | Track 36 × 20, radius full. On: `accent_fill` track, 14 pt `accent_on_fill` knob at the right. Off: `surface` track with 1 pt `border_control`, 12 pt `border_control` knob at the left. Knob slides over `MOTION_FAST`. 32 pt high target including its label when it has one. Role `Switch`/`CheckBox` with toggled state | The saving pill's switch (`views::saving_pill`), "In the menu and pop-up" switch of a folder |
| Checkbox `widgets::checkbox(ui, &mut bool, text, help: Option<&str>)` | 18 × 18, radius 4. On: `accent_fill` with a 1.75 pt `accent_on_fill` check. Off: `surface` with 1.5 pt `border_control`. Label `Body` `text_primary`, gap 8, row 32 high; with help text, label + `Label` `text_secondary` help under it, padding 8 top and bottom | Every `ui.checkbox(...)` in `settings_ui.rs`, `onboarding.rs` |
| Radio `widgets::radio(ui, on, text, help)` | 18, radius full. On: `accent_fill` with an 8 pt `accent_on_fill` dot. Off: as checkbox off | `ui.radio_value` uses (sensitive action, confidential, exclude mode, …) |

Settings rows use the switch for on/off settings that act at once, the checkbox for options in a
list (as the frames do).

### 4.7 Dropdowns and menus

Menu (`egui::Popup` / `ui.menu_button` content, styled through `apply_style` plus a helper
`widgets::menu_item(ui, icon, text, shortcut, flags)`):

- Container: padding 4, radius `R_CARD`, fill `raised`, 1 pt `border_subtle`, `ELEV_POPOVER`.
- Item: height 32, padding 8, gap 8, radius `R_BADGE`; optional 16 pt check slot (reserved for the
  whole menu when any item can be checked); optional leading icon in `text_secondary`; label `Body`
  `text_primary`; trailing shortcut `Label` `text_tertiary`; submenu chevron `text_tertiary`.
  Hover `hover`. Danger items in `danger`. Disabled items `text_tertiary`.
- Header: `Caption` Medium `text_tertiary`, height 24. Separator: a hairline with 4 / 8 padding.

Replaces the More menu items (`app.rs` `more_menu` 2783, `lang_menu` 2850), `use_menu`, the
pop-up footer menu, "Recent apps ▾", "Examples ▾", "By hand ▾", and every `ComboBox` popup.

### 4.8 Segmented control

`widgets::segmented<T: PartialEq>(ui, &mut T, options: &[(T, &str)])` and an icon variant
`segmented_icons(ui, &mut T, &[(T, Icon, name)])`:

- Track: height 32, radius `R_CARD`, fill `hover`, 1 pt `border_control`, padding 2 left / right,
  gap 2.
- Each segment is a 32 pt high target around a 28 pt chip. Chosen chip: radius `control_radius()`,
  fill `surface`, `ELEV_CARD`, `Body` Medium `text_primary` with a 12 pt check before it (icon
  segments: the icon in `text_primary`). Others: `Body` Regular `text_secondary` (icons
  `text_tertiary`).
- Arrow keys move the choice while the control has focus; each segment is announced "Light,
  selected, 2 of 3" (`Role::RadioButton` in a group).

Replaces the option chips of Settings (Language, Glow, Background, Density, Interface size, Icons,
search mode, pictures size, popup position, …) and the pop-up's History / Snippets switch.

### 4.9 Dialogs

`theme::dialog(ctx, id, Width) -> egui::Modal` keeps its role (every dialog goes through it, #36):

- Width 400 (confirm) or 480 (form, picker, welcome). Padding 20, gap 12, radius `R_DIALOG`, fill
  `raised`, 1 pt `border_subtle`, `ELEV_POPOVER`; backdrop `scrim`.
- Title: `Heading` `text_primary`, no icon (`dialog_title` changes from 18 pt strong to Heading).
- Body: `Body` `text_secondary`; status lines (§4.15) start with their icon.
- Buttons: one row, right-aligned, gap 8, top padding 4, through a new
  `widgets::dialog_buttons(ui, cancel, confirm, extra_left)`: [Cancel] [Confirm] on macOS and GNOME,
  [Confirm] [Cancel] on Windows and KDE (§5.2); a third, safer or different action ("Clear
  everything", "Save a backup first…", "Browse…") at the far left on every system
  (`07-13-button-order-per-system`). The confirm is Primary, or Danger fill when destructive.
- Enter presses the focused button; with nothing focused it does what it does today
  (`views::enter_in_a_dialog_presses_cancel` stays true).

### 4.10 Pop-overs

New `widgets::popover(ui, anchor: &Response, width, add)`: an `egui::Popup` anchored under its
button, width 320 (or 432), padding 16, radius `R_DIALOG`, fill `raised`, 1 pt `border_subtle`,
`ELEV_POPOVER`; closes on Esc and on a click outside, **except** while a shortcut is being recorded
inside it. Used by the Folder pop-over (`02-05`), "Type the shortcut" (`07-10`) and the opened
paste-blocked banner is *not* a pop-over (it opens in place, §6.1).

### 4.11 Badges and tiles

| Component | Spec | Replaces |
|---|---|---|
| Badge `widgets::badge(ui, text, BadgeKind)` | Height 20, padding 8, radius 4, `Caption` Medium. Kinds: Neutral (`hover` / `text_secondary`), Accent (`selected` / `accent_text`), New (`accent_fill` / `accent_on_fill`), Pinned, Temporary, Secret, Danger, Success (their `*_bg` / colour) | `views::badge`, `badge_fill`, `badge_text`, `settings_ui::new_tag` |
| Kind tile `widgets::kind_tile(p, rect, Kind)` | 24 × 24, radius `control_radius()`, fill the kind's `*_bg` (neutral kinds: `hover`), 16 pt icon in the kind colour (neutral: `text_secondary`). Neutral kinds: text, code, link (chain-link icon for text that is a single URL; still stored as plain text, FEATURES §14). Picture: the thumbnail clipped to the tile with a 1 pt `border_subtle`. Colour code: the swatch with `border_subtle`. App overlay 12 pt with a 1 pt `window` edge outside | `theme::kind_badge`, the swatch and thumbnail code in the row painters |
| Update dot | 6 pt `accent_fill` circle | `views::update_dot_at` (one dot at a time, §5.1) |

### 4.12 Keycaps and shortcut badges

| Component | Spec | Replaces |
|---|---|---|
| Keycap `widgets::keycap(ui, text)` | Height 20, min width 20, padding 4, radius 4, fill `hover`, no stroke, `Caption` Medium `text_secondary`, Inter (not mono). A chord is keycaps 2 apart: "⇧ ⌘ V" on macOS, "Ctrl Shift V" elsewhere (`views::hotkey_keys`, `theme::sc` unchanged) | `theme::keycap`, `views::shortcut_keycaps` |
| Shortcut badge (shown while ⌘ / Ctrl is held) | Height 16, padding 4, radius 4, fill `text_primary`, text `surface` `Caption` Medium. Absolute, centred on the **top edge** of its control (y = top − 8). Never wider than its control: if the chord does not fit, show only its last key; if that does not fit either, show none (the strip names it) | `theme::paint_badge` / `place_badge` / `badge_spot` (1059–1140). The collision rule changes; `badges_never_overlap_and_stay_in_the_window` is rewritten for "centred on the top edge, clamped into the window, never wider than the control" |

### 4.13 Toasts

`toast.rs` `draw_toast` and the undo toast in `views.rs` `draw_undo`:

- One toast, height 36, padding 12, gap 8, radius `R_CARD`, fill `raised`, 1 pt `border_subtle`,
  `ELEV_POPOVER`. Leading 16 pt icon: check (`success`), info (`text_secondary`), warning
  (`danger`). Text `Body` `text_primary`, no full stop. Error detail (the system's words) as
  `Label` `text_secondary` on a second line (the toast grows to fit).
- Undo: `text_button("Undo", Some("⌘Z"))`.
- Placed at the bottom centre of the **list column** (not the window), 12 pt above the status bar;
  on Settings, of the content pane. A new toast replaces the one showing; they never stack.
- Motion: fade + 8 pt rise in (`MOTION_BASE`), fade out (`MOTION_FAST`).
- **Timings stay as today** (`toast.rs`: errors at least `ERROR_MIN_SECS`, longer text longer;
  undo `undo::UNDO_SECS` = 5 s). The README's 1.6 s / 4 s / 6 s are not adopted (Q5). The tests
  `errors_stay_at_least_six_seconds`, `longer_text_stays_longer` stay.

### 4.14 Banners

`widgets::banner(ui, Kind, text, action: Option<&str>, more: Option<impl FnOnce>) -> BannerResponse`:
one line, height 40, padding 12, gap 8, radius 4, fill `surface`, a 3 pt left bar in the state
colour (warning `temporary`, info `accent_fill`, danger `danger`), no other stroke; icon first,
text `Label` `text_primary` cut with "…", then a text button. `more`: the banner opens in place
(height + fade, `MOTION_BASE`) to show steps and buttons, indented 32. Role: alert.

Used for: saving paused ("Paused. New copies aren't saved." + Resume), paste blocked by macOS
(+ "Fix…" opening the three help lines and both buttons), global shortcuts unavailable, tray icon
couldn't be created. Replaces the tinted `egui::Frame` blocks in `history_tab` and the
`paused_note` in the status bar.

### 4.15 Status lines, empty states, skeletons

- **Status line** `widgets::status(ui, Kind, text)`: icon first (warning triangle, check, info),
  gap 8, `Label` in `danger` / `temporary` for problems, `text_primary` otherwise. Used in dialogs,
  the welcome, settings ("Not a valid pattern: missing }"), About's health list (replaces
  `about_ui::status`). State is never colour alone (critique C4).
- **Empty state** `widgets::empty_state(ui, Icon, title, text, actions)`: centred in its column, 24
  pt line icon in `text_tertiary`, `Heading` title, one `Body` `text_secondary` line (max 320 wide),
  gap 12, then one action. The detail panel is hidden while its list is empty. Replaces
  `views::empty_state` (356).
- **Skeleton rows** (loading): rows with a 24 pt `hover` tile and an 8 pt `hover` bar, no text.
  Only where the app actually waits (app picker, Q8).

### 4.16 Disclosure

A section header with a chevron (§4.4) that opens content below it; closed by default. Used for
"How ClipCraft spots sensitive text" (Privacy), "Your privacy" and "Beyond a classic clipboard
manager" (About), "Bring my Clipy settings over" (welcome page 3).

### 4.17 Sidebar items

`widgets::sidebar_item(ui, &SidebarItem) -> Response` (`nav_item()` in `ui.py`, critique C2):

| Part | Spec |
|---|---|
| Size | Height 32 (44 with a second line), full sidebar width minus its 12 padding; padding 12 left, 8 right; gap 8; radius `control_radius()` |
| Icon | 16 pt line icon; hidden when `tab_icons` is off (wide sidebar only) |
| Label | `Body`; cut with "…" |
| States | **current** (the one selected thing): `selected` fill, 3 × 16 `accent_fill` bar at x = 4, label `text_primary` Medium, icon `accent_text`. **open** (parent of the current child): label `text_primary` Medium, icon `accent_text`, no fill. **default**: label `text_secondary` Regular, icon `text_secondary`. **hover**: `hover` fill |
| Children | Indented 16 (icon column at 28, label at 52) |
| Count | `Caption` `text_tertiary`, right-aligned. Shown on a closed top-level item and on children; hidden on the open parent; zero counts hidden |
| Second line | `Caption` `text_tertiary` (a snippet folder's shortcut, e.g. "⌥⌘R") |
| Dot | 6 pt `accent_fill` (update available) after the label |
| Rail variant | 36 × 36, icon only, centred; current = `selected` fill; tooltip = label; dot at the icon's top right |
| Accessibility | Top-level items: `Role::Tab`, selected, and expanded on the open group (`accesskit_node_builder(..).set_expanded(true)`). Children: `Role::ListItem`, selected. Names as the annotations: "History, tab, selected, 18 items"; "Pinned, filter, 2 items, not selected"; "Replies, folder, 4 snippets, shortcut ⌥⌘R, selected"; "About, settings section, a new version is available" |

Replaces `theme::nav_item` (901), the settings nav painter (`settings_ui.rs` 466–514), the Snippets
`folder_item` (745) and the top-bar tabs (`views.rs` top_bar).

### 4.18 Focus ring

See §7.1. Helper `theme::focus_ring(painter, resp, rect, radius)` changes from a 1.5 pt
`StrokeKind::Inside` ring in `primary` to a **2 pt `StrokeKind::Outside` ring in `focus_ring`** at
radius + 2, plus `glow_color` outside it when Glow is on. `focus/ring` means keyboard focus and
nothing else (critique C1): a chosen theme card has an accent stroke and a check badge; a chosen
accent swatch has a `text_primary` ring and a check.

---

## 5. App shell

### 5.1 Sidebar navigation (replaces the top tabs)

A `egui::Panel::left("sidebar")`, not resizable, `SIDEBAR_W` (or `RAIL_W`), fill `sidebar` (or
`glass_fill(Sidebar)`), padding 12 (rail 8), gap 2, a hairline on its right edge. Drawn by a new
`src/shell.rs` (`ShelfApp::sidebar`, `ShelfApp::status_bar`, `ShelfApp::shortcut_strip`), called from
`app.rs` `ui()` in place of `self.top_bar(ui)` / `self.status_bar(ui)`.

Content, top to bottom (no brand row: the title bar names the app):

1. **History** (`⌥⌘1`). Open when current: its children are the filters **All, Text, Images,
   Pinned, Temporary, Secrets** (`app::Filter`), each with its kind icon (rows, text, image, pin,
   timer, lock) and count. `chip_shown` keeps deciding which children show (All always; others
   when they have items or are chosen). Selecting a child sets `self.filter`.
2. **Snippets** (`⌥⌘2`). Children: **All snippets** (stack icon) and each folder (folder icon),
   with its snippet count and, on a second line, its shortcut; then **New folder** (plus icon,
   `⇧⌘N`). `← →` in the Snippets list still move between folders.
3. **Secrets** (`⌥⌘3`), with its count. No children.
4. **Settings** (`⌘,`; `⌥⌘4`). Children: the ten `settings_ui::Section::ALL` with their icons;
   "Menu bar" reads "Tray menu" outside macOS. `⌥⌘↑ ↓` still move between sections. The "NEW"
   badge leaves the sidebar for the Privacy page title (FEATURES §1).
5. Flexible space.
6. A hairline, then the **Saving row** (32 pt): "Saving copies" in `text_secondary` + a switch;
   paused: a pause icon + "Paused" in `text_primary` Medium + the switch off. Clicking anywhere on
   the row or `⌥⌘P` toggles saving (same as today's pill). Name: "Save new copies, switch, on".

Rules:

- Only the current tab's group is open. Counts are said once: in the sidebar (and About), not in
  the status bar or section headers.
- The update dot: on Settings while another tab is current; inside Settings, on About only.
- The sidebar scrolls vertically (`ScrollArea`) when the window is too short for an open group
  (Settings needs about 480 pt); the Saving row stays pinned at the foot, outside the scroll.
- **Keyboard.** Every item is focusable in reading order (Tab / Shift-Tab). While an item has
  focus, `↑ ↓` move the focus between items and `Enter` / `Space` activate. All existing shortcuts
  (`⌥⌘1–4`, `⌥⌘← →`, `⌥⌘↑ ↓`, `⌘,`, `⌥⌘P`, `⇧⌘N`) keep working; none is added.
- Click on a top-level item: becomes current and focuses its screen's search field, as tabs do today
  (`self.focus_search = true`).

### 5.2 Window chrome per OS

**Decision: keep the native decorations on every system and only adjust the content.** The app
draws nothing in the title bar (the frames show each system's own: `10-01` to `10-05`).

What egui / eframe 0.37 (winit 0.30) can and cannot do:

| Capability | Status | Used? |
|---|---|---|
| Native title bar and frame (`ViewportBuilder` default) | Yes, every OS | **Yes** |
| Light / dark native title bar: `ViewportCommand::SetTheme(SystemTheme)` → winit `set_theme` (macOS NSAppearance, Windows immersive dark mode, X11 `_GTK_THEME_VARIANT`, Wayland CSD frame) | Yes | **Yes**: whenever the card changes, beside `ctx.set_theme`. The **System** card sends `SystemTheme::SystemDefault`, never the resolved base: on macOS `set_theme(Some(..))` pins the window's NSAppearance, and winit's `ThemeChanged` reads the window's `effectiveAppearance`, so a pinned window stops following the system. Every other card sends its fixed base (`Light` / `Dark`). Known winit quirk: on X11 `SystemDefault` writes the `dark` variant hint, so on X11 send the resolved base for System too (X11 has no `effectiveAppearance` problem); phase 8 checks it |
| Tint the native title bar to an arbitrary colour (Sepia, Forest, Midnight) | Windows 11 only: winit 0.30 has `WindowExtWindows::set_title_background_color` / `set_title_text_color` (DWM caption colour), reachable without `unsafe` through `eframe::CreationContext::winit_window()`. macOS: no winit API (would need `unsafe` AppKit calls). X11 / Wayland: no | No in 0.6, so every system behaves the same. Sepia gets the light system bar, Midnight / Forest / High contrast the dark one (README "hard" #9). A Windows-only caption tint can be a later, separate issue |
| macOS: content under a transparent title bar (`with_fullsize_content_view`, `with_titlebar_shown(false)`, `with_title_shown(false)`); traffic lights stay native, AppKit places them | Yes | No in 0.6 (Q7): it needs a draggable empty strip and title-height padding in the sidebar, and changes how the window looks in Mission Control |
| No decorations + own title bar (`with_decorations(false)`, `ViewportCommand::StartDrag`, `BeginResize`, `Minimized`, `Maximized`, `Close`) | Possible | **No**: on Windows it loses snap layouts on the maximize button, Aero snap edges and the system menu; on GNOME / KDE it fights the user's theme; on every system it needs our own resize edges and double-click handling |
| Windows Mica / acrylic backdrop | winit 0.30 has `set_system_backdrop`, but egui paints an opaque window, so it would also need a transparent viewport and see-through panels everywhere | No |
| GNOME on Wayland | eframe draws a client-side frame (winit's sctk-adwaita), not libadwaita's header bar; `SetTheme` switches it light / dark | Accept; it is what users see today |
| KDE / X11 | The window manager's Breeze title bar | Accept |

Content adjustments per system (all from one place, `theme::os()` → `Os { Mac, Windows, Gnome, Kde }`,
computed once: `cfg!(target_os)`, and on Linux `XDG_CURRENT_DESKTOP` containing `KDE` → Kde,
anything else → Gnome):

| | macOS | Windows | GNOME (and other Linux) | KDE |
|---|---|---|---|---|
| `control_radius()` | 6 | 4 | 6 | 4 |
| Dialog buttons | [Cancel] [Confirm] | [Confirm] [Cancel] | [Cancel] [Confirm] | [Confirm] [Cancel] |
| Chords | ⌃⌥⇧⌘ symbols, Apple order (`theme::sc`, unchanged) | Ctrl+Alt+Shift+key words | as Windows | as Windows |
| Words | "menu-bar", "Return", "Hold ⌥" | "tray", "Enter", "Hold Alt" | as Windows | as Windows |
| Settings section | Menu bar | Tray menu | Tray menu | Tray menu |
| Only here | Paste permission banner and welcome page 2, Dock icon setting | — | Wayland note in Exclude apps | Wayland note |

The interface never shows "X / Y" for two systems: every per-system word goes through one
formatter (`theme::sc` for chords, a new `theme::os_word(Word)` for "Return"/"Enter",
"menu-bar"/"tray", "⌥"/"Alt").

### 5.3 Status bar and the narrow layout

**Status bar** (`Panel::bottom("status")`, `STATUS_H` 32, fill `sidebar`, top hairline, padding
left 12, gap 8):

- Left: the **last-copy line** ("Last copy: from Notes — saved", `Caption` `text_secondary`, from
  `store::LastCopy`) for a few seconds after a copy, otherwise the **key hint** "↑ ↓ to move,
  Return to paste" (Enter outside macOS; `Caption` `text_tertiary`) while a list screen is shown;
  nothing on Settings.
- Right: "Open from any app" (`Caption` `text_tertiary`) + the global shortcut's keycaps (hidden
  when no shortcut is set), then a 32 × 32 **keyboard icon button** "Show keyboard shortcuts" that
  toggles the shortcut strip (pressed: `selected` fill, `accent_text` icon). New, additive.
- Gone from the bar: the four counts and the paused note (now in the sidebar and the banner).

**Shortcut strip** (today `app.rs` `shortcut_card`, a `Panel::bottom` that pushes the list up):
becomes an overlay `Area` over the bottom of the content columns (from the sidebar's right edge to
the window's right edge, just above the status bar). It never resizes the list. Shown while ⌘ /
Ctrl is held past the hold delay, or while the keyboard button is on. Neutral keycaps, one legend.

**Narrow layout.** Minimum window stays `app::MIN_SIZE` = 760 × 480 (and `min_inner_size` keeps
growing with interface size). Breakpoints on the content width in points:

| Width | Sidebar | Detail / editor panel |
|---|---|---|
| ≥ 900 | 224 | 340 default, resizable 300 … (width − 224 − 320) |
| 860 – 899 | 224 | 300 |
| < 860 | 52 (rail) | 300 |

The rule keeps the list column at least 320 wide (the row's fixed slots need about 150 of it). In
rail mode the sub-items move into the content (`01-14`, `02-08`, `04-13`):

- History: a **filter button** beside the search field: funnel icon + filter name + count ("All
  18"), opening a menu of the filters with their icons and counts.
- Snippets: a **folder pop-up button** above the list (folder name + count), its menu listing All
  snippets, each folder with count and shortcut, and New folder.
- Settings: a **section pop-up button** above the page title.
- The rail: History, Snippets, Secrets, Settings (36 × 36), then at the foot a 36 × 36 saving-state
  button (a `success` dot while saving, a pause glyph in `temporary` while paused; tooltip and name
  "Save new copies, switch, on/off"). The rail collapse animates the width over `MOTION_SLOW`.

---

## 6. Screen by screen

For each group: the target frames, where the code is today, what changes, and the risks. Frame
names are PNG names under `docs/wireframes/png/`.

### 6.1 History

- **Frames:** `01-01` text, `01-02` code, `01-03` image, `01-04` colour, `01-05` temporary,
  `01-06` secret, `01-07` More menu, `01-08` no match, `01-09` empty, `01-10` paused, `01-11` paste
  blocked, `01-13` keyboard focus, `01-15` pt; `08-02` undo toast; `11-01` … `11-10` themes and
  effects; `12-01`, `12-02`.
- **Code:** `app.rs` `history_tab` (2001), `row` (2295), `preview` (2620), `more_menu` (2783),
  `lang_menu` (2850), `history_empty` (2248), `use_buttons_in` (360), `RowFit` (391–425),
  `row_icon_button` (487), `DETAIL_LABEL_W` (2893); `views.rs` helpers (`badge`, `section_header`,
  `empty_state`, `paste_permission_row` 371, `reveal_ring` 299, `ago` 458, `time_left` 477).
- **Changes:**
  - List column: search field (fills; "Search history", quiet "⌘F"), in rail mode the filter
    button; then at most one banner; then the list with "Pinned" / "Recent" headers and §4.3 rows.
    List padding keeps a 2 pt inset inside the scroll clip so focus rings are whole (critique C1).
  - Detail panel (`Panel::right("preview")`, fill `glass_fill(Surface)`, padding 16): header = tile
    + kind title in `Heading` ("Text", "Code", "Picture", "Color", "Hidden item", "Secret");
    action row = Paste (Primary) · Copy only (Secondary) · Pin (icon) · More actions (icon, "···") ·
    flexible space · Delete (icon); `RowFit` keeps deciding what moves into More when narrow, and
    a long label wraps the row (`horizontal_wrapped`) instead of clipping; content preview box
    (radius `R_CARD`, fill `window`, padding 12, no stroke; `Mono` only for code); metadata as a
    definition list (labels 104 wide, `text_secondary`; values `text_primary`): **Copied, Last
    used, Times used, Size, From** (+ Dimensions for pictures, Stored in for secrets).
  - Code: language badge, "Format" labelled button (unavailable for plain text), coloured code
    with `code_*` tokens (the 21 languages map their token kinds onto keyword / string / number /
    comment; other kinds in `text_primary`).
  - Temporary: countdown bar (`temporary`, linear, one colour change in the last 10 s to
    `danger`, no pulse), "Keep" (tooltip "Keep it (not temporary)") and "Save to Secrets…" as
    Secondary buttons.
  - Secret: name only, Show, "Open in Secrets" as a text button beside "Remove from history"
    (under it in the narrow panel when both don't fit).
  - Empty / no match: §4.15 messages ("Nothing copied yet" + the global shortcut; "No matches" +
    the sentence + "Show all"); detail panel hidden.
  - Paused: banner "Paused. New copies aren't saved." + Resume. Paste blocked: banner + "Fix…".
  - Undo toast at the bottom of the list column.
- **Risks:** the list is virtualised (`virtual_list`, `visible_rows`; tests
  `history_lays_out_only_the_rows_in_view`, `every_item_the_arrows_reach_is_drawn`): row height
  must stay exactly `list_row_height`. `RowFit` widths change with Inter and the new paddings:
  update `preview_row_fit` to measure with the same fonts and keep
  `preview_row_gives_way_from_the_end` passing in English and Portuguese ("Apenas copiar"). The
  title room is about 160 pt at 900 pt wide; titles truncate, the panel shows the whole text.
  Moving the banner from a tinted frame to a 40 pt line must keep both permission buttons
  reachable (now one click away under "Fix…").

### 6.2 Snippets

- **Frames:** `02-01` text, `02-02` code + description, `02-03` all + search, `02-04` empty,
  `02-05` Folder pop-over, `02-06` pt, `02-07` delete folder, `02-08` / `02-09` narrow,
  `02-10` delete snippet.
- **Code:** `snippets_ui.rs` `snippets_tab` (22; folders `Panel::left` 139, editor `Panel::right`
  209, list `CentralPanel` 401), `snippet_row` (666), `folder_item` (745), `insert_placeholder`
  (775).
- **Changes:** the folders column goes into the sidebar (phase 3). The list column gets one 32 pt
  header (folder name in `Body` Medium, its shortcut as keycaps, a "···" icon button "Folder
  options") and one row (search "Search snippets" / "Search all folders" + New snippet,
  Secondary). The ··· button opens the **Folder pop-over** (320): name field, shortcut recorder +
  "Type the shortcut" icon button + clear, "Show in the menu-bar menu and the snippets pop-up"
  switch ("tray menu" outside macOS), Import…, Export…, Delete folder (asks in place: question on
  its own line, then Cancel + Delete folder, Danger fill). For All snippets the pop-over has Import…
  and Export… only. Editor panel (340): action row Paste · Copy only · flexible space · Delete
  (icon; asks in place, `02-10`); fields Title, Shortcut to paste this snippet, Description (shown
  in the pop-up), Folder (select), Show as (select) + Format, the text box, "Insert" chips.
- **Risks:** the recorder (`shortcuts.rs` `record_field`) inside a pop-over: the pop-over must not
  close while recording and the global-hotkey suspension (`suspend_hotkeys`) must still resume on
  close. The "already used" error must show inside the pop-over. Folder rename used to be a field
  in the header: keep its commit-on-Enter / focus-loss behaviour.

### 6.3 Secrets

- **Frames:** `03-01`, `03-02` shown, `03-03` delete confirm, `03-04` empty, `03-05` pt,
  `03-06` vault locked; dialogs `07-04`, `07-05`, `07-06`.
- **Code:** `secrets_ui.rs` `secrets_tab` (265; list `Panel::left` 333, detail `CentralPanel` 389),
  `secret_preview` (493, the secret shown inside History), dialogs `open_secret_dialog` (33),
  `change_value_ui` (65), `secret_dialog_ui` (163).
- **Changes:** same structure as History: list in the middle column (search "Find by name" + New
  secret, Secondary; rows with lock tile, name, last-used time), detail in the right panel (340):
  name `Heading`; masked value with "21 characters"; Paste · Copy only · Show / Hide (`⌘I`, with
  the re-mask countdown bar) · Pin in history · More (Change value…) · Delete (icon; asks in place:
  "Delete this secret? You can't undo this." + Cancel + Delete secret, Danger fill); details Saved
  on, Last used, Stored in; the note "Secrets are stored in {}, not in ClipCraft's files." Dialogs
  480 wide, §4.9.
- **Risks:** the list moves from a left panel to the centre: keyboard focus order and `⌘N` must
  stay. Vault-locked (`03-06`) only where the keyring reports a locked / unavailable vault on read
  (Q8); otherwise the existing error toasts stay.

### 6.4 Settings (ten sections)

> The sections and what each holds changed after this spec was built: fourteen sections under
> four sidebar headings. [settings-ia.md](settings-ia.md) is the current map; the layout rules
> below (column, groups, rows, helper text) still hold.

- **Frames:** `04-01` General, `04-02` Appearance, `04-03` Pop-up, `04-04` Menu bar, `04-05`
  Types, `04-06` Exclude apps, `04-07` Shortcuts, `04-08` Privacy, `04-09` Advanced, `04-12`
  General pt, `04-13` narrow; dialogs `07-02`, `07-03`, `07-07`, `07-08`, `07-09`, `07-10`,
  `07-12`.
- **Code:** `settings_ui.rs` `settings_tab` (464; nav `Panel::left` 466 goes to the sidebar in
  phase 3), `general` (563), `appearance` (694), `appearance_preview` (134), `popup_settings` (816),
  `menu` (887), `types` (970), `exclude` (1036), `ignore_text` (1159), `shortcuts` (1255),
  `privacy` (1283), `how_it_works` (92), `advanced` (1345), helpers `row` (196), `note` (219),
  `group_end` (224), `number` (230), `committed_number` (246), `lowering_dialog` (413);
  `shortcuts.rs` `record_field` (294, "By hand ▾"); `app_picker.rs` `app_picker_ui` (175).
- **Changes (all sections):** no cards (`glass_card` goes). Pane padding 24, content column max
  600, page title `Title` (with "NEW" badge on Privacy), groups `Heading` titles with 24 between
  groups, rows at a 40 pt pitch with a 200 pt label column (`row()` re-implemented), helper text
  `Label` `text_secondary` under its control (`note()`), inline sentences as label + field + unit.
  A settings page never repeats its title as a group title or row label; single-setting groups
  have no row label; groups renamed per critique M5: Shortcut, Search, Position, Apps,
  Confidential copies, Network ("Updates" → "Network"). Recorders reserve their clear slot. Option
  chips become segmented controls, `ui.checkbox` becomes §4.6.
- **Per section:** General: shortcut recorder + "Type the shortcut" icon button; Paste
  automatically with the not-allowed help as a banner. Appearance: §2.8 (preview with three real
  rows and the real action row; Theme grid of seven 112 × 72 cards in a wrapping grid, each with a
  mini window in its own palette, its name, and when chosen an accent stroke + check badge).
  Shortcuts: two-column reference (132 pt key column outside macOS); "Type the shortcut" pop-over
  (432) with the four modifiers in one row, the key select, Cancel and "Use this shortcut".
  Privacy: "How ClipCraft spots sensitive text" disclosure at the foot. Exclude apps: Wayland note
  on Linux only; invalid pattern shown with a `danger` stroke and a status line. Advanced: hold-⌥ /
  hold-⇧ settings unchanged.
- **Risks:** `settings_tab` snapshots `Settings` to JSON before and after each frame to detect a
  change: new widgets must write through the same `&mut st`. Several helpers are scanned by the
  i18n check by name (`row`, `note`): keep their names or update the scanner. The narrow section
  pop-up and `⌥⌘↑ ↓` must agree. Long Portuguese labels in a 200 pt label column wrap to two lines;
  rows grow, never clip.

### 6.5 About

- **Frames:** `04-10` (update available), `04-11` (every update state, paste warning).
- **Code:** `about_ui.rs` `about` (213), `about_updates` (163), `tile` (54), `status` (69),
  `heading` (113).
- **Changes:** version and system as a definition list; Updates group with the state as a status
  line (info icon for "nothing published" and "checks are off"), "Open the release page"
  Secondary, "Check for updates" aligned to the text column; "Your library right now" as a
  two-column definition list (no tiles); "Is everything working?" as status lines with their
  actions; "Your privacy" and "Beyond a classic clipboard manager" as disclosures; Handy actions as
  Secondary buttons; Credits line says "The look is the “Slate” design." (string change in
  `about_ui.rs` 465 and `i18n_pt.rs` 632: "O visual é o design “Slate”.").
- **Risks:** `CLIPCRAFT_UPDATE` states must all render (available, none, failed, noinfo,
  checking). The About card used to overflow sideways (#30): the 600 column must hold long version
  notes (wrap).

### 6.6 Welcome, still running, reset

- **Frames:** `06-01` page 1, `06-07` page 2 (paste permission), `06-08` page 3 (privacy),
  `06-02` page 3 with Clipy open, `06-03` pt, `06-05` / `06-06` Clipy outcomes, `06-04` still
  running; `07-02`, `07-03` restore.
- **Code:** `onboarding.rs` `welcome_ui` (66), `step` (426), `clipy_block` (207), `close_hint_ui`
  (261), `reset_ui` (311), `privacy_line` (441), `updates_line` (453).
- **Changes:** the welcome becomes one 480 × 400 sheet with **three pages** and page dots, Back /
  Next, Skip on every page and "Start using ClipCraft" on the last. Page 1: language segmented +
  the shortcut with Change. Page 2: paste permission (macOS only; on Windows and Linux page 2 is
  skipped and the dots show two pages). Page 3: privacy + update note + the Clipy disclosure (macOS
  only, only when found, never pre-ticked). Still running: a 400 dialog with "Got it". Restore:
  480 dialog, three radio levels, "Save a backup first…" at the far left, RESET field for
  Everything, Danger fill confirm.
- **Risks:** #9: Enter must never apply Clipy's settings (test
  `clipy_settings_are_not_applied_unless_ticked` stays). The page state is new UI state only, not
  stored. "Show the welcome again" (About) must open page 1.

### 6.7 Quick pop-up

- **Frames:** `05-01` with preview, `05-02` compact, `05-03` snippets + description, `05-04`
  minimal, `05-05` empty / no match, `05-06` shortcuts, `05-07` pt; `11-07` all themes; `10-05`.
- **Code:** `popup.rs` `popup_ui` (445), `popup_row` (766), `popup_preview` (912), `preview_box`
  (1111), `popup_size` (102), `highlighted` (167).
- **Changes:** one header row: search field (placeholder names the scope: "Search history" /
  "Search snippets"), History / Snippets as two icon segments (Tab switches), Preview toggle icon
  button (`⌃Space`), Window icon button. Rows: §4.3 at 40 pt with the ⌘ digit as index and the app
  icon on the tile. Preview panel: the **same detail panel as the window** (shared function, phase
  4), with Paste and Copy only; "More actions" holds Save to Secrets…. Footer: one 32 pt bar with
  Open ClipCraft, Settings…, and Clear history… last at the far right (Ghost buttons); can still be
  switched off. Highlight of matches unchanged (`Highlight` setting). A folder's own shortcut still
  opens the pop-up on that folder, with the scope named in the search placeholder (FEATURES §6).
  `popup_size` = 380 (+ 340).
- **Risks:** the pop-up is a separate viewport layout (`restore_full_layout`, `side_shift`): the
  wider preview must keep `side_panel_grows_right_unless_the_screen_ends` true. Keyboard tests in
  `popup.rs` (focus stays in the search box, delete keys edit text) must stay.

### 6.8 Dialogs, toasts, empty states

- **Dialogs:** `07-01` Clear history (Cancel / Clear everything (Danger outline, far left) / Keep
  pinned, clear the rest (Danger fill)), `07-11` pt (the tightest), `07-13` button order. All
  through §4.9; code: `views.rs` `clear_dialog` (234), `settings_ui.rs` `lowering_dialog`,
  `secrets_ui.rs`, `onboarding.rs`, `app_picker.rs`.
- **Toasts:** `08-01`, `08-02`; §4.13; code `toast.rs`, `views.rs` `draw_undo`.
- **Empty states:** `01-09`, `01-08`, `02-04`, `03-04`, `05-05`; §4.15.
- **Loading / error:** `07-12` app picker loading (built: the picker scans on a thread); `01-17`,
  `01-18`, `03-06` only where the state exists (Q8).
- **Risks:** `Modal` focus: `views::focus_once` / `forget_focus` keep putting the focus on the safe
  button.

### 6.9 Shortcut overlay

- **Frames:** `01-12`, `05-06`.
- **Code:** `theme.rs` hints (`HoldToShow` 972, `paint_hint*` 1049–1160, `badge_spot` 1118),
  `app.rs` `shortcut_card` (1824).
- **Changes:** badges per §4.12; row indexes become keycaps in place; the strip is an overlay
  (§5.3) with neutral keycaps; in the pop-up six keys in two columns plus "All shortcuts…". Sidebar
  items show `⌥⌘1–4`, `⌘,`, `⇧⌘N`, the Saving row `⌥⌘P`.
- **Risks:** the hold logic outside macOS (Ctrl alone, not Ctrl+C) and its tests
  (`holding_ctrl_through_a_copy_popped_the_strip_up`, `ctrl_must_be_held_alone_outside_the_mac`)
  must not change. Badges must not move or re-truncate anything while shown (critique M12).

### 6.10 Tray menu

- **Frames:** `09-01` macOS, `09-02` Windows, `09-03` GNOME / KDE, `09-04` states.
- **Code:** `tray.rs` `build_menu` (227), `label` (137), `clip_item` (212).
- **Changes:** order and labels only: a disabled "Pinned" header above the pinned rows; while paused
  the pause item reads "Resume saving" with no tick (today a ticked "Pause saving"); everything else
  as today (history header, numbered items with number shortcuts, folders "11 – 20", Snippets, the
  Secrets submenu with a lock, Ignore next copy, Clear history…, Open ClipCraft…, Edit snippets…,
  Manage secrets…, Settings…, the update line, Check for updates, Quit ClipCraft).
- **Risks:** menu ids parsed by `tray::parse` must not change; only labels and the check state.
  Radius, row height and selection colour come from the system.

---

## 7. Accessibility and i18n

### 7.1 Focus and names

- Keep `theme::accessible` and `.named()` on every hand-drawn control; every new widget calls them
  (§4). Keep `WidgetInfo` roles: buttons `Button`, tabs `Tab`, rows and sidebar children
  `ListItem` with `selected`, switches and checkboxes `CheckBox` with toggled, radios and segments
  `RadioButton`, banners alert text.
- Focus ring: 2 pt, `StrokeKind::Outside`, `focus_ring` colour, radius + 2, whole: every scroll area
  holding focusable controls keeps a 2 pt inner inset so its clip never cuts a ring (lists,
  sidebar, settings pane). Shown only while `shows_focus` is true (keyboard focus;
  `FORCE_FOCUS_RING` for `CLIPCRAFT_TAB` pictures unchanged).
- Tab order is reading order: sidebar (items, Saving row) → search → filter button (narrow) → rows
  (with their pin and bin) → detail actions → status-bar button (`12-02`).
- Enter presses the focused button; in a list Enter uses the selected item (unchanged).
- Hidden items read "Hidden item"; secrets read their name only (test
  `rows_are_read_by_title_and_never_by_secret_value` stays).

### 7.2 Sizes

- Text ≥ 11 pt (type-scale test, and `setup_style`'s `TextStyle::Small` stays 11).
- Click targets ≥ 32 pt high, including the status-bar button (32 × 32) and every segment; switch
  and checkbox inside a 32 pt row. A gallery test (§8.1) walks every clickable response the
  components draw and asserts height ≥ 32.

### 7.3 Contrast tests: all 6 themes × 7 accents, from the code's own constants

Phase 1 replaces `control_edges_reach_three_to_one_in_both_themes`,
`text_colors_reach_four_and_a_half_to_one_in_both_themes`, `light_grid_is_fainter`,
`egui_weak_text_is_the_weak_color` and `egui_widgets_use_the_strong_edge` with a module
`theme::tests::contrast` that loops over **every theme card (Light, Dark, Midnight, Sepia, Forest,
High contrast) × every accent (6)** = 36 palettes, each built by `palette_for` (the same call the
app makes), and checks:

1. **The token pairs of `tokens.py`**: every text colour (`text_primary`, `text_secondary`,
   `text_tertiary`, `accent_text`) on `window`, `sidebar`, `surface`, `raised`, `hover`, `selected`
   at 4.5 (`text_tertiary` on `selected` at **5.0**); kind and state colours on the four surfaces and
   `selected` at 4.5; each kind / state colour on its own `*_bg`; `text_primary` on the `*_bg`
   fills; `accent_on_fill` on `accent_fill` and on the primary button's hover fill; `on_danger` on
   `danger_fill` and its hover fill; the code colours on `surface` and `window`; `border_control`,
   `focus_ring`, `accent_fill`, `danger_fill` on the four surfaces at 3.0; `focus_ring`,
   `accent_fill` on `selected` at 3.0; `border_control` on `selected` at **3.3** and on `hover` at
   3.0; the shortcut badge (`surface` on `text_primary`) at 4.5.
2. **Glass**: the four text colours and `border_control` on `glass_fill(Sidebar | Surface, 1.0)`
   composited over `over(grid_line(major), window)` (the worst case, glass at "Clear").
3. **Grid behind plain text**: the text colours, kind and state colours on
   `over(grid_line(pal, true), window)` at 4.5 and `border_control` at 3.0 (unselected rows sit on
   the window with the grid behind; `tokens.py` does not check this, the Rust test does; today all
   pass, lowest Light `success` 4.91, then Light `text_tertiary` 4.95; `border_control` lowest
   Light 3.28).
4. **Lightness apart** (1.08:1): `selected` / `hover` in Sepia, Forest, Midnight; `pinned_bg` /
   `selected` and `pinned_bg` / `hover` in Sepia.
5. **High contrast**: `glow_color`, `fx_grid*` alpha 0, glass opaque, `shadow` alpha 0, for every
   glow / glass / backdrop setting.
6. **Accent independence**: for the four optional themes, all seven accents give an identical
   palette (proves the accent is ignored there).
7. **egui's style**: after `apply_style`, `weak_text_color() == text_tertiary` and the inactive /
   hovered / open widget strokes reach 3.0 on `window`, `surface`, `raised` (successors of the two
   egui tests).
8. **Same constants as the design**: a test reads `docs/wireframes/tools/tokens.py` with
   `include_str!`, parses the `T` and `ACCENTS` tables (the `regex` crate is already a dependency),
   and asserts every Rust token equals it. Changing a colour then needs both files changed in one
   PR, and `python3 docs/wireframes/tools/tokens.py` must still pass.

A failure message names theme, accent, pair and ratio, as today. The badge-text test
(`badge_text_reaches_four_and_a_half_to_one`) and the #90 regression assertions are rewritten
against the new tokens.

### 7.4 Portuguese

- The new and reworded strings come with their Portuguese in `docs/wireframes/tools/lib.py`
  (`_pt.update({...})`): add them to `src/i18n_pt.rs` in the phase that first shows them. Among
  them: "Color theme" / "Tema de cores", "Default" / "Padrão", "Midnight" / "Meia-noite", "Sepia" /
  "Sépia", "Forest" / "Floresta", "High contrast" / "Alto contraste", "Remove from history" /
  "Remover do histórico", "Copy only" / "Apenas copiar", "Match system" / "Automático (sistema)",
  "Last used" / "Último uso", "Times used" / "Vezes usado", "From" / "Origem", "Keep" / "Manter",
  "Type the shortcut" / "Digitar o atalho", "Delete secret" / "Apagar secret", "Fix…" /
  "Resolver…", "↑ ↓ to move, Return to paste" / "↑ ↓ para mover, Return para colar", "Nothing
  copied yet" / "Nada copiado ainda", "No matches" / "Nenhum resultado", "Resume saving" /
  "Retomar o salvamento", "This theme has its own accent." / "Este tema tem sua própria cor.",
  "Solid" / "Opaco", "Clear" / "Transparente", "Network" / "Rede", "Back" / "Voltar", "Next" /
  "Avançar". Strings this spec adds that `lib.py` lacks ("High contrast draws no effects.",
  "Icons in the sidebar", "Show keyboard shortcuts", "Folder options", "More actions") get their
  Portuguese in the same PR, following the glossary.
- Glossary kept: "Secrets" / "o secret" in English (#23), "apps ignorados" (#22), "Pausado" / "o
  salvamento" (#20).
- `src/i18n_check.rs` must learn every new translating helper (`button`, `text_button`,
  `checkbox`, `radio`, `segmented`, `sidebar_item`, `banner`, `status`, `empty_state`, `badge`,
  `menu_item`, …) so its scan still finds their literals; `every_visible_text_has_a_portuguese_entry`
  must pass after every phase.
- Fit tests (phase 3 and later, with the real fonts loaded as in `src/fonts.rs` tests):
  `sidebar_labels_fit_in_both_languages` (every top-level item, filter, "Todos os snippets",
  every settings section incl. "Privacidade e secrets" with icon and count in 224);
  `detail_actions_fit_in_both_languages` (the action row's `RowFit::All` at 340 and at least
  `NoDelete` at 300 in English and Portuguese); `dialog_buttons_fit` ("Clear history?" in pt in 400).

---

## 8. Testing and verification

### 8.1 Unit and headless tests

Every phase runs, and must pass, before pushing (agent brief):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --locked --all-targets
cargo test --locked
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 SQLITE3_LIB_DIR=$(mktemp -d) \
  cargo check --locked --target x86_64-pc-windows-msvc --target-dir target/wincheck --all-targets
python3 docs/wireframes/tools/tokens.py      # when a colour changed
```

No new warnings. Existing tests that change meaning are **rewritten in the same PR, never deleted
without a successor** (list per phase in §9). New tests by phase:

| Phase | New tests |
|---|---|
| 1 | §3.5 migration tests; §7.3 contrast module; `palette_for` rules (accent applied only to Default, glow scaling, HC draws nothing); type scale ≥ 11 |
| 2 | Components gallery (`CLIPCRAFT_GALLERY`) headless: every control named (successor of `hand_drawn_controls_have_names_and_states`), Tab order + ring (successor of `tab_focus_shows_a_ring_in_layout_order`, ring now outside and 2 pt), targets ≥ 32, no raw colours in `widgets.rs`; glyph coverage with Inter (`every_glyph_the_app_draws_is_covered`); every `Icon` has an emoji glyph; reduce motion keeps only opacity fades |
| 3 | Breakpoints (`sidebar_mode_for_width`); sidebar names and states (successor of `pill_and_headers_are_named`); filter visibility (successor of `empty_filter_chips_are_hidden`, rule unchanged); sidebar keyboard (↑ ↓ move focus, Enter activates); `sidebar_labels_fit_in_both_languages`; strip overlay never changes the list's rect |
| 4 | `detail_actions_fit_in_both_languages`; row slots line up (pin and time x equal across rows); toast placed in the list column; `dialog_buttons_fit` (Clear history in pt); a single-URL text gets the link tile |
| 5 | Folder pop-over stays open while recording; in-place deletes need two clicks |
| 6 | Theme cards apply both fields; accent disabled for optional themes; effects disabled in HC; welcome pages (Enter on page 3 never applies Clipy) |
| 7 | Badge placement (rewrite of `badges_never_overlap_and_stay_in_the_window`); pop-up size with the 380 + 340 layout; tray labels while paused |
| 8 | `os()` detection from `XDG_CURRENT_DESKTOP`; dialog button order per OS; control radius per OS |

### 8.2 Screenshot hooks

All existing hooks keep working: `--screenshot`, `CLIPCRAFT_DATA_DIR`, `CLIPCRAFT_THEME`,
`CLIPCRAFT_SCALE`, `CLIPCRAFT_EMPTY`, `CLIPCRAFT_PAUSED`, `CLIPCRAFT_DEMO_ITEMS`,
`CLIPCRAFT_START_TAB` (incl. `settings:<section>`), `CLIPCRAFT_LANG`, `CLIPCRAFT_OPEN_WELCOME`,
`CLIPCRAFT_OPEN_POPUP`, `CLIPCRAFT_POPUP_DESC`, `CLIPCRAFT_OPEN_PICKER`, `CLIPCRAFT_PASTE_BLOCKED`,
`CLIPCRAFT_SELECT`, `CLIPCRAFT_SELECT_CODE`, `CLIPCRAFT_OPEN_DIALOG` (clear, reset, secret),
`CLIPCRAFT_UPDATE`, `CLIPCRAFT_TAB`, `CLIPCRAFT_SIZE`, `CLIPCRAFT_SHOW_HINTS`,
`CLIPCRAFT_CHANGE_SECRET`, `CLIPCRAFT_TEST_RECORD`. New ones (screenshot runs only, like the others):

| Hook | Values | Phase |
|---|---|---|
| `CLIPCRAFT_THEME` (extended) | `system`, `light`, `dark`, `midnight`, `sepia`, `forest`, `high-contrast` (sets both `theme` and `color_theme` through `ThemeCard::apply`) | 1 |
| `CLIPCRAFT_ACCENT` | `cyan`, `blue`, `violet`, `emerald`, `amber`, `rose` | 1 |
| `CLIPCRAFT_FX` | `on` (glow 1.0, glass 0.5, Still grid), `off` (0, 0, Plain) | 1 |
| `CLIPCRAFT_DENSITY` | `compact`, `comfortable`, `spacious` | 1 |
| `CLIPCRAFT_GALLERY` | `1`: draws the components gallery (every component in every state, like `00-03`) instead of the app | 2 |
| `CLIPCRAFT_FILTER` | `all`, `text`, `images`, `pinned`, `temporary`, `secrets` | 3 |
| `CLIPCRAFT_SEARCH` | text typed into the current screen's search field (for `01-08`, `02-03`, `05-05`) | 4 |
| `CLIPCRAFT_OPEN_DIALOG` (extended) | `lower`, `old-items`, `change-value`, `replace-value`, `still-running`, `reset-everything` | 5, 6 |
| `CLIPCRAFT_OPEN_POPOVER` | `folder`, `type-shortcut` | 5, 6 |
| `CLIPCRAFT_WELCOME_PAGE` | `1`, `2`, `3` (with `CLIPCRAFT_OPEN_WELCOME`) | 6 |
| `CLIPCRAFT_CONFIRM` | `delete-folder`, `delete-snippet`, `delete-secret` (opens the in-place confirm) | 5 |

### 8.3 Comparing renders with the wireframes

For every frame a phase touches, render the app with the matching hooks and look at it beside the
PNG (PNGs are 1.5×; render with `CLIPCRAFT_SCALE=1.0` and compare structure, sizes and colours, not
pixels). Keep renders in `$TMPDIR`, never in the repo. Each run uses a fresh data dir:

```sh
out=$TMPDIR/slate; mkdir -p "$out"
shot() { name=$1; shift; env CLIPCRAFT_DATA_DIR=$(mktemp -d) "$@" \
  target/debug/clipcraft --screenshot "$out/$name.png"; }
shot 01-01 CLIPCRAFT_THEME=light CLIPCRAFT_SELECT=text
shot 01-15 CLIPCRAFT_THEME=light CLIPCRAFT_SELECT=text CLIPCRAFT_LANG=pt
```

| Frame | Hooks |
|---|---|
| `01-01` … `01-06` | `CLIPCRAFT_THEME=light CLIPCRAFT_SELECT=text / SELECT_CODE=1 / SELECT=image / SELECT=temp / SELECT=secret` (colour: select the `#4078FF` demo item) |
| `01-08` | `CLIPCRAFT_SEARCH=zzz` |
| `01-09` | `CLIPCRAFT_EMPTY=1` |
| `01-10` | `CLIPCRAFT_PAUSED=1` |
| `01-11` | `CLIPCRAFT_PASTE_BLOCKED=1` |
| `01-12`, `05-06` | `CLIPCRAFT_SHOW_HINTS=1` (+ `CLIPCRAFT_OPEN_POPUP=1`) |
| `01-13`, `12-02` | `CLIPCRAFT_TAB=n` |
| `01-14`, `01-16`, `02-08`, `04-13` | `CLIPCRAFT_SIZE=760x480` (+ `CLIPCRAFT_LANG=pt`, `START_TAB`) |
| `02-*`, `03-*`, `04-*` | `CLIPCRAFT_START_TAB=snippets / secrets / settings:<section>` |
| `04-11` | `CLIPCRAFT_START_TAB=settings:about CLIPCRAFT_UPDATE=<state>` |
| `05-0x` | `CLIPCRAFT_OPEN_POPUP=1` (+ `CLIPCRAFT_POPUP_DESC=1`) |
| `06-0x` | `CLIPCRAFT_OPEN_WELCOME=1 CLIPCRAFT_WELCOME_PAGE=n` |
| `07-xx` | `CLIPCRAFT_OPEN_DIALOG=…`, `CLIPCRAFT_OPEN_PICKER=1` |
| `11-01` … `11-06` | `CLIPCRAFT_THEME=<theme>` |
| `11-03`, `11-09`, `11-10`, `04-02` | `CLIPCRAFT_FX=on` + theme |
| `00-05` | `CLIPCRAFT_ACCENT=<accent>` × light / dark |
| `00-03`, `11-08` | `CLIPCRAFT_GALLERY=1` × theme |

Each PR states which frames were compared, in which themes and languages, and what still differs.

### 8.4 Linux and Windows

- **Linux in Docker** (as in PR #91): `rust:1-bookworm`, `--init`, the CI apt libraries, named
  volumes for target and registry, a writable copy of the tree; `cargo build --locked
  --all-targets` and `cargo test --locked` with no warnings. Phases 2 (fonts), 3 (shell) and 8
  (per-OS) also take screenshots under `xvfb-run` if the container can open a window; if not, say
  so in the PR.
- **Windows**: the type-check above on every phase. Phase 8 lists what could not be seen on a
  real Windows machine (title bar theme, button order, radius).

---

## 9. Phased plan

Nine phases, each one PR and one issue in milestone "0.6 Slate redesign". Each leaves the app
working, every feature reachable, and the look consistent (a screen not yet redesigned uses the new
tokens and components, so it never mixes Cryo and Slate colours).

```text
P1 tokens ─► P2 components ─► P3 shell ─┬─► P4 History ─► P7 pop-up/tray/overlay ─┐
                                         ├─► P5 Snippets + Secrets ────────────────┼─► P8 narrow + per-OS ─► P9 audit
                                         └─► P6 Settings + About + welcome ────────┘
```

**Parallel work.** After P3 merges, **P4, P5 and P6 can run at the same time**: they own different
files (below). **P7 starts after P4** (it reuses P4's shared detail panel) and can run alongside P5
and P6. P1 → P2 → P3 and P8 → P9 are strictly in order. The one file all of them touch is
`src/i18n_pt.rs`: each phase appends its strings in its own block headed `// Slate P<n>` at the end
of the table, so merges stay mechanical; rebase on `main` before opening the PR.

| Phase | Owns (may edit) | Must not edit |
|---|---|---|
| P4 | `app.rs` (history_tab, row, preview, more_menu, history keys), new `src/detail.rs`, `views.rs` (history helpers, `clear_dialog`, `paste_permission_row`), `secrets_ui.rs` **`secret_preview` only** (the secret variant of the History detail panel) | `snippets_ui.rs`, the rest of `secrets_ui.rs`, `settings_ui.rs`, `about_ui.rs`, `onboarding.rs`, `shortcuts.rs`, `popup.rs`, `tray.rs` |
| P5 | `snippets_ui.rs`, `secrets_ui.rs` except `secret_preview` | `app.rs` except two-line hook wiring for its screenshot hooks, `views.rs`, `settings_ui.rs`, `shortcuts.rs`, `popup.rs` |
| P6 | `settings_ui.rs`, `about_ui.rs`, `onboarding.rs`, `shortcuts.rs` (UI part, incl. `record_field` and "Type the shortcut"), `app_picker.rs` | `app.rs` except hook wiring, `views.rs`, `snippets_ui.rs`, `secrets_ui.rs`, `popup.rs` |
| P7 | `popup.rs`, `tray.rs`, `theme.rs` (hint section), `shell.rs` (strip) | `snippets_ui.rs`, `secrets_ui.rs`, `settings_ui.rs`, `shortcuts.rs` |

Shared helpers have one owner; the other phases call them unchanged and pick up the new look when
the owner merges:

- `shortcuts.rs` `record_field` (the recorder and "By hand ▾" → "Type the shortcut") belongs to
  P6. P5's Folder pop-over and snippet editor call it as it is; the "Type the shortcut" icon button
  in `02-05` appears there once P6 has merged, and P5's comparison of `02-05` may note it missing.
  P5 owns only what is around the recorder (the pop-over staying open while recording).
- `views::paste_permission_row` (the paste-blocked banner and its "Fix…" content) and
  `views::clear_dialog` belong to P4. P6 calls `paste_permission_row` in General, About and
  welcome page 2 without changing it.

### Phase 1: Tokens, theme engine and settings migration

- **Issue:** [#102](https://github.com/MurilloMaia/clipcraft/issues/102)
- **Scope:** §2.5–2.7 palettes and accents as constants; `ColorTheme`, `Prefs.color`,
  `palette_for`, `glow_color`, `glass_fill`, `grid_line`; `background()` flat + grid (no gradient,
  no aurora); `apply_style` (moved from `views::setup_style`) for egui's two slots; legacy aliases;
  `color_theme` setting with lenient deserializer and `ThemeCard` (§3); new-install defaults (§3.4);
  effective egui theme + `SetTheme` for the native title bar (§5.2: the System card sends
  `SystemDefault`, except on X11); restyle on look change
  (`applied_look`); a plain seven-choice Theme row in today's Appearance page (chips are fine here;
  the cards come in P6) and the accent row disabled for optional themes; hooks `CLIPCRAFT_THEME`
  (extended), `CLIPCRAFT_ACCENT`, `CLIPCRAFT_FX`, `CLIPCRAFT_DENSITY`; the contrast module (§7.3)
  and migration tests (§3.5); Portuguese for the theme names.
- **Files:** `src/theme.rs`, `src/store.rs` (Settings field, defaults), `src/views.rs`
  (`setup_style` → `theme::apply_style`, demo store defaults), `src/app.rs` (theme application,
  hooks, `applied_look`), `src/settings_ui.rs` (Theme row, accent disabled, migration tests),
  `src/onboarding.rs` (factory reset clears the applied look), `src/i18n_pt.rs`.
- **Done when:** all six themes and seven accents render through the existing screens with Slate
  colours (Cryo shapes are fine); old `settings.json` files load unchanged; §3.5 and §7.3 tests
  pass; `tokens.py` sync test passes; screenshots of History in the six themes and Light / Dark ×
  seven accents compared with `11-0x` / `00-05` for colour.
- **Retired / rewritten tests:** `control_edges_reach_three_to_one_in_both_themes`,
  `text_colors_reach_four_and_a_half_to_one_in_both_themes`, `light_grid_is_fainter`,
  `egui_weak_text_is_the_weak_color`, `egui_widgets_use_the_strong_edge`,
  `badge_text_reaches_four_and_a_half_to_one` → §7.3.
- **Labels / effort:** visual, a11y, tests · effort:M.

### Phase 2: Components

- **Issue:** [#103](https://github.com/MurilloMaia/clipcraft/issues/103)
- **Scope:** Inter (Q1) in `src/fonts.rs` and `assets/fonts/` with `LICENSE-Inter.txt`, the README
  "Bundled fonts" entry and the subset script (§2.2), type scale and `theme::font`; the line icons
  of `00-04` that `src/icons.rs` lacks today (eye-off, the four chevrons, paste, more, pause, play,
  external, window, panel, undo, import, export, link, funnel, contrast, rows, menubar, help, …),
  each with an emoji fallback for Icons → Emoji; motion (§2.4, `00-06`): `MOTION_*` tokens, the
  reduce-motion opacity exception in `theme::anim`, the primary button's sheen removed;
  `src/widgets.rs` with every component of §4 and its states; focus ring outside
  (§4.18); High contrast edges; the old helpers (`primary_button`, `tinted_*`, `ghost_*`,
  `chip*`, `keycap`, `kind_badge`, `nav_item`, `dialog`, `dialog_title`, `views::badge`,
  `section_header`, `empty_state`) re-implemented as wrappers so every screen picks the new look up;
  egui menus and combo boxes styled through `apply_style`; toasts (§4.13) and banners (§4.14)
  restyled in place; `dialog_buttons` with per-OS order (uses `theme::os()`, which lands here);
  `CLIPCRAFT_GALLERY`; i18n scanner taught the new helpers.
- **Files:** new `src/widgets.rs`, `src/theme.rs` (widgets section, focus ring, `os()`,
  `control_radius()`, motion), `src/icons.rs`, `src/fonts.rs`, `assets/fonts/`,
  `scripts/make-symbol-fonts.sh` (or a sibling script), `README.md` ("Bundled fonts" only),
  `src/views.rs` (badge, section header, empty state, `draw_undo` frame), `src/toast.rs`,
  `src/i18n_check.rs`, `src/app.rs` (gallery hook only), `src/main.rs` only if needed for the
  gallery.
- **Done when:** gallery screenshot matches `00-03` and `11-08` in all six themes, and the icon set
  matches `00-04`; toasts compared with `08-01`; every screen still works with the new controls;
  glyph test passes on macOS and in Linux Docker; `LICENSE-Inter.txt` and the README entry are in
  the PR; binary size growth from fonts stated in the PR; a test asserts every `Icon` has an emoji
  glyph; reduce motion leaves only opacity fades (unit test on `theme::anim`); Tab order / names /
  ring tests pass with their successors.
- **Labels / effort:** visual, a11y · effort:L.

### Phase 3: Shell and sidebar

- **Issue:** [#104](https://github.com/MurilloMaia/clipcraft/issues/104)
- **Scope:** `src/shell.rs`: sidebar (§5.1) with History filters, Snippets folders + New folder,
  Secrets, Settings sections, Saving row, update dot, counts; rail and breakpoints (§5.3) with the
  three narrow pop-up buttons (filters, folders, sections) so nothing becomes unreachable; status
  bar (§5.3) with last-copy line, key hint, global shortcut and keyboard button; strip as an
  overlay; toast placement in the content column; remove the top bar (`views::top_bar`,
  `top_bar_fit`, `saving_pill`, `paused_note`), the History chip row, the Snippets folder column
  and the Settings nav column; `CLIPCRAFT_FILTER`.
- **Files:** new `src/shell.rs`, `src/app.rs` (`ui()`, chip row removal in `history_tab`, strip),
  `src/views.rs` (top bar and status bar removed), `src/snippets_ui.rs` (folder column removed only),
  `src/settings_ui.rs` (nav column removed only), `src/theme.rs` (`hscroll_row` removed if unused).
- **Done when:** `01-01`, `01-14`, `02-01` (sidebar part), `04-01` (sidebar part), `01-10`
  (Saving row) render like their frames at 900 × 600 and 760 × 480 in en and pt; every
  `⌥⌘` shortcut works; Tab reaches every sidebar item; fit and keyboard tests pass.
- **Retired / rewritten tests:** `the_top_bar_gives_up_parts_in_order_and_never_overlaps` →
  breakpoint test; `pill_and_headers_are_named` → sidebar names; `empty_filter_chips_are_hidden`
  → sidebar filter visibility; `tab_onto_a_hidden_chip_scrolls_it_into_view` → sidebar scroll
  reveals the focused item.
- **Labels / effort:** ux, layout, keyboard, a11y · effort:L.

### Phase 4: History and the detail panel

- **Issue:** [#105](https://github.com/MurilloMaia/clipcraft/issues/105)
- **Scope:** §6.1: list column, rows via `widgets::list_row` (including the chain-link tile for
  text that is a link, FEATURES §14), section headers, banners (paused, paste blocked with "Fix…",
  global shortcuts unavailable, tray icon couldn't be created), empty / no match, the detail panel
  extracted into `src/detail.rs` (shared with the pop-up in P7) with header, action row, content
  box, metadata vocabulary, code, picture, colour, temporary, secret variants (`secret_preview`);
  More menu; undo toast in context; the Clear history dialog (`07-01`, `07-11`: Clear everything as
  Danger outline at the far left, Keep pinned as Danger fill) through `widgets::dialog_buttons`;
  `CLIPCRAFT_SEARCH`. Replace `app::PRIVATE` / `PIN` / `SECRET` in History.
- **Files:** `src/app.rs`, new `src/detail.rs`, `src/views.rs` (history helpers, `clear_dialog`,
  `paste_permission_row`), `src/secrets_ui.rs` (`secret_preview` only), `src/i18n_pt.rs`.
- **Done when:** `01-01` … `01-13`, `01-15`, `07-01`, `07-11`, `08-02`, `12-01`, `12-02` compared in
  Light and Dark (plus `11-0x` for one item in each theme); virtualisation tests and `RowFit` tests
  pass in en and pt; `dialog_buttons_fit` passes for "Clear history?" in pt at 400.
- **Labels / effort:** ux, visual · effort:M.

### Phase 5: Snippets and Secrets

- **Issue:** [#106](https://github.com/MurilloMaia/clipcraft/issues/106)
- **Scope:** §6.2 and §6.3: list header and Folder pop-over (Import / Export / Delete folder moved
  into it), editor panel, in-place deletes, placeholder chips; Secrets list in the middle and detail
  on the right, in-place delete, dialogs 07-04 / 07-05 / 07-06; hooks `CLIPCRAFT_OPEN_POPOVER=folder`,
  `CLIPCRAFT_CONFIRM`, `CLIPCRAFT_OPEN_DIALOG=change-value|replace-value`.
- **Files:** `src/snippets_ui.rs`, `src/secrets_ui.rs`, `src/i18n_pt.rs` (own block), hook wiring in
  `src/app.rs` (a few lines in `new()` only).
- **Done when:** `02-01` … `02-10`, `03-01` … `03-05` (and `03-06` if built) compared in en and pt
  (`02-05`'s "Type the shortcut" button may be missing until P6 merges); pop-over recording test
  passes.
- **Labels / effort:** ux, visual · effort:M.

### Phase 6: Settings, About and the welcome

- **Issue:** [#107](https://github.com/MurilloMaia/clipcraft/issues/107)
- **Scope:** §6.4–6.6: settings layout without cards, every section, Theme grid of seven cards with
  their own mini palettes, accent swatches, effects controls (disabled in HC), segmented controls,
  switches / checkboxes / radios, "Type the shortcut" pop-over replacing "By hand ▾", Shortcuts
  reference in two columns, Privacy disclosure, Exclude apps errors, app picker (+ loading), dialogs
  07-02 / 07-03 / 07-07 / 07-08 / 07-09 / 07-10 / 07-12; About; the three-page welcome; still
  running; the "Slate" credits string; hooks `CLIPCRAFT_WELCOME_PAGE`,
  `CLIPCRAFT_OPEN_POPOVER=type-shortcut`, `CLIPCRAFT_OPEN_DIALOG=lower|old-items|still-running|reset-everything`.
- **Files:** `src/settings_ui.rs`, `src/about_ui.rs`, `src/onboarding.rs`, `src/shortcuts.rs` (UI),
  `src/app_picker.rs`, `src/i18n_pt.rs` (own block), hook wiring in `src/app.rs`.
- **Done when:** `04-01` … `04-12`, `06-01` … `06-08`, `07-02`, `07-03`, `07-07` … `07-10`, `07-12` compared
  in en and pt; settings migration and theme-card tests pass; every setting of FEATURES §5 present.
- **Labels / effort:** ux, visual, i18n · effort:L.

### Phase 7: Pop-up, tray and the shortcut overlay

- **Issue:** [#108](https://github.com/MurilloMaia/clipcraft/issues/108)
- **Scope:** §6.7, §6.9, §6.10: pop-up header row, rows, shared detail panel, footer bar, empty /
  no match, strip with six keys; shortcut badges centred on top edges, row index keycaps; tray
  labels ("Pinned" header, "Resume saving").
- **Files:** `src/popup.rs`, `src/tray.rs`, `src/theme.rs` (hint section only), `src/shell.rs`
  (strip only), `src/i18n_pt.rs` (own block).
- **Done when:** `05-01` … `05-07`, `01-12`, `05-06`, `11-07` compared; `09-0x` order checked on
  macOS (and in Linux Docker if a tray can run there); popup keyboard tests pass.
- **Labels / effort:** ux, visual, keyboard · effort:M.

### Phase 8: Narrow layout and per-OS polish

- **Issue:** [#109](https://github.com/MurilloMaia/clipcraft/issues/109)
- **Scope:** every screen at 760 × 480 and at interface size Larger, en and pt (`01-14`, `01-16`,
  `02-08`, `02-09`, `04-13`); detail panel 300; sidebar scroll at small heights; hairline snapping
  at 1.15 × and 1.3 ×; per-OS words (`theme::os_word`), control radius, dialog order verified on
  each OS build; `SetTheme` title bar on macOS / Windows / Linux; Wayland note; frames `10-01` …
  `10-05`, `07-13`; Linux Docker screenshots; High contrast pass over every screen.
- **Files:** any, small fixes only (this phase starts after P4–P7 have merged).
- **Done when:** no clipped or overlapping text in the narrow window in either language (checked
  on screenshots and by the fit tests); per-OS tests pass; the PR lists what was not seen on real
  Windows / GNOME / KDE.
- **Labels / effort:** layout, i18n, linux, a11y · effort:M.

### Phase 9: Final audit against FEATURES.md

- **Issue:** [#110](https://github.com/MurilloMaia/clipcraft/issues/110)
- **Scope:** walk [FEATURES.md](../wireframes/FEATURES.md) row by row in the built app and tick it
  in the PR body (frame, how it was reached); remove legacy `Pal` aliases, old helper wrappers and
  dead Cryo code (`gradient_rrect`, `glass_card`, `tinted_*`, `chip_text`, `readable_on`,
  `backdrop_colors`, …); full screenshot matrix (§8.3) in all themes; README / CHANGELOG entry for
  0.6; mark the milestone ready.
- **Files:** any (cleanup), `CHANGELOG.md`, `README.md` screenshots section if any.
- **Done when:** every FEATURES row is ticked or explained; `grep` finds no legacy alias; all tests,
  Windows check and Linux Docker pass; no new warnings.
- **As done:** the row-by-row table is [slate-audit.md](../archive/slate-audit-2026-11.md), not the PR body. The
  differences from this spec are in §11.
- **Labels / effort:** ux, tests · effort:M.

---

## 10. Open questions

Each has the default this spec uses (**default**) until the owner decides otherwise.

1. **Q1. Bundle Inter?** Three static weights add roughly 0.6–0.9 MB before subsetting; without
   them egui has one weight and the Heading / Medium steps fall back to colour only. **Default:
   bundle Inter Regular, Medium, Semi Bold on every system, subset to Latin + the symbols in use,
   with `assets/fonts/LICENSE-Inter.txt`, a README "Bundled fonts" entry and a reproducible subset
   script, as for DejaVu and Noto (§2.2).**
2. **Q2. Effects and preview font for new installs.** **Default: Glow Off, Glass Solid,
   Background Plain, monospace previews off** (the calm look of the frames); existing users keep
   what they have.
3. **Q3. Default accent.** **Default: Coral (matching the illustrated clipboard icon) for new installs; existing files keep
   their stored accent** (most say Cyan).
4. **Q4. Accents on Midnight / Sepia / Forest / High contrast?** **Default: no; those themes use
   their own accent and the picker is disabled with a caption.**
5. **Q5. Toast timings.** The README proposes 1.6–4 s, errors 4 s, undo 6 s. **Default: keep
   today's timings** (errors ≥ 6 s, undo 5 s): behaviour unchanged.
6. **Q6. Rail breakpoint.** The README says about 820 pt; that leaves a 256 pt list. **Default:
   rail below 860 pt, detail panel 300 between 860 and 900.**
7. **Q7. macOS full-height sidebar under the traffic lights?** **Default: no; native title bar
   on every system in 0.6.**
8. **Q8. New loading / error frames.** **Default: build the app-picker loading (`07-12`); show
   "vault locked" (`03-06`) only where the keyring reports it; do not build `01-17` (history loads
   before the first frame) or `01-18` (no error path today) until such a state exists.**
9. **Q9. Detail panel width.** **Default: keep it resizable as today, 340 by default.**

All nine defaults held through phases 1 to 9. No owner or reviewer changed one.

---

## 11. As built: where the app differs from this spec

This section was written at phase 9 (#110), after every phase had merged. Where it and
sections 1 to 9 disagree, this section says what the app does. The feature-by-feature audit
against FEATURES.md is in [slate-audit.md](../archive/slate-audit-2026-11.md).

**Since 0.6** (noted 2026-12, at 0.13.0; the sections above are not rewritten for these)

- The code moved into a Cargo workspace: `src/…` here is `apps/clipcraft/src/…` today, and
  the logic with no window is in `crates/clipcraft-*`
  ([ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout)).
- The translations are `crates/clipcraft-i18n/locales/*.yml` (Portuguese, Spanish, German and
  French); `i18n_pt.rs` (§7.4) is gone.
- Settings has thirteen sections, not the ten of §6.4: Help (the tours, 0.7), Backup &
  import (0.10) and AI tools (0.13.0) were added, in the order of `settings_ui::Section::ALL`.
- Backup & import has one "Import from another app…" button that reads the file's format
  itself, and "Bring Clipy's settings over…" beside it; the "Bring over from Clipy" group of
  Advanced is gone (0.13.0, #342). The confirm button of "Restore factory settings…" reads
  "Reset", not "Restore" (#260).

**Layout and components**

- The paste-blocked banner and the other History banners sit under the search field (§6.1).
  Frame `01-11` draws them above it. (P4)
- "Clear history?" is 480 wide, not the 400 confirm width, because its three buttons need the
  room in Portuguese. (P4)
- Only one toast shows at a time: the newest. An undo toast hidden by a newer one still works
  through ⌘Z. (P4)
- Every History row is 40 × density high, picture rows too. The picture goes in the 24 pt tile.
  A text that is a single URL gets a link tile. (P4)
- The pop-up's "Pictures in the list" setting still makes its rows taller
  (`max(ROW_H × density, h + 8)`), because no feature may be removed. (P7)
- Keep and Save to Secrets… are buttons on temporary items only. A hidden item that is not
  temporary reaches them through More. (P4)
- In a narrow detail or editor panel, Format moves to its own line when it doesn't fit beside
  the Language select. (P4, P5, P8)
- The Snippets folder name in the list header uses Heading Semi Bold, the frames' size, not
  Body Medium. (P5)
- The snippet delete question says "You can undo it for a few seconds", because snippet
  deletes keep their Undo. The secret's confirm button reads "Delete secret". (P5)
- The focus ring has no outer glow: egui's blurred shadow would tint the control under it.
  (P2)
- A shortcut badge is never wider than its control. A badge that would overlap another badge
  or the strip is left out, not moved. Row indexes become neutral keycaps in the index slot
  while ⌘ is held. (P7)
- Every drop-down draws the spec's chevron, not egui's triangle. (P8)
- The Settings → Shortcuts key list is in two columns, as in `04-07`. It was one column until
  P9.

**Behaviour and content**

- A secret's character count shows only while the value is shown. Counting would read the
  vault, and could prompt, just to draw the screen. (P5)
- "Vault locked" (`03-06`) is not built, because no keyring backend reports a separate locked
  state. `01-17` and `01-18` are not built either. Both follow Q8. (P5, P9)
- "Copying the same thing" stays in General as two tick boxes, not as two radios under Menu
  bar, because its two stored booleans have three states. (P6)
- On the welcome, the Clipy import stays an unticked tick box, not a "Use these N settings"
  button, so Enter never applies Clipy (#9). The "Clipy's settings weren't found" outcome
  (`06-05`) is never shown: the block appears only when Clipy's settings exist (#13). (P6)
- The welcome has two pages outside macOS, because the paste-permission page is macOS only.
  (P6)
- Off the Mac, Clear history is Ctrl+Shift+Delete, not Ctrl+Alt+Backspace, which ends an X11
  session. (since 0.4)
- The tray's update line stays just above Check for updates; `09-04` puts it at the top. Pause
  saving has no tick: while paused it reads "Resume saving". (P7)
- The pop-up's snippet panel shows Paste and Copy only; `05-03` also draws Delete. (P7)
- With the pop-up footer off, its one-line key hint goes too. The strip and Settings →
  Shortcuts still list the keys. (P7)
- Matches are highlighted in the pop-up only, and the setting sits under Pop-up, as in 0.4.
- Every visible "X / Y" text that named two systems now names only the current one: the
  vault's name, menu bar or tray, Return or Enter. (P8)
- On X11, the title bar follows the system theme only if egui hears of the change, and winit
  reports none there. (P1, P8)
- Portuguese: the language segment reads "Igual ao sistema", not "Automático (sistema)", and
  "Copy only" is "Apenas copiar". (P4, P6)
- Snippet import (P9), in `importer::merge_folders`:
  - From a folder's pop-over, the snippets go into that folder.
  - From All snippets, the empty screen or the welcome, folders merge by name.
  - Snippets already there are skipped, and a shortcut something else uses is left empty.
  - Picture snippets still lose their picture across export and import (#120).
- ⌘-click on a History row copies only, as in the pop-up. (P9)
- Settings → Shortcuts shows the "Using an item" table of `04-07` again, with the hold ⌥ / ⇧
  rules. (P9)

**Code**

- P9 removed:
  - the old helper names: `primary_button`, `ghost_button`, `ghost_icon`, `chip`,
    `chip_icon`, `keycap`, `nav_item`, `views::section_header`, `spoken_case`,
    `shortcut_keycaps`;
  - the legacy `Pal` aliases (`bg0`, `primary`, `weak`, …);
  - the fixed pre-Slate kind colours;
  - `panel_fill_ctx`, now `theme::surface_fill`.
- `gradient_rrect`, `glass_card`, `tinted_*`, `chip_text`, `readable_on` and
  `backdrop_colors` went in earlier phases.
- The i18n check also reads the strings given to `theme::per_os`, and a test fails on any
  Portuguese entry that no code uses. (P9)
