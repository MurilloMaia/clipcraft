> **Historical (2026-11-24), not maintained.** The brief given to an AI design assistant for the
> first redesign. Its answer was ["Cryo Console"](cryo-console-design-2026-11.md), which the
> "Slate" design ([docs/specs/slate.md](../specs/slate.md)) replaced in 0.6. Kept as a record; see the
> [docs index](../README.md) for current documents.

You are a senior product/UI designer. Design an INTERACTIVE, FUTURISTIC visual redesign for a desktop clipboard manager called "ClipCraft", built with Rust + egui 0.37 (immediate-mode GUI; custom drawing via egui::Painter: rects with rounded corners, strokes, circles, lines, text, meshes for gradients, shadows via egui::epaint::Shadow; animations via ctx.animate_bool / ctx.animate_value_with_time and ctx.input(|i| i.time); hover/click responses). No external assets, no images, no custom fonts (default egui fonts only, emoji glyphs available).

Current screens (window ~900x600, min 620x420):
1. Top bar: small clipboard logo + "ClipCraft", text tabs History / Snippets / Secrets / Settings with an underline on the active tab; right side: "● Recording" toggle (green dot) and theme button (Auto/Light/Dark).
2. History tab: left = search field, filter chips (All, Text, Images, Pinned, Temporary, Secrets), a list of rows (number, kind glyph ¶/🔒/⏱/thumbnail, one-line title, right side time "5 min ago", pin 📌, orange countdown pill "⏱ 40s" for temporary items), grouped in collapsible "Recent 1 – 10" sections plus a "PINNED" section. Right = preview panel (title, badges, buttons Copy/Paste/Pin/Save to Secrets/Make temporary/Delete, details grid, monospace content box).
3. Snippets tab: 3 columns (folders / snippet list / editor).
4. Secrets tab: list of named secrets (🔒) + detail (masked value, Show/Copy/Paste/Pin/Delete).
5. Settings tab: left section list (General, Menu bar, Types, Exclude apps, Shortcuts, Privacy & secrets, Advanced, About), right form with right-aligned labels.
6. Bottom status bar: "17 items · 2 pinned · 2 temporary · 3 secrets" and "Open from any app with ⌘⇧V".
Also a toast that appears at the bottom ("Copied").

Deliver a precise, implementable design spec (max ~1400 words), organised as:
A. Concept (2-3 sentences) and mood.
B. Dark theme palette (hex): background layers, panels, glass surfaces, borders, text (strong/normal/weak), primary neon accent, secondary accent, semantic colours (pinned, temporary/danger, secret, success). Plus a light-theme variant palette (brief).
C. Shape & spacing tokens: corner radii, paddings, row heights, stroke widths, glow/shadow definitions (offset, blur, spread, colour+alpha).
D. Background: a subtle animated element that stays cheap (e.g. slow drifting grid / scan line / gradient) — describe exactly how to draw it with egui painter and how fast it moves; must not distract and must respect a "reduce motion" toggle.
E. Component specs with interaction states (idle / hover / active / selected) and animation timings: top bar + animated sliding tab indicator; recording indicator (pulse); search field (focus glow); filter chips; history rows (hover lift/glow, selected neon edge bar, kind glyph badges, temporary countdown drawn as a circular progress ring instead of a pill, secret rows styling); section headers; preview panel (glass card, primary button with gradient + glow, secondary ghost buttons); toast (slide+fade); settings nav (active item with neon bar); status bar.
F. Micro-interactions list (copy flash on the row, delete fade-out, etc.) feasible in immediate mode, each with a duration.
G. A short list of egui implementation notes/pitfalls (e.g. how to draw a horizontal gradient with a Mesh, how to animate per-row with ctx.animate_bool_with_time keyed by id, keep repaint only while animating).
Be concrete with numbers. Plain text/markdown only.
