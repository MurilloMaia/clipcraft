# Slate: adversarial design critique

> **Historical (2026-11-26), not maintained.** A critique of the first draft of the Slate proposal.
> What changed because of it is listed in [README.md](README.md) ("Changes after critique").

Basis: all 95 PNGs in `png/`, the three docs, `tools/tokens.py`, and the live `clipcraft-slate.figcraft`
document read through the FigCraft MCP tools (`open_file`, `inspect_document`, `get_node`, `screenshot`,
`component.list`). Aggregate counts (spacing, radii, type, strokes) come from a read-only scan of every
node on pages 01 to 11. Nothing in the document was changed. All sizes are in points; PNG pixels were
divided by 1.5.

## 1. Verdict

Slate is tidy but not yet elegant: it replaces glow with outlines and ends up with a wireframe that is
boxed, repeated and over-labelled. Every secondary button, field, select, keycap, toast, card and the
pop-up itself carries a stroke, four kind colours plus the accent plus danger are on screen at once, the
same count is printed up to four times, and the same name is printed up to three times in a column. The
token story does not survive measurement: the "4-pt scale" is mostly 10, 6 and 3, seven radii are in use
that are not tokens, every line height is `auto`, the elevation styles are empty and the shadows are raw
hex. Two accessibility claims are false as drawn: the keyboard focus ring is clipped on list rows, and
state is carried by colour alone in 51 places. Selection has two different looks in one sidebar, one of
which is the hover colour. The per-system frames are one Mac layout with three title bars. The dark
accents pass AA by 0.02, which is a rounding error, not a margin. The structure (sidebar, list, detail)
is right; the finish is not.

## 2. Findings

### Critical

#### C1. The keyboard focus ring is clipped on list rows, and its token doubles as "selected"

- **Frame(s):** `01-13-history-keyboard-focus`, `11-09-history-light-effects`, `11-10-history-dark-effects`, `12-02-focus-order-and-targets`, `04-02-appearance`, `05-01-popup-preview` to `05-07-popup-pt`, `00-03-components`
- **What is wrong:** The focused `List row` (node 5340) is 328 wide, exactly the width of its parent `History list`, which has `clip: true`. The ring is a 2 pt `outside` stroke on the row, so its left and right sides are cut off: the PNG shows two horizontal lines with rounded stubs, not a ring. The sidebar ring (node 5239) is not clipped, so the two rings on the same frame differ. Separately, `focus/ring` is bound as the stroke of the selected accent swatch (`Frame 1284`), the selected theme card (`Theme card/Default`) and the pop-up search field in every pop-up frame. A reader cannot tell "has keyboard focus" from "is the chosen option".
- **Why it matters:** The focus ring is a stated constraint and the only focus signal. A ring that loses two sides on the most-used control, and a ring colour that also means "selected", is a WCAG 2.4.7 failure in practice even though the token passes 3:1.
- **Fix:** Inset list rows 2 pt inside the list (`History list` padding `[2, 2, 2, 2]`, rows 324 wide), or remove the clip on the x axis and clip only the scroll axis. Draw the ring as a separate layer at `rect.expand(2)`, 2 pt, radius `control + 2 = 8`, never as the row's own stroke. Reserve `focus/ring` for focus only. Selected swatch: a 2 pt `text/primary` ring with a 2 pt gap plus a 10 pt check glyph in `accent/on-fill`. Selected theme card: 2 pt `accent/fill` stroke plus a 16 pt check badge in the top-right corner. The pop-up search field uses `border/control` at rest and gets the ring only when it truly has focus (it does on open; show one frame without it).

#### C2. Two selection styles in one sidebar, and the child's is the hover colour

- **Frame(s):** every window frame with sub-items: `01-01-history-text` to `01-16-history-narrow-pt`, `02-01-snippets-text` to `02-07-snippets-delete-folder`, `04-01-general` to `04-12-general-pt`, `11-01-history-light` to `11-06-history-high-contrast`
- **What is wrong:** The selected tab (`Nav/History`) uses `bg/selected` with an accent icon. The selected sub-item (`Sub-item/All`) uses `bg/hover` with Medium weight and no bar. `bg/hover` against `bg/selected` is 1.00:1 in Light, 1.03 in Sepia, 1.04 in Forest, 1.10 in Dark: two stacked pills of the same lightness that differ only in hue. The selected child is pixel-identical to a hovered child. The README says "selection has a bar and a weight change"; the child has no bar, and in High contrast it is a 1.39:1 fill with nothing else. Sub-item indents also differ by tab: 36 pt left padding with a 6 pt dot in History, 12 pt with a 16 pt icon in Snippets and Settings, so Settings children line up exactly under their parent's icon and read as siblings.
- **Why it matters:** Navigation is the one pattern the redesign introduces. If "where am I" is ambiguous at both levels in every theme, the sidebar is worse than the tab bar it replaces.
- **Fix:** One selection style, used once. The parent of an open group is not "selected": it gets `text/primary` Medium, an accent icon and no fill. The current child gets `bg/selected`, the 3 x 16 pt `accent/fill` bar at x = 4 (the same `Selection bar` the list rows use) and Medium weight. A tab with no children (Secrets) takes that same treatment itself. Hover is `bg/hover` everywhere and never coincides with selected. Indent every child 28 pt (icon column at 28, label at 52) with a 16 pt icon; drop the dots.

#### C3. The design tokens are not what the document uses

- **Frame(s):** `00-02-type-space-radius`, and every frame on pages 01 to 11
- **What is wrong:** Measured over pages 01 to 11.
  - Spacing: the declared scale is 4, 8, 12, 16, 24. Used auto-layout gaps include 6 (474 times), 10 (414), 2 (158), 3 (137), 14 (27), 5 (15), 1 (14), 20, 30. Used paddings include 10 (2,466 times, the most common non-zero value), 5 (660), 7 (307), 6 (293), 3 (232), 2 (148), 36 (145), 20 (77), 18, 14. The sidebar is `pad 10, gap 2, item pad 10, icon gap 10`; rows are `pad-left 4, pad-right 10`; setting labels sit on a 7 pt top pad.
  - Radii: tokens are 4, 6, 8, 12. In use: 2 (331), 3, 5 (322: thumbnails, swatches, segments), 7 (segmented track), 9, 10 (window, toggle), 16, 22.
  - Type: every text style has `line_height: auto`. 82 text nodes have no style (Inter 12 Semi Bold x 39, Menlo 12 Medium x 27, Menlo 13 x 15, Inter 13 Bold x 1). Group titles use `Body/13 Semi Bold`, not `Heading/14`.
  - Elevation: the three `Elevation/*` effect styles are empty. All 169 window and pop-over shadows are raw `#00000047` / `#00000040`, not bound to `shadow/color`, so the README claim that High contrast draws no shadow, and that Sepia has a warm one, is not true in the file.
  - Metrics: variable `size/sidebar` is 176; the sidebar is drawn at 208 and documented as 208.
  - Row heights: 40 in the window, 36 in the pop-up, 32 for menu items, 34 for pop-up footer rows, 24 and 30 for tray rows; only 40, 32 and 48 are documented.
  - Components: 11 components, no variants and no hover, pressed, disabled or focus states. 173 buttons are detached frames named `Button/secondary` beside 206 real instances. Rows, sidebar items, fields, selects, segments, toasts, dialogs and menus are plain frames. 2,177 of 9,823 frames are named `Frame N`.
