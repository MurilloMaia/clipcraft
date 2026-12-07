> **Historical (2026-11-24), not maintained.** The "Cryo Console" redesign spec, superseded by the
> "Slate" design ([docs/specs/slate.md](../specs/slate.md)) in 0.6. Kept as a record; see the
> [docs index](../README.md) for current documents.

# ClipCraft redesign spec: "Cryo Console"

## A. Concept
A calm deep-space instrument panel: near-black indigo layers, thin luminous hairlines, and one cyan signal colour that lights up only where attention is. Glow always means state (focus, selection, live recording), never decoration. Mood: precise, quiet, slightly cold, fast.

## B. Palette

| Token | Dark | Light |
|---|---|---|
| bg0 (window, inputs) | `#070A12` | `#EEF2F9` |
| bg1 (panels, bars) | `#0B1020` | `#F7F9FD` |
| bg2 (hover, raised) | `#121A30` | `#FFFFFF` |
| glass fill | white α10/255 over bg1 | white α200 |
| glass top highlight | white α28 | white α255 |
| border hairline / strong | `#223052` / `#33477A` | `#D5DCEA` / `#B4C0D8` |
| text strong / normal / weak | `#EAF2FF` / `#A9B6D3` / `#828FAF` | `#0D1426` / `#3A4660` / `#5B667C` |
| primary neon / deep | `#22E4FF` / `#0AA3FF` | `#006BA1` / `#004EAB` |
| secondary (also "secret") | `#9B7BFF` | `#6A4DFF` |
| pinned | `#FFC24A` | `#8B5B00` |
| temporary / danger | `#FF8A3D` / `#FF4D6A` | `#A74B0C` / `#C12846` |
| success | `#3DF5A0` | `#0B7449` |

In the light theme, multiply glow alphas by 0.4 and use black α26 for elevation shadows.

## C. Tokens
- **Radii:** panel/card 14, row/input 10, button 9, badge 7, chip and toast = height/2.
- **Spacing:** 4-pt scale (4/8/12/16/24), window gutter 12, panel padding 16, row padding-x 10, row gap 2.
- **Heights:** top bar 48, status bar 26, row 40, section header 28, search 34, button 32, chip 26, settings nav item 34.
- **Strokes:** hairline 1.0, focus 1.5, ring 2.0, edge bar 3 wide.
- **Type:** title 16, body 13.5, meta 11.5, section caps 10.5 with +1.2 letter spacing, mono 12.5.
- **Shadows** (offset, blur, spread, colour):
  - `elev-card`: (0,8), 24, 0, black α110
  - `elev-toast`: (0,10), 28, 0, black α140
  - `glow-sm` (hover): (0,0), 12, 0, primary α40
  - `glow-md` (selected, focus): (0,0), 18, 1, primary α70
  - `glow-cta`: (0,4), 20, 0, primary α90 (hover α140)

## D. Background
Draw on the central panel's background layer, in this order:
1. **Base:** a 4-vertex mesh, vertical gradient `#070A12` to `#0A0F1E`.
2. **Aurora:** two `Shadow::as_shape` calls on a 2×2 rect, each blur 220, spread 60.
   - Cyan α14, centre = (0.2w, 0.15h) + 40 px · (sin(t·2π/60), cos(t·2π/47)).
   - Violet α12, centre = (0.85w, 0.9h), same motion with periods 71 s and 53 s.
3. **Grid:** 1 px lines every 32 px, white α5, every 4th line α9. Both axes offset by `(t · 4 px/s) mod 32`, snapped to physical pixels. That is about 50 line segments at 900×600.

Panels are about 90% opaque, so the motion reads only in gutters and faintly through glass.

**Cost:** pixel-snapped 4 px/s motion needs only `request_repaint_after(250 ms)`. Skip that call when the window is unfocused (`i.focused == false`).

**Reduce motion:** freeze t at 0 and make no repaint requests.

## E. Components