- **Why it matters:** The document is the specification for the egui build. A scale that the document itself ignores cannot be implemented, and uneven 2, 3, 5, 6, 7 and 10 pt steps are exactly what makes the frames look slightly off without an obvious reason.
- **Fix:** Pick the scale the UI really needs and bind it: `space/0.5 = 2, 1 = 4, 2 = 8, 3 = 12, 4 = 16, 5 = 20, 6 = 24`. Map 3 to 4, 5 and 6 to 4 or 8, 7 to 8, 10 to 8 (inside controls) or 12 (panel and sidebar insets), 14 to 12 or 16, 18 to 16, 36 to 32. Radii: `2` (bars, slider track), `4` badge, `6` control, `8` card, `12` dialog and pop-up, `full` pill; thumbnails, swatches and segments move from 5 to 4 (segments) or 6 (thumbnails); the segmented track moves from 7 to 8 with segment radius 6 and 2 pt inset. Line heights: 20 / 28, 16 / 22, 14 / 20, 13 / 18, 12 / 16, 11 / 14. Fill the elevation styles and bind their colour to `shadow/color`. Set `size/sidebar` to 208. Add `size/row-popup` or use 40 in the pop-up. Make Button a component set (kind x state x icon), and promote List row, Sidebar item, Field, Select, Segmented control, Icon button, Badge, Toast, Dialog and Menu item to components.

#### C4. State is shown by colour alone in 51 places, and one control is under 32 pt

- **Frame(s):** `06-01-welcome`, `06-02-welcome-clipy`, `06-03-welcome-pt`, `07-01-clear-history`, `07-02-restore-factory`, `07-03-restore-everything-confirm`, `07-11-dialogs-pt`, `01-10-history-paused`, `04-06-exclude-apps`, `03-02-secrets-shown`, every window frame (status bar)
- **What is wrong:** 40 text nodes bound to `state/danger` and 11 bound to `state/success` have no icon beside them: "This can't be undone." in every destructive dialog, "Not allowed to paste yet: ..." and "Allowed to paste into other apps" in the welcome, the lower-case "not a valid pattern" chip, and the "Paused" label in the sidebar. 17 `kind/temporary` texts are in the same state. The README's own rule is "errors have an icon and text". The status-bar keyboard button (`Frame 609`, node 2662) is 28 x 28 because the bar is 28 pt tall; segmented-control segments are 28 pt tall inside a 32 pt track.
- **Why it matters:** These are the two hard accessibility constraints of the brief (not colour alone; controls at least 32 pt). Both are broken on the main screen.
- **Fix:** Prefix every status line with its 16 pt icon in the same colour: `warn` for danger and blocked, `check` for allowed, `info` for neutral. Example copy: "⚠ This can't be undone." / "⚠ Não dá para desfazer."; "✓ Allowed to paste into other apps" / "✓ Pode colar em outros apps"; "⚠ Not a valid pattern" / "⚠ Padrão inválido" (sentence case). Raise `size/status-bar` to 32 and make the keyboard button 32 x 32. Make segments fill the 32 pt track height (track padding 0 on the y axis, 2 on the x axis).

### Major

#### M1. Dark accents pass AA with no margin

- **Frame(s):** `00-05-accents`, `CONTRAST.md`, `11-02-history-dark`, `11-10-history-dark-effects`
- **What is wrong:** With Cyan, Violet, Amber and Rose in Dark, `text/tertiary` on `bg/selected` is 4.52 to 4.54 and `border/control` on `bg/selected` is 3.02 to 3.04 (Emerald 4.66 / 3.11). The tint was chosen as "the strongest mix at which weak text stays at 4.5", so the design sits on the limit by construction. The check does not include glass panels (the selected row is composited over a see-through panel and a grid), the "Soft" to "Strong" glow that sits behind the row, 11 pt text at interface size Small, or egui's text anti-aliasing, all of which lower effective contrast.
- **Why it matters:** 4.52 is not good enough. Any one of the unchecked effects takes it under 4.5, and the pairs affected are the timestamp and row number on the selected row, which is where the eye is.
- **Fix:** Design to 5.0 for text and 3.3 for controls so there is headroom. Either lower the tint one or two steps: Cyan 16 % `#183941` (5.03 / 3.36), Blue 18 % `#293346` (5.17 / 3.45), Violet 18 % `#333046` (5.18 / 3.46), Emerald 14 % `#1B372F` (5.24 / 3.50), Amber 16 % `#3B3324` (5.08 / 3.39), Rose 20 % `#452C39` (5.12 / 3.42); the row keeps its bar and stays 1.38 to 1.44:1 against the window, which is enough because the bar carries selection. Or keep the tints and, on a selected row only, draw metadata in `text/secondary` (6.59 or more) and control borders in `text/tertiary` (4.52 or more). Add both headroom targets to `tools/tokens.py` so the check fails below 5.0 / 3.3 for selected-row pairs, and add a glass-composited `bg/selected` pair.

#### M2. The "NEW" badge in the accents frame is invisible

- **Frame(s):** `00-05-accents`
- **What is wrong:** In all twelve accent cards the badge is a bare text node (`Frame 372` > `NEW`, Caption/11 Medium) filled with `accent-set/on-fill` and no container fill. That is `#FFFFFF` on `#F6F7F9` (1.07:1) in the Light cards and near-black on `#16181D` (1.00 to 1.04:1) in the Dark cards. The `py` badge beside it also lost its tinted container. The real badge (`Badge/new` in `04-08-privacy`) is a 38 x 20 frame, padding `[0, 6]`, radius 4, filled `accent/fill`.
- **Why it matters:** This is the frame that is supposed to prove each accent's text-on-fill pair. The proof element cannot be seen, so the on-fill pair is only shown on the Paste button.
- **Fix:** Wrap both labels in their badge frames bound to the accent set: NEW in a 20 pt high frame, padding `[0, 6]`, radius 4, fill `accent-set/fill`, text `accent-set/on-fill`; `py` in the same frame with fill `accent-set/selected` and text `accent-set/text`. Build them with the same `badge()` function the screens use, so the frame cannot drift again.

#### M3. Too many outlines

- **Frame(s):** all; worst in `02-01-snippets-text`, `02-05-snippets-folder-edit`, `04-07-shortcuts`, `08-01-toasts`, `05-01-popup-preview`, `04-10-about`
- **What is wrong:** `border/control` (a 3.9 to 4.8:1 grey) is on every secondary button, icon button, field, select, keycap, checkbox, toast, the undo pill inside the toast, the keycaps inside that pill, and the whole pop-up window. `02-01-snippets-text` shows 24 dark-outlined boxes at once. Then `border/subtle` adds the sidebar edge, panel edge, title-bar edge, status-bar edge, the "Saving copies" card, the content preview card, every settings group card, eight stat cards nested inside a group card, and section-header rules.
- **Why it matters:** The design removed glow to look calm and replaced it with line noise. Outlines of equal weight flatten hierarchy: the search field, a keycap and the Paste neighbour all shout equally.
- **Fix:** Keep the 3:1 `border/control` only where the boundary is the affordance: fields, selects, checkboxes, radios, switch-off track, secondary and icon buttons. Remove strokes from things that are not controls: keycaps (fill `bg/hover`, no stroke, `text/secondary` label), toasts (fill `bg/raised`, `border/subtle`, pop-over shadow), the undo button inside the toast (text button, no pill), the pop-up window (`border/subtle` plus shadow), the "Saving copies" card (no card, just a row), the content preview (fill `bg/window`, no stroke), settings groups (fill only, see M21), stat cards (no stroke, 1 pt `border/subtle` dividers between cells). High contrast keeps every stroke, as the README already says.

#### M4. Colour is not restrained: kind colours leak into text, headers, dots and tiles

- **Frame(s):** `01-01-history-text`, `03-01-secrets`, `05-01-popup-preview`, `11-04-history-sepia`, `11-05-history-forest`
- **What is wrong:** One History screen shows accent blue (selection, tab, Paste, switch, `py`, status dot), violet (secret tiles, secret titles, sidebar dot, status dot), amber (PINNED header, pin glyphs, dots), orange (temporary tile, countdown, dots), danger red (delete outline, always visible), a gradient thumbnail and a blue swatch. Secret titles are set in `kind/secret`: `#5B3FD6` is 1.01:1 in luminance against `accent/text` and reads as a link; with the Violet accent they are the same colour. The PINNED header is amber while RECENT is grey. In `03-01-secrets` the header, all tiles and all titles are violet, so the colour distinguishes nothing. The kind colours do not adapt to Sepia or Forest and clash there.
- **Why it matters:** Colour that marks everything marks nothing, and coloured titles cost reading contrast for no information the tile icon does not already give.
- **Fix:** Titles are always `text/primary`. Kind is carried by the 24 pt tile and its icon only. All section headers are `text/tertiary`. Sidebar filter dots become 16 pt kind icons in `text/secondary`. Status-bar dots go (see M5). Pin glyphs are `text/tertiary`, amber only in the tile of a pinned-filter row. The delete button is neutral at rest (see M8). Target: accent plus at most one kind tint visible per row, and danger only on hover, focus or confirm.

#### M5. The same number and the same name are printed again and again

- **Frame(s):** `01-01-history-text`, `01-09-history-empty`, `03-01-secrets`, `04-01-general`, `04-03-popup`, `04-05-types`, `04-06-exclude-apps`, `10-02-window-windows`
- **What is wrong:** "18" appears on History, on All, as 2 + 16 in the section headers, and in the status bar; "3 secrets" appears on the Secrets tab, the Secrets filter, the status bar and the `SECRETS 3` header. An empty app prints "0 items, 0 pinned, 0 temporary, 0 secrets" plus four zeros in the sidebar. "ClipCraft" is in the title bar and 60 px lower in the sidebar brand row; on Windows it is there three times with two logos. Settings prints the section name in the sidebar, as the 20 pt page title, then again as the first group title and again as the first row label ("Open ClipCraft / Open ClipCraft", "Pop-up appears / Pop-up appears", "Exclude apps" x 3, "Marked confidential" x 2).
- **Why it matters:** Repetition is the main reason the screens feel busy. Each repeat costs a line or a column and adds nothing.
- **Fix:** Counts live in the sidebar only. The status bar keeps what is unique to it: the "Last copy" line, "Open from any app" with its keys, and the keyboard button; the four count groups stay available in About and in the sidebar, so no information is lost. Hide zero counts. Drop the `SECRETS` header when the list has one section. Remove the sidebar brand row on all systems (the title bar names the app; the app icon stays in About and the welcome). When a group has one setting, drop the row label and let the group title label the control; never repeat the page title as the first group title (rename: "Shortcut" / "Atalho", "Position" / "Posição", "Apps" / "Apps", "Confidential copies" / "Cópias confidenciais").

#### M6. The Snippets middle column is a settings form stacked on a list

- **Frame(s):** `02-01-snippets-text`, `02-02-snippets-code-description`, `02-03-snippets-all-search`, `02-05-snippets-folder-edit`, `02-06-snippets-pt`, `02-07-snippets-delete-folder`, `02-08-snippets-narrow-760x480`
- **What is wrong:** Above the list sit a folder icon, a name field, a delete button, a caption, a shortcut recorder, a "By hand" select, a clear button, a two-line checkbox, a divider, "New snippet" and a search field: 171 pt of chrome before the first row, 294 pt left for rows in a 572 pt column, with Import and Export pinned at the bottom. The editor column beside it has ten more bordered controls. An error (`02-05`) pushes the list down another 62 pt.
- **Why it matters:** The list is the point of the column and it gets half of it. Folder properties are set once; they do not deserve permanent first position.
- **Fix:** Collapse folder properties into one 32 pt header row: folder icon, folder name as a 14 / 20 Semi Bold title (click or F2 to rename in place), its shortcut as a quiet keycap, and a `more` icon button that opens a "Folder" popover holding the name field, the shortcut recorder with "By hand", "Show in the menu-bar menu and the snippets pop-up", Import, Export and Delete folder. Then one row: search field (fill) plus "New snippet". The list starts at about y = 100 instead of 224. Nothing is removed; five controls move one click away.

#### M7. Banners shove the content down and are louder than the content

- **Frame(s):** `01-10-history-paused`, `01-11-history-paste-blocked`, `02-05-snippets-folder-edit`, `03-03-secrets-delete-confirm`, `04-08-privacy`
- **What is wrong:** The paste-blocked banner is 215 pt tall: five lines of text and two stacked buttons in a full `kind/temporary-bg` fill with a 1 pt coloured stroke; the list loses five rows. The paused banner is 76 pt with an accent stroke and a primary button, while "Paused" is also said by the sidebar label (in orange) and by the status bar. The in-place delete confirmations squeeze "Delete snippet? This can't be undone." into a 3-line, 70 pt wide column beside two buttons.
- **Why it matters:** A permanent condition should not cost a third of the list, and the banner is the brightest thing on screen for as long as it lasts.
- **Fix:** One banner component, 40 pt, one line, `bg/surface` fill, 3 pt left bar in the state colour, icon, text, one text button, a chevron to expand. Paused: "Paused. New copies aren't saved." [Resume] / "Em pausa. Novas cópias não são salvas." [Retomar]. Blocked: "macOS is blocking paste. Items are copied; press ⌘V yourself." [Fix…] / "O macOS está bloqueando a colagem. Os itens são copiados; aperte ⌘V." [Resolver…]; "Fix…" expands the three instructions and both buttons in place. In-place confirms: put the question on its own line above a right-aligned button row ("Delete this snippet? You can't undo this." / "Apagar este snippet? Não dá para desfazer.").

#### M8. Primary and danger buttons are overused and inconsistent