**Top bar**
- Fill bg1 α235, bottom hairline.
- Logo: 22 px square, r6, cyan-to-violet gradient mesh, dark glyph. "ClipCraft" at 15 px strong.
- Tabs: 13.5 px; weak idle, normal on hover (120 ms), strong when active.
- Indicator: 2 px bar in primary with glow-sm, 1 px above the bar bottom, width = label width. Behind the active label sits a pill (primary α18, r8).
- Both bar and pill animate x and width over 220 ms, cubic-out.

**Recording pill**
- h26, hairline border; 7 px success dot plus "Recording".
- Pulse: ring radius 3.5 to 9 px, α120 to 0, period 1.6 s, ease-out.
- Paused: hollow weak dot, "Paused", no pulse.
- Hover: strong border. Click: dot scales 1 → 1.3 → 1 in 160 ms.

**Theme control**
- 3-segment Auto/Light/Dark, h26, with a bg2 thumb that slides in 180 ms.

**Search**
- Fill bg0, hairline border, 🔍 in weak, "⌘F" keycap at right when unfocused, ✕ when non-empty.
- Focus: border becomes primary 1.5 plus glow-md, over 140 ms.

**Filter chips**
- Text 12.5 px, padding-x 12, weak count suffix ("Text 9").
- Idle: transparent with hairline border.
- Hover: white α10 fill, strong text (100 ms).
- Selected: fill in own colour α36, border α160, text in own colour. Pinned is amber, Temporary orange, Secrets violet, the rest primary.
- Press: scale 0.96 for 80 ms.