- **Frame(s):** `01-10-history-paused`, `01-11-history-paste-blocked`, `03-01-secrets`, `02-01-snippets-text`, `04-10-about`, `04-11-about-update-states`, `01-01-history-text`, `05-01-popup-preview`, `07-02-restore-factory`, `07-03-restore-everything-confirm`
- **What is wrong:** Up to three filled accent buttons are visible at once (Resume or Ask for permission, New secret, Paste). "New secret" is primary; "New snippet" is secondary. "Resume" is primary in the banner and secondary in About. Delete has four forms: a red-outlined icon at the far right (History, pop-up), a red-outlined labelled button at the far right (Snippets), a red-outlined labelled button in the middle of the panel (Secrets), and it turns into an icon while its confirm is open. The red outline is on screen permanently. "Restore" is danger-outline in `07-02` and danger-fill in `07-03`.
- **Why it matters:** A primary button means "the one thing to do here". Three of them mean nothing, and a permanent red box trains people to ignore red.
- **Fix:** One filled accent button per window: Paste (or the dialog's confirm). Everything else is secondary. "New secret" and "New snippet" are both secondary with a plus icon. Delete is always a 32 pt icon button at the trailing end of the action row, neutral stroke and `text/secondary` glyph at rest, `state/danger` stroke and glyph on hover, focus and while confirming; its name comes from the tooltip and the accessible name. Dialog confirm buttons for destructive actions are always danger-fill; never switch style between two states of one dialog.

#### M9. Row and panel anatomy drift between the window, the pop-up and the tabs

- **Frame(s):** `01-01-history-text`, `02-01-snippets-text`, `03-01-secrets`, `05-01-popup-preview`, `05-03-popup-snippets-description`, `01-15-history-pt`
- **What is wrong:** Window rows: number, tile, title, [pin], [badge], time. Pop-up rows: [app icon], tile, title, [badge], shortcut, [pin]; secrets have no app icon so the tile floats in the second column. The trailing column is ragged: pin at x = 499 or 518, badge at 493, times from 37 to 56 pt wide, so nothing lines up down the list. The title becomes Medium when selected, which changes truncation ("...the laun…" becomes "...the la…" beside a badge, and differs between `01-01` and `01-12`). The detail header to action row gap is 12 in History and Secrets but 10 in Snippets (the Paste button jumps 2 pt when you change tab: y = 121 against 119). Panel padding is 16 in the window and 14 in the pop-up; the title is 16 in the window and 14 in the pop-up. Metadata is "Copied / Used / Size / Application" in the window and "Application / First copy / Last copy / Copies / Size" in the pop-up for the same item.
- **Why it matters:** The pop-up and the window are the same list. Different anatomy makes them feel like two apps and makes the columns impossible to scan.
- **Fix:** One row: [index or shortcut, 20 pt, right-aligned, tabular figures] [tile 24] [title, fill] [badge slot] [pin slot 16] [time, 56 pt, right-aligned]. Empty slots keep their width. The pop-up uses the same row with the app icon drawn as a 12 pt overlay on the tile's corner instead of a separate column. Weight never changes on selection. One panel spec for both: padding 16, gap 12, title 16 / 22 Semi Bold. One metadata vocabulary: "Copied", "Last used", "Times used", "Size", "From" / "Copiado", "Último uso", "Vezes usado", "Tamanho", "Origem".

#### M10. Prose is set in a monospace face

- **Frame(s):** `01-01-history-text`, `02-01-snippets-text`, `05-06-popup-shortcuts`, `04-02-appearance`
- **What is wrong:** The preview of a plain-text item ("Meeting notes: move the launch review...") and the body of a plain-text snippet ("Thanks for getting in touch!") are Menlo 12. Row numbers are Menlo 11. The setting "Show copied text in a monospace font in previews" is drawn checked.
- **Why it matters:** Menlo for sentences reads as a terminal, wraps earlier (three lines for 81 characters) and fights Inter in the same panel. Mono should signal "this is code or an exact string".
- **Fix:** Default the setting to off for the Text kind. Mono only for Code, Colour codes, shown secrets, shortcut templates (`{date}`) and regex fields. Plain text previews use Body 13 / 18. Row numbers use Inter 11 with tabular figures.

#### M11. The type hierarchy is flat and most text sits at the floor

- **Frame(s):** `00-02-type-space-radius`, `04-01-general`, `04-08-privacy`, `01-01-history-text`
- **What is wrong:** Six heading-like styles sit within 9 pt of each other: 20 SB, 16 SB, 14 SB, 13 SB, 12 SB (unstyled), 11 SB overline. A settings group title is 13 Semi Bold directly above 13 Regular labels, so groups do not read as groups without their boxes. Of 5,629 text nodes on the screen pages, 2,228 are 11 pt, the legal minimum; 11 pt `text/tertiary` is used for helper text that people must read (permission steps, privacy explanations, the Wayland limitation). Sub-items are 12 pt against 13 pt tabs, a 1 pt difference that reads as an error, not a level.
- **Why it matters:** Hierarchy made of weight alone needs boxes to prop it up (M3, M21). Long instructions at the minimum size in the weakest colour are the least readable text in the app.
- **Fix:** Five steps with real jumps: Title 20 / 28 SB (page), Heading 15 / 20 SB (group and panel titles; replaces 16 and 14), Body 13 / 18 (Regular, Medium), Label 12 / 16, Caption 11 / 14. Drop 13 SB and 12 SB as headings. Sidebar children are Body 13 like their parents; indent and icon show the level. Helper text that carries instructions is Label 12 `text/secondary`; Caption 11 `text/tertiary` is only for timestamps, counts and units.

#### M12. The shortcut overlay moves, collides and gets clipped

- **Frame(s):** `01-12-history-shortcut-overlay`, `05-06-popup-shortcuts`, `10-05-keys-and-fonts`
- **What is wrong:** The README promises "buttons keep their width while ⌘ / Ctrl is held". In list rows and tabs the badge is an in-flow child that replaces the number or count: it is 26 to 29 pt wide where the number was 16, so tile and title shift 10 to 13 pt right and the title re-truncates. On the detail actions the badges are absolute, 17 pt tall, and "⌘⏎" and "⌘P" sit 3 pt apart, while "⌘⌫" overhangs into the panel padding. "⌥⌘P" straddles the top edge of the Saving card and overlaps the Settings row. In the pop-up the "^Space" badge is drawn under the search field and reads "^Spacc"; on Windows "Ctrl+Space" is cut the same way and "Ctrl+1" badges are 43 pt wide accent slabs. The strip sets every key in accent colour, so four columns of blue tokens compete with the selection and the primary button.
- **Why it matters:** The overlay exists to teach shortcuts. Layout shift on a held key is a flicker on every ⌘ press, and clipped labels teach nothing.
- **Fix:** Reserve the space. Rows always have the 20 pt leading slot; the overlay swaps the digit for a keycap of the same slot width showing only the digit ("1"), with one legend in the strip ("⌘ + number pastes that row" / "⌘ + número cola a linha"). Tabs keep their count; the badge is absolute at the trailing edge. On buttons, badges are absolute, centred on the top edge, 16 pt tall, and never wider than the button; if they would be, show the last key only and put the full chord in the strip. Give badges a z-order above fields. Strip keys are `text/primary` Medium in neutral keycaps (see M3); the description column is `text/secondary`.

#### M13. It is a Mac layout with three title bars, and it is not quite a Mac app either

- **Frame(s):** `10-01-window-macos`, `10-02-window-windows`, `10-03-window-gnome`, `10-04-window-kde`, `09-01-tray-macos`, `09-02-tray-windows`, `09-03-tray-linux`, `07-01-clear-history`, `04-04-menu-bar`, `04-06-exclude-apps`, `04-09-advanced`, `01-01-history-text`
- **What is wrong:**
  - macOS: modifier order is wrong and inconsistent. Recorded shortcuts read "⌘⇧V", "⌘⇧B", "⌘⌥R", "⌘⌥S" while the shortcut list reads "⇧⌘S", "⇧⌘F", "⌥⌘P"; Apple's order is ⌃ ⌥ ⇧ ⌘. The hint says "Enter to paste" where the key is Return and the rest of the UI shows ⏎. Mac frames carry other systems' words: "(⌘/Ctrl + number)", "Hold ⌥ Option / Alt", "The menu-bar / tray icon", "Hold ⌘ (Ctrl on Windows and Linux)", and the "Linux, Wayland:" note in Exclude apps. Emoji (📌 ⏱ 🔒) appear inside setting labels beside line icons.
  - Windows: the only changes are the caption bar and keycap words. Radii stay 6 / 8 / 12 (Fluent: 4 control, 8 overlay), dialogs keep Cancel on the left of the confirm with no Windows order, and the brand is shown three times. In the Windows pop-up the same chord is "Ctrl+Alt+Backspace" in the footer and "Alt+Ctrl+Backspace" in the strip.
  - GNOME / KDE: same body under a header bar. In `10-04-window-kde` the three-column shortcut sheet breaks: "Ctrl+Alt+Backspace" ends 18 px from "Clear history...", and descriptions wrap to three lines ("Make temporary / keep").
  - Dialogs use one button order everywhere, and not even one: Cancel is alone at the far left in `07-01` to `07-03` and grouped at the right in `07-04` to `07-10`.
- **Why it matters:** "Native on all three systems" is the stated reason for the redesign. Shortcut glyph order and button order are the first things a platform-literate user notices.
- **Fix:** One formatter for chords: macOS ⌃⌥⇧⌘ then key; elsewhere Ctrl+Alt+Shift+key. Per-system strings resolved at build time, never "X / Y" in the UI: "Return to paste" (mac) / "Enter to paste"; "Hold ⌥ to delete it from the history" (mac) / "Hold Alt to..."; "The menu-bar icon is showing" (mac) / "The tray icon is showing". Show the Wayland note only on Linux. Replace emoji in labels with the line icons. Button order token: macOS and GNOME `[Cancel] [Confirm]` right-aligned with the confirm last; Windows and KDE `[Confirm] [Cancel]` right-aligned; a third, safer action (Clear everything) sits at the far left on every system. Radius tokens per system: control 6 (macOS, GNOME), 4 (Windows, KDE). On Windows and Linux the shortcut sheet is two columns with a 96 pt minimum key column.

#### M14. Design notes are drawn as product copy

- **Frame(s):** `04-02-appearance`, `04-03-popup`, `04-05-types`, `05-04-popup-minimal`
- **What is wrong:** Helper-text slots contain notes to the reviewer: "New. Optional colour themes. Default follows Theme...", "each one passes AA (see 00-05-accents)", "This frame is drawn with all three on: the glow on the selected row, the Copy button and the focus ring...", "Choices: At the pointer · Under the menu-bar icon · ...", "Choices: Never, 1 s, 2 s, 3 s, 5 s.", "Choices: Keep it as temporary · Don't save it · ...", and the pop-up's first line "Search field off: just start typing. Typed so far: "meet"". Spelling flips between "Color theme" (label) and "colour themes" (helper) in one card.
- **Why it matters:** A reader cannot tell which lines ship. It also inflates every card by one to three lines and makes the settings look wordier than they are.
- **Fix:** Move reviewer notes to annotations outside the window, as `01-07` and `01-08` already do. Show option lists as an opened menu beside the frame. Ship copy: under Colour theme, "Sepia, Midnight, Forest and High contrast use their own colours." / "Sépia, Meia-noite, Floresta e Alto contraste usam cores próprias."; in the pop-up with the search field off, show the typed text as a 20 pt filter chip ("meet ✕") and filter the list. Pick one spelling for the English UI ("color", matching the app's existing strings).

#### M15. Three overlapping theme controls, and the non-default themes are under-designed

- **Frame(s):** `04-02-appearance`, `11-02-history-dark`, `11-03-history-midnight`, `11-04-history-sepia`, `11-05-history-forest`, `11-06-history-high-contrast`, `11-08-components-all-themes`
- **What is wrong:** "Theme" (Match system / Light / Dark), "Color theme" (Default + 4) and "Accent color" (6) interact invisibly: choosing Midnight makes Theme and Accent do nothing, with no disabled state. The selected theme card and accent swatch are marked with the focus colour (C1). In Dark, Midnight, Forest and High contrast the primary fill is a pastel or neon with dark text (`#7DB0FF`, `#22E4FF`, `#5FD9A3`, `#FFD60A`) and is the brightest object on screen; in Midnight the cyan Paste button and switch recreate the glow the redesign set out to remove. The danger fill `#FF8093` is pink and reads as decorative, not dangerous. In Sepia the selected row (`#EBD9B0`), the hover fill (`#E3D6BD`, 1.03:1) and the pinned badge (`#F3E2B8`) are one colour; violet and orange kind tints sit on tan. In High contrast the selected row is navy with white text and a yellow bar, and the accent only appears as fills.
- **Why it matters:** Six themes that each need an explanation line are a liability, and "calm" does not survive the dark fills.
- **Fix:** One control, one grid of seven cards: System, Light, Dark, Midnight, Sepia, Forest, High contrast ("Sistema, Claro, Escuro, Meia-noite, Sépia, Floresta, Alto contraste"). Accent sits under it and is disabled with a caption when the theme has its own ("This theme has its own accent." / "Este tema tem sua própria cor."). All three settings keep their stored values, so nothing is removed. Dark fills: keep the AA-forced light fills but shrink their area: the switch-on track and checkbox use `accent/fill`, the primary button keeps it, and nothing else is filled. `state/danger-fill` in Dark, Midnight and Forest moves to `#FF6B6B` (dark text 6.58:1; 5.18:1 on `bg/raised`; 4.43:1 on `bg/selected`), leaving `state/danger` text at its current value. Sepia: re-pick `bg/selected`, `bg/hover` and `kind/pinned-bg` so that each pair differs by at least 1.08:1 in luminance (today 1.03 and 1.09), and remap the kind tints to earth hues for that theme. Midnight: a less saturated, darker-leaning cyan than `#22E4FF` for `accent/fill`. Every new value must go through `tools/tokens.py` before it is adopted; no value here is exempt from the 4.5 / 3.0 check.

#### M16. Dialogs have five widths and no fixed structure; the welcome does not fit the smallest window

- **Frame(s):** `06-01-welcome`, `06-02-welcome-clipy`, `06-03-welcome-pt`, `06-04-still-running`, `07-01-clear-history` to `07-10-shortcut-by-hand`
- **What is wrong:** Dialog widths are 420, 440, 460, 470 and 540 for the same kind of content. Title icons change colour by whim (red triangle, red bin, violet lock, blue info, blue ban). The welcome is 555 to 684 pt tall; the supported narrow window is 480, and the window frame in `06-02` had to grow to 790 to show it. It holds a language switch, three steps, a status line, two buttons, two paragraphs of caption, a disclosure and two footer buttons: nine text styles in one sheet. The "by hand" popover wraps its four modifiers three plus one, has no Cancel, and covers the fields it edits.
- **Why it matters:** Dialogs are where people decide to destroy data; inconsistency there costs trust. A first-run sheet that overflows the minimum window is a bug on day one.
- **Fix:** Two widths: 400 (confirm) and 480 (form or picker). Structure: title 15 / 20 SB with no icon, body 13 / 18, optional status line with icon, button row. The welcome becomes three pages inside a 480 x 400 sheet (1 Shortcut and language, 2 Paste permission, 3 Privacy and Clipy import) with page dots and Back / Next ("Voltar" / "Avançar"), last page "Start using ClipCraft" / "Começar a usar o ClipCraft"; "Skip" stays on every page. Popover: modifiers in one row of four in platform order, footer `[Cancel] [Use this shortcut]`, anchored below the row it edits.

#### M17. Empty, loading and error states are a template, and some are missing

- **Frame(s):** `01-08-history-no-match`, `01-09-history-empty`, `02-04-snippets-empty`, `03-04-secrets-empty`, `05-05-popup-empty-nomatch`, `07-09-app-picker`
- **What is wrong:** Seven empty states are the same 48 pt accent-tinted rounded square with a 16 pt icon, a bold line and a grey line. Two of them appear side by side (`02-04`: "Make a folder to start." next to "No snippets here yet"; `01-08`: no matches next to "Nothing selected"). Punctuation is random: "Make a folder to start." and "Nothing here yet." and "No matches." have full stops; "Nothing copied yet", "No secrets yet", "No snippets here yet" do not. The window says "Nothing copied yet" and the pop-up says "Nothing here yet." for the same state. No frame shows a loading state (the app picker lists 158 applications; history load; update check has one) or a list-level error (database unreadable, keyring locked).
- **Why it matters:** Empty states are the first screen a new user sees. A stock tile says "template". Missing loading and error states get improvised in code.
- **Fix:** One empty state per window: when the list is empty the detail panel is hidden and the message is centred in the remaining width. No tinted tile: a 24 pt line icon in `text/tertiary`, Heading 15, one line of Body in `text/secondary`, one action. Titles without full stops, bodies with: "Nothing copied yet" / "Nada copiado ainda"; "No matches" / "Nenhum resultado"; "No folders yet" / "Nenhuma pasta ainda"; "No secrets yet" / "Nenhum secret ainda". Add frames: app picker loading (six skeleton rows at 36 pt, `bg/hover`, no shimmer under Reduce motion), history loading, "Couldn't open the history" with [Try again] / "Não foi possível abrir o histórico" [Tentar de novo], and "The system vault is locked" with [Unlock…] / "O cofre do sistema está bloqueado" [Desbloquear…].

#### M18. Portuguese: half-translated terms, mixed sample data, uneven tone

- **Frame(s):** `01-15-history-pt`, `01-16-history-narrow-pt`, `02-06-snippets-pt`, `02-09-snippets-narrow-pt`, `03-05-secrets-pt`, `04-12-general-pt`, `05-07-popup-pt`, `06-03-welcome-pt`, `07-11-dialogs-pt`
- **What is wrong:**
  - "Secrets" is left in English and then inflected as a Portuguese noun: "Novo secret", "Privacidade e secrets", "O secret continua salvo em Secrets", field label "Secret", header "SECRETS", "3 secrets". Either it is a proper name (then never "o secret") or it is translated.
  - "Tirar do histórico" is colloquial beside "Apagar", "Limpar", "Remover itens"; "Só copiar" is spoken register beside formal labels.
  - "Enter para colar" under a ⌘ keycap; on a Mac the key is Return.
  - Relative times: "há 32 s" with a space, "40s" without, "1m 00s", "60 s".
  - "Igual ao sistema" for Match system (the system setting is called "Automático" on macOS and "Usar configuração do sistema" on Windows).
  - Sample data is half-localised: "Número de cartão" and "Imagem 320 × 200" are translated, "Meeting notes", "Order #48213", "Bank card", "Thanks", "Signature" are not; folders are "Respostas / Carimbos" in the sidebar of `02-06` but "Replies" in the name field, the chip and the Folder select of the same frame, and "Replies / Stamps" in `02-09`. The app name "Notes" stays English ("Notas").
  - "Ignorar apps" names the section while the dialog says the list is of apps to exclude.
- **Why it matters:** The Portuguese frames exist to prove the layout and the tone. Mixed data hides truncation problems (Portuguese titles are longer) and the half-translated product noun looks unfinished.
- **Fix:** Decide the noun. Recommended: translate it. "Segredos" (tab, filter, header), "Novo segredo", "Privacidade e segredos", "Salvar em Segredos…", "O segredo continua salvo em Segredos. Ao copiar um segredo, ele nunca entra no histórico." If the brand name must stay, write "Secrets" only as the place name and "item secreto" / "valor" for the thing. Other strings: "Remover do histórico"; "Copiar sem colar" for Copy only (roughly twice the width of "Só copiar"; the 308 pt action row has the room, and in the 300 pt narrow panel the button is already an icon; confirm with real font metrics); "Return para colar" on macOS; one time format with a non-breaking space ("há 32 s", "40 s", "1 min 00 s"); "Automático (sistema)"; "Apps ignorados". Localise all sample content in the pt frames ("Anotações da reunião: adiar a revisão…", "Pedido nº 48213", "Cartão do banco", "Obrigado", "Assinatura", "Notas").

#### M19. English microcopy: odd phrases, three unit styles, uneven punctuation

- **Frame(s):** `02-01-snippets-text`, `04-07-shortcuts`, `01-05-history-temporary`, `03-02-secrets-shown`, `03-03-secrets-delete-confirm`, `08-01-toasts`, `04-07-shortcuts`, `05-01-popup-preview`
- **What is wrong:** "By hand" is the label of a select next to every recorder and is opaque until opened. "Keep it (not temporary)" explains itself in brackets. "Delete for good" sits beside "Delete snippet", "Delete folder", "Remove them", "Lower the limit", "Clear everything". Units: "32s ago", "40s", "8 s", "60 s", "1m 00s", "1 d ago", "2 s". "(21 characters)" is in brackets for no reason. Toasts end with a full stop or not at random ("Couldn't import that file." against "Couldn't reach the clipboard"). The "Using an item" card is prose written in symbols: "⏎ · double-click · a click in the pop-up or menu · ⌘1–9 · its own shortcut → copies, and pastes if...". The pop-up's secret shows "First copy Today 10:18 / Last copy Today 10:08" (last before first).
- **Why it matters:** Copy is most of this interface. Inconsistent units and verbs make it feel assembled, not written.
- **Fix:** "By hand" becomes a 32 pt icon button (`keyboard`) with tooltip "Type the shortcut" / "Digitar o atalho"; the popover title matches. "Keep" / "Manter" (tooltip: "Stop the countdown and keep this item"). Destructive verbs: Delete for single things ("Delete secret" / "Apagar segredo"), Clear for the history, Remove for list membership. One unit style: number, thin non-breaking space, unit ("32 s ago", "40 s", "1 min", "1 d ago"). "21 characters" without brackets. Toasts never end with a full stop. Replace the "Using an item" paragraph with a three-row table (Action / Keys and clicks): "Paste" / "Copy only" / "Open a folder". Fix the sample dates.

#### M20. Motion is not specified

- **Frame(s):** `README.md` ("Limits of this proposal"), `04-02-appearance`, `08-01-toasts`, `01-05-history-temporary`, `01-12-history-shortcut-overlay`
- **What is wrong:** "Hover, press and motion are not drawn; the timings of `docs/archive/cryo-console-design-2026-11.md` can stay." Those timings were written for a glowing top-tab UI. The new design adds things that move and have no spec: sidebar groups opening, the 208 to 52 pt rail collapse, the shortcut strip pushing the window content up by about 150 pt, banners expanding, the detail panel changing kind, the countdown bar, the toast, the in-place confirm, the moving grid. Toast durations are given (1.6 s, 4 s, 6 s) but not their entrance, exit or stacking. "Reduce motion" names "pulses or slides" that are never defined.
- **Why it matters:** Unspecified motion is implemented as either none or whatever is easy, and the strip resize on every ⌘ hold is exactly where jank will show.
- **Fix:** A motion table in the README and a frame on page 00. Tokens: `motion/fast 90 ms`, `motion/base 140 ms`, `motion/slow 220 ms`, easing `cubic-bezier(0.2, 0, 0, 1)` for enter and move, linear for the countdown. Hover and press: fill cross-fade, fast. Selection: fill and bar fade, fast; no slide. Sidebar group open: height, base. Rail collapse: width, slow, labels fade in the first 90 ms. Detail panel content: cross-fade, fast. Banner and in-place confirm: height plus fade, base. Toast: fade plus 8 pt rise, base in, fast out; new toasts replace, never stack. Shortcut strip: appears after a 300 ms hold, overlays the bottom of the list (does not resize it), fade, fast. Countdown: linear width; last 10 s changes colour once, no pulse. Reduce motion: all durations 0 except opacity at 90 ms; grid still; countdown steps once per second.

#### M21. Settings pages are stacks of bordered cards with an unstable grid

- **Frame(s):** `04-01-general` to `04-10-about`, `04-12-general-pt`
- **What is wrong:** Every group is a white card (radius 8, `border/subtle`, padding 16) on the grey window, 14 pt apart, with bordered controls inside and, in About, eight bordered stat cards inside a card. Content padding is `[18, 24, 24, 24]`. The label column is 190 pt with a 16 pt gutter, but many rows ignore it: checkboxes start at the card edge, "Show the first [60] characters of each item", "Show pictures [40] wide × [18] tall" and "Anything containing: [...]" are inline sentences that put fields at arbitrary x positions. Helper text is sometimes under the control (x = 455), sometimes at the card edge (x = 249), sometimes under a checkbox label (x = 275). Checkbox rows pitch at 38 pt, radio rows at 32. Recorder rows with a clear button are 60 pt narrower than rows without, so the "By hand" selects are ragged (x = 1181 against 1241 px). The content has no maximum width. `04-08-privacy` opens with a 290 pt documentation card ("How it works") before the first control, and holds "Updates", which is not privacy.
- **Why it matters:** Settings are ten of the fourteen destinations. A wall of cards with three left edges is what "template-looking" means.
- **Fix:** No cards. Groups are separated by 24 pt of space and a Heading 15 title; rows inside a group are separated by nothing, or by a 1 pt `border/subtle` rule only in long lists. Content column: max width 600, padding 24, left-aligned. Two alignments only: label column (200 pt) plus control column, and full-width checkbox rows whose box sits at the label column's left edge. Helper text always sits under the thing it explains, at that thing's left edge, Label 12 `text/secondary`. Inline sentences become label plus field plus unit ("Characters shown per item" [60]; "Picture size" [40] × [18] pt). Reserve the clear-button slot on every recorder row. Row pitch 40 for every control type. Move "How it works" behind a "How ClipCraft spots sensitive text" disclosure at the foot of the page, closed by default ("Como o ClipCraft detecta texto sensível"). Keep "Updates" where the app has it but title the group "Network" / "Rede" so its place on the privacy page makes sense.

#### M22. Iconography: reused metaphors, uneven strokes, a dot that pretends to be an icon

- **Frame(s):** `00-04-icons`, `04-01-general`, `01-14-history-narrow-760x480`, `02-01-snippets-text`, `01-01-history-text`, `04-04-menu-bar`
- **What is wrong:** The sheet says "1.5 pt stroke"; `check` is 2.0, `x`, `minus` and `square` are 1.0, `app` is 1.2. "Settings" and "Advanced" use the same sliders icon, eight rows apart in one list. The three-line `menu` icon means "Menu bar", "All snippets" and the narrow filter button, and `text` is the same icon with a short last line. `palette` reads as a speech bubble. `{}` is both the Code kind and the Format button; `</>` is Snippets, so a code snippet shows `{}` in a `</>` list. The URL kind uses `external`, which elsewhere means "opens another place". History filters use 6 pt coloured dots where every other sub-item has an icon. In the rail the app logo is an accent-filled 22 pt tile directly above the selected tab and looks like the active item; the pause control is a bordered button showing a green pause glyph, which is the action, coloured like a state. The emoji twin set is "kept as a setting but not drawn".
- **Why it matters:** Icons are the only label in the 52 pt rail. Two identical icons in one list and one icon with three meanings make it unusable there.
- **Fix:** All strokes 1.5 at 16 pt (check may be 1.75 inside the 18 pt checkbox only). Advanced: `wrench` or a `flask`. Menu bar: a `window` with a highlighted top edge. All snippets: `stack`. Filter button: a funnel. Appearance: `sun` half-filled (light and dark), or a brush. Format: a `wand` or "indent" glyph. URL kind: a `link` chain. Filters get the kind icons (text, image, pin, timer, lock). Rail: remove the logo; the pause control becomes a switch-like state button showing a filled dot when saving and `pause` in `kind/temporary` with a tooltip when paused. Draw the emoji set in one frame or state that it reuses today's glyphs unchanged.

#### M23. The pop-up spends its space on chrome and hides its main action

- **Frame(s):** `05-01-popup-preview`, `05-02-popup-compact`, `05-03-popup-snippets-description`, `05-06-popup-shortcuts`, `11-07-popups-all-themes`
- **What is wrong:** The pop-up is the product, and of its 478 pt height the tab row takes 40, the search 40 and a three-row footer 103 (Clear history..., Open ClipCraft, Settings...), leaving 267 pt for seven rows; the eighth is cut mid-row. "Clear history..." is the first footer item, one arrow-down from the last row. The preview panel has Show, Pin / Unpin, Save to Secrets and Delete but no Paste and no Copy only, the two things the pop-up is for. The whole pop-up has a dark `border/control` outline plus a shadow, the search field has a permanent 2 pt accent ring, the preview toggle is accent-filled and the selected row is accent-tinted: four blue frames in a 380 pt list. The shortcut strip is four lines of run-on text.
- **Why it matters:** Against Raycast, Maccy or the Windows clipboard panel this is slow to scan and heavy to look at, and the destructive action is the easiest footer target.
- **Fix:** Header: one 40 pt row with the search field (fill), then the History / Snippets segmented control and the two view buttons. Footer: one 32 pt bar with three text buttons in this order: "Open ClipCraft", "Settings…", and at the far right "Clear history…" / "Abrir o ClipCraft", "Configurações…", "Limpar histórico…" (check the three Portuguese labels against the 360 pt row at Label 12; if they do not fit with 8 pt gaps, "Limpar histórico…" moves into a `more` menu at the far right). That returns 111 pt, three more rows. Size the list to whole rows. Preview panel action row: [Paste] primary, [Copy only], then the existing buttons. Outline `border/subtle`. The strip becomes two columns of key plus label, at most six entries, the rest behind "All shortcuts…".

### Minor

#### m1. Export artefacts in the PNGs

- **Frame(s):** `04-02-appearance`, `04-07-shortcuts`, `04-08-privacy`, `04-10-about`, `10-04-window-kde`, `11-07-popups-all-themes`, `11-08-components-all-themes`, `09-02-tray-windows`, `10-05-keys-and-fonts`, every window frame
- **What is wrong:** Tall frames end in a black band; `11-07` and `11-08` have black margins and a pale strip between rows; `09-02` has a white strip on top; `10-05` is cut by a grey band at the right; in every window frame the 44 pt window shadow runs past the 40 pt frame padding into a white margin.
- **Why it matters:** These are the images people will judge the proposal by.
- **Fix:** Frame padding 64 (shadow offset 18 + blur 44), clip the frame, export with the frame fill, one background per export.

#### m2. Selection changes font weight

- **Frame(s):** `01-01-history-text`, `00-03-components`
- **What is wrong:** The selected row's title goes from Regular to Medium, so its width and truncation point change as the selection moves.
- **Why it matters:** Text that reflows under the cursor reads as jitter.
- **Fix:** Keep Regular; the fill and bar are enough (and both are non-colour signals together with the accessible "selected" state).

#### m3. The hint line under the search field is permanent

- **Frame(s):** `01-01-history-text` and all History frames
- **What is wrong:** "↑ ↓ move · Enter to paste" takes 23 pt above the list on every visit.
- **Why it matters:** It teaches once and then costs half a row forever.
- **Fix:** Move it into the status bar's free middle, where "Last copy..." already appears, shown while the list has focus: "↑ ↓ to move, Return to paste" / "↑ ↓ para mover, Return para colar".

#### m4. Keycaps inside the search field

- **Frame(s):** `01-01-history-text`, `00-03-components`
- **What is wrong:** Two bordered 20 pt keycaps ("⌘", "F") sit inside a bordered field, 3 pt apart.
- **Why it matters:** Boxes in a box at the first focal point of the screen.
- **Fix:** One borderless hint, "⌘F" in `text/tertiary` Label 12, hidden once the field has text.

#### m5. "Saving copies" is a card, and "paused" is said three times

- **Frame(s):** `01-01-history-text`, `01-10-history-paused`
- **What is wrong:** The switch sits in a 40 pt bordered, filled card (radius 8, padding `[0, 8, 0, 10]`) at the sidebar foot. When paused, the label turns orange, a banner appears and the status bar says "(paused)".
- **Why it matters:** The card is the only bordered box in the sidebar and draws the eye to a setting that is nearly always on.
- **Fix:** A plain 32 pt sidebar row: label, switch, no card, with a 1 pt `border/subtle` rule above. Paused: the row label reads "Paused" with a `pause` icon in `text/primary`, plus the one-line banner (M7); drop the status-bar suffix.

#### m6. Toasts are pills in pills

- **Frame(s):** `08-01-toasts`, `08-02-toast-undo-in-context`
- **What is wrong:** The undo toast is a 44 pt pill (radius 22, dark stroke) holding a 32 pt pill (radius 16, dark stroke) holding two stroked keycaps. It is centred on the window, so it straddles the list / detail divider. Success toasts last 1.6 s, including the long "Saved "Bank card" to Secrets".
- **Why it matters:** Three nested outlines for one word, placed on a seam.
- **Fix:** One 36 pt toast, radius 8, `bg/raised`, `border/subtle`, pop-over shadow, anchored bottom-centre of the list column. Undo is a text button with a quiet "⌘Z" hint. Duration: 1.6 s plus 50 ms per character over 12, capped at 4 s.

#### m7. Segmented control: a stroked chip inside a filled track

- **Frame(s):** `04-02-appearance`, `05-01-popup-preview`, `06-01-welcome`
- **What is wrong:** The selected segment is `bg/surface` with a dark `border/control` stroke, radius 5, inside a radius 7 track; unselected segments have no boundary at all.
- **Why it matters:** The selected option looks like a separate button dropped on a bar.
- **Fix:** Track radius 8 with a 1 pt `border/control` stroke on the track (that is the control boundary); selected segment radius 6, `bg/surface`, card shadow, Medium weight and a 12 pt check glyph before the label so it is not fill alone.

#### m8. The slider has no value

- **Frame(s):** `04-02-appearance`, `04-08-privacy`
- **What is wrong:** "Glass panels" is a bare 180 pt slider; "Delete themselves after" pairs the slider with a "60 s" field. Thumb radius 9, track radius 2.
- **Why it matters:** Two slider patterns on two pages; one gives no feedback.
- **Fix:** Always slider plus a 56 pt value field ("50 %"); end labels "Solid" / "Clear" ("Opaco" / "Transparente").

#### m9. The Appearance preview does not show the real controls

- **Frame(s):** `04-02-appearance`
- **What is wrong:** The sample has "Copy / Pin / Delete" buttons; the app's detail row is "Paste / Copy only / pin / more / delete". The sample card has a dark outline and the grid shows through it.
- **Why it matters:** A preview that differs from the product previews nothing.
- **Fix:** Render three real rows and the real action row with the same builder functions.

#### m10. Update and health states use the wrong signs and an off-grid button

- **Frame(s):** `04-11-about-update-states`, `04-10-about`
- **What is wrong:** "No update information is published yet." and "Automatic update checks are off." carry a green success tick. "Ask for permission" starts at x = 133 px while everything else in the card starts at 86. "Open the release page" is a filled primary in a settings page.
- **Why it matters:** A tick on "checks are off" tells people it is fine when it is a choice they may not remember making.
- **Fix:** `info` icon in `text/secondary` for both. Align the button to the text column (x = 122 px, the same as the message). "Open the release page" is secondary with an `external` icon.

#### m11. The error chip in Exclude apps

- **Frame(s):** `04-06-exclude-apps`
- **What is wrong:** "not a valid pattern" is lower case, has no icon, sits in a danger-tinted chip, and is shown under `^\d{6}$`, which is valid. "Or type its name:" ends in a colon and floats mid-row.
- **Why it matters:** The one drawn validation error is wrong twice.
- **Fix:** Show it under an invalid sample (`^\d{6`), as a status line: "⚠ Not a valid pattern: missing }" / "⚠ Padrão inválido: falta }", and give the field a `state/danger` stroke. Make "Add by name" its own labelled field.

#### m12. About: stat cards and bullet walls

- **Frame(s):** `04-10-about`
- **What is wrong:** Eight bordered stat tiles in a 3-3-2 grid inside a bordered card, then three bullet lists of 4 to 7 lines each. The About item also carries the update dot, so two dots show in the sidebar.
- **Why it matters:** The longest page in the app is mostly static text.
- **Fix:** Stats as one two-column definition list (label left, number right, tabular figures), no tiles. "Your privacy" and "Beyond a classic clipboard manager" collapse behind disclosures. One dot, on About only.

#### m13. Tray menu details

- **Frame(s):** `09-01-tray-macos`, `09-02-tray-windows`, `09-03-tray-linux`, `09-04-tray-states`
- **What is wrong:** Pinned rows are unnumbered and the pinned secret shows a lock, so only one of the two pinned rows shows a pin. Numbering starts at the third row. The Windows and Linux menus keep the Mac's 12 pt radius. "Pause saving" with a tick (paused state) reads as "pausing is on" only if you think twice.
- **Why it matters:** The tray menu is the most-used surface for some users.
- **Fix:** Put a "Pinned" header above pinned rows so the pin does not need an icon. Paused state label: "Resume saving" / "Retomar gravação" with no tick. State in the README that radius and row height come from the system.

#### m14. Secrets list rows and the one-section header

- **Frame(s):** `03-01-secrets`, `03-02-secrets-shown`
- **What is wrong:** Rows show only a name; the trailing column is empty except for one pin. `SECRETS 3` is a header over the only section. The footer note "They are stored in your macOS Keychain, not in ClipCraft's files." starts with a pronoun whose noun is the header.
- **Why it matters:** The list looks unfinished beside History.
- **Fix:** Trailing "Last used" time in the shared row slot. No header. Note: "Secrets are stored in your macOS Keychain, not in ClipCraft's files." / "Os segredos ficam no Keychain do macOS, não nos arquivos do ClipCraft."

#### m15. "Show as" and the unlabeled `{}` button in the snippet editor

- **Frame(s):** `02-01-snippets-text`, `02-08-snippets-narrow-760x480`
- **What is wrong:** A 32 pt `{}` icon button sits beside "Show as" with no label; it is Format. The template chips (`{date}`, `{time}`, `{clipboard}`) are accent mono text in stroked boxes after "Insert:".
- **Why it matters:** An icon identical to the Code kind icon, unlabeled, next to a language select.
- **Fix:** A labelled secondary button "Format" / "Formatar", disabled for plain text. Chips: no stroke, `bg/hover` fill, `text/primary` mono.

#### m16. Detail metadata column is too tight for Portuguese

- **Frame(s):** `01-16-history-narrow-pt`, `05-07-popup-pt`, `03-05-secrets-pt`
- **What is wrong:** The label column is fixed at 84 pt with a 10 pt gap. "Primeira cópia" fills it almost completely and "Guardado em" leaves about 10 pt; any longer label ("Última utilização", a larger interface size, a fallback font a few percent wider) truncates or collides with the value.
- **Why it matters:** The constraint is that labels fit in Portuguese with slack.
- **Fix:** Label column 104 pt, gap 12, in both languages.

#### m17. Layer hygiene in the document

- **Frame(s):** whole `.figcraft` file
- **What is wrong:** 2,177 frames named `Frame N`; raw hex on the traffic lights, app-icon placeholders and swatches (expected), but also on 13 icon strokes (`#FFFFFF`).
- **Why it matters:** The file is meant to be inspected through tools; names are the interface.
- **Fix:** Name every auto-layout frame by role in `tools/ui.py` (`Header`, `Actions`, `Label column`); bind the 13 strokes to `accent/on-fill`.

#### m18. The narrow window drops information silently

- **Frame(s):** `01-14-history-narrow-760x480`, `01-16-history-narrow-pt`, `04-13-settings-narrow`
- **What is wrong:** The status bar loses "temporary" and "secrets" with no overflow; "Copy only" becomes an icon with no visible name; the filter becomes "≡ All ▾" using the menu icon.
- **Why it matters:** Small, but the narrow window is where truncation rules get tested.
- **Fix:** With M5 the counts are gone from the bar anyway. Filter button: funnel icon plus the filter name and its count ("All 18").

## 3. Top changes for elegance

In order of effect per unit of work.

1. **Cut the outlines (M3) and the cards (M21).** Strokes only on real inputs and buttons; keycaps, toasts, cards, the pop-up edge and the Saving card lose theirs; settings groups become space plus a heading.
2. **One selection style, one hover style (C2), and a focus ring that is whole and means only focus (C1).**
3. **Say each thing once (M5).** Counts in the sidebar only, no brand row, no repeated page / group / row titles, no zero counts.
4. **Take colour out of text (M4, M8).** Titles and headers neutral, kind shown by the tile only, delete neutral at rest, one filled accent button per window.
5. **Make the token scale true (C3).** Rebind every gap, padding and radius to the corrected scale, give every text style a line height, fill the elevation styles.
6. **Five type steps with real jumps (M11), and no mono for prose (M10).**
7. **One row anatomy and one panel spec for window and pop-up (M9), with fixed trailing slots so times and pins align.**
8. **Give the list its space back.** Folder properties into a header popover (M6), one-line banners (M7), a one-row pop-up footer and Paste in the pop-up preview (M23), hint line into the status bar (m3).
9. **Platform manners (M13).** Correct chord order per system, per-system strings instead of "X / Y", per-system button order and control radius.
10. **Headroom and restraint in the dark themes (M1, M15).** Selected-row pairs at 5.0 / 3.3 or better, a redder danger fill, one theme grid instead of three interacting controls; then write the motion table (M20) so the calm survives implementation.