**History rows** (fully custom-painted)
- Layout: index (11 px mono weak, 18 px wide), kind badge, title (elided), then time (weak), pin, ring.
- Kind badge: 24×24, r7, fill = kind colour α28, glyph in kind colour. ¶ is cyan, 🔒 violet, ⏱ orange. Image rows show the thumbnail at r6 with a hairline.
- Hover: fill bg2, paint rect offset −1 px y (allocation unchanged), glow-sm, strong title, ghost pin appears. 110 ms in, 160 ms out.
- Selected: opaque bg1 base, then fill primary α22 (the list is see-through, so the base keeps the text at 4.5:1 over the backdrop, #90), border primary α70, left edge bar 3×20, r2, primary with glow-md. Snippets rows use the same fills (`theme::selected_row_fills`).
- Pressed: fill primary α30 (α40 drops text below 4.5:1, #90).
- Pinned: 📌 in amber, always visible.
- Secret rows: name in `#C9BBFF` followed by mono "••••••" in weak. Content is never shown in the list.
- Temporary ring: 18 px diameter, 2 px track white α20, 2 px orange arc clockwise from 12 o'clock = remaining/total, seconds at 9 px in the centre.
  - At ≤10 s it turns danger and alpha oscillates 0.6 to 1.0 at 2 Hz.
  - Repaint every 250 ms, or every 50 ms at ≤10 s.

**Section headers**
- Rotating chevron (0 to 90° in 150 ms), caps label in weak (PINNED in amber), a hairline that fades to transparent rightwards (mesh), count at right.
- Collapse height animates in 160 ms.

**Preview panel**
- Glass card: glass fill, r14, border white α20, 1 px top highlight, elev-card. Title 16 strong; badges h20, r6, tinted.
- Primary button (Copy): horizontal gradient `#22E4FF` to `#0AA3FF`, text `#04121C`, glow-cta.
  - Hover: −1 px y, glow α140, one sheen sweep (20 px white α40 band, 450 ms).
  - Press: +1 px y, glow α50, 80 ms.
- Ghost buttons (Paste, Pin, Save to Secrets, Make temporary): transparent with hairline; hover gives strong border, white α10 fill and strong text.
- Delete: right-aligned, danger text; hover gives danger α28 fill and α140 border.
- Details grid: 88 px right-aligned weak labels at 11.5 px, values at 12.5 px.
- Content box: bg0, r10, hairline, padding 12, mono.
- Selection change: content cross-fades in 120 ms with a 4 px rise.

**Snippets and Secrets**
- Snippets: three glass panels with 8 px gaps. Folders use the settings-nav style; the editor is the content box.
- Secrets: "Show" cross-fades in 150 ms and auto re-masks after 10 s, visualised with the same countdown ring.

**Settings**
- Nav is 180 px wide. Hover: white α10. Active: primary α22 fill, strong text, 3×18 neon bar that slides vertically between items in 200 ms.
- Form groups sit in glass cards; labels are weak in a 160 px right-aligned column.
- Toggles: 34×20, knob slides in 140 ms; the on-track is primary with glow-sm.

**Toast**
- Bottom-centre, 20 px above the status bar; h36, pill, bg2 α245, border primary α90, elev-toast, success ✓ plus strong text.
- In: 180 ms, 12 px rise plus fade. Hold 1.6 s. Out: 220 ms fade plus 6 px drop.

**Status bar**
- bg0 α230, top hairline, 11.5 px weak text.
- Each count gets a 6 px dot (amber, orange, violet) and a normal-weight number.
- Shortcut shown as keycaps (r5, hairline, 10.5 px mono).

## F. Micro-interactions

| Interaction | Effect | Duration |
|---|---|---|
| Copy | Row fill flashes primary α70 then settles; edge bar widens 3 → 6 → 3 | 350 ms |
| New clip | Row fades in from −8 px y; cyan line sweeps left to right | 220 ms / 400 ms |
| Delete | Fade plus 12 px x-shift, then height collapse, then remove from model | 140 ms + 120 ms |
| Pin | Glyph scales 1 → 1.35 → 1 with an expanding amber ring | 240 ms |
| Temporary expiry | Danger tint, then the delete sequence | 300 ms |
| Keyboard selection | One shared edge bar slides between rows | 120 ms |
| Tab switch | Content fades with a 6 px slide in the travel direction | 120 ms |
| Filter change | List cross-fade | 100 ms |
| Status count change | Number flashes primary | 400 ms |
| Button or chip press | Press state | 80 ms |

## G. egui notes and pitfalls
1. **Gradients:** build a `Mesh` with four `colored_vertex` calls and `add_triangle(0,1,2)`, `(0,2,3)`. Meshes ignore corner radius. For the rounded CTA, build a triangle fan: centre vertex plus about 8 outline points per corner, each coloured by lerp on x.
2. **Per-row state:** use `ctx.animate_bool_with_time(Id::new(clip_id).with("hover"), hovered, 0.11)`. Key by stable clip id, never by list index. Apply easing to the returned 0..1 yourself, or use the `_and_easing` variant.
3. **Repaint discipline:** `animate_*` requests repaints on its own while in flux. Only time-driven elements (pulse, ring, background, toast hold) need `request_repaint_after`. Never call `request_repaint()` unconditionally.
4. **Paint order:** allocate rows with `ui.allocate_exact_size(vec2(w, 40.0), Sense::click())`, then paint glow, fill and text via the painter. If a glow depends on later layout, reserve a slot with `painter.add(Shape::Noop)` and fill it with `painter.set(idx, shape)`.
5. **Clipping:** `ScrollArea` clips glows. Keep a 6 px inner margin in the list and row blur ≤12.
6. **Types since 0.31:** `Shadow` uses `[i8; 2]` offset and `u8` blur/spread, `CornerRadius` is `u8`, and `rect_stroke` takes a `StrokeKind` (use `Inside`).
7. **Arcs:** there is no arc primitive. Generate points from −π/2 (about one per 1.5 px of arc) and draw with `Shape::line`.
8. **Glass:** there is no backdrop blur. Use translucent fill plus highlight plus border. Fade whole subtrees with `ui.set_opacity(t)` and single colours with `gamma_multiply`.
9. **Delete animation:** keep a `dying: HashMap<Id, f64>` of start times and remove the item from the model only when its animation ends.
10. **Sliding indicators:** record each tab's rect during layout, animate left and width with `animate_value_with_time`, and paint after the tabs.
11. **Reduce motion:** route every duration through one helper that returns 0.0 when the toggle is on. Explicit-time animate calls ignore `style.animation_time`.
12. **Glyphs:** default-font emoji are monochrome and take the text colour. Centre them with `Align2::CENTER_CENTER` in a fixed rect, because widths vary.
13. **Crisp lines:** snap 1 px lines to pixel centres, or they blur on fractional DPI.
