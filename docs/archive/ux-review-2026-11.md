> **Historical (2026-11-24), not maintained.** The design and usability review of the first
> version, which started the roadmap ([ROADMAP.md](../../ROADMAP.md)). Its findings became issues; file
> names and line numbers are those of that day (`src/…` is now `apps/clipcraft/src/…`). See the
> [docs index](../README.md) for current documents.

# ClipCraft design and usability review

Reviewed on 2026-11-24 against `docs/archive/cryo-console-design-2026-11.md` ("Cryo Console"), `docs/archive/redesign-brief-2026-11.md` and `docs/user/privacy.md`. Audience assumed: people who don't program, on macOS, Windows and Linux, in English and Portuguese.

## How this was checked

- **Screenshots.** 80-odd renders of `target/release/clipcraft --screenshot`, each with a fresh `CLIPCRAFT_DATA_DIR`. All screens in English and Portuguese, dark theme, 900×600.
- **Light theme, empty states, minimum window size, dialogs.** The app has no switch for these in screenshot mode (`demo_store` forces dark, `src/views.rs:474`). I built a throw-away copy of the source in the scratchpad with a few extra review-only environment hooks and rendered from that. The repository was not touched.
- **Code reading** for everything a still picture can't show: keyboard handling, deletion, errors, toasts, wording, translation wiring.
- In screenshot mode the welcome dialog still reads the real Clipy preferences file of the machine (read-only), which is why `welcome.png` lists 16 Clipy settings. ClipCraft's own data folder and Keychain items were never opened.
- Screenshot names below (for example `snippets.png`) refer to files in the session scratchpad folder `shots/`. That folder is temporary. The command that reproduces each one is in "Reproducing the screenshots" at the end.
- Nothing here was exercised by hand in a live window. Findings marked **(code)** come from reading the source and should be confirmed with a quick manual try.

## Overall verdict

The visual language is strong and mostly faithful to the spec: the dark palette, the cyan signal colour, the selected-row edge bar, the kind badges and the status bar all read as one product, and the light theme holds up better than most second themes do. The privacy model (temporary items, Secrets in the system vault) is a real differentiator and the Secrets screen explains itself well.

The weak side is usability for the stated audience. The app behaves like a power tool built by and for a keyboard-driven programmer:

- First run teaches nothing about the one thing a new user must learn (copy, press the shortcut, pick), and spends the welcome dialog on importing from Clipy.
- Several actions destroy data instantly with no undo, some of them triggered by keys that normally edit text.
- Layout breaks at the default size on one screen (Snippets) and badly at the minimum size on all of them.
- The preview panel and Settings expose code formatting, regular expressions and search-mode theory at the same level as Copy and Paste.
- Portuguese is well written where it exists, but about 40 visible strings never reach the translator, and two core nouns ("Secrets", "Snippets") are left in English.

None of this needs a redesign. Most items are small, local fixes.

---

## High priority

### H1. Onboarding never explains how to use the app
- **Screen:** Welcome dialog (`welcome.png`, `pt-welcome.png`, `light-welcome.png`).
- **What is wrong:** The dialog has a language picker and then a "Coming from Clipy?" block that takes two thirds of the space: a pre-ticked "Use these 16 settings from Clipy", a scrolling table of raw setting names ("Items shown at the top level 0", "Maximum text length 20"), and instructions for exporting snippets from Clipy. It never says: copy as usual, press ⌘⇧V anywhere, pick an item. It doesn't mention the macOS Accessibility permission (without it, "Paste" only copies, and the explanation is a 1.8-second toast), that the window can be closed and the app keeps running, or that passwords are auto-detected and removed.
- **Why it matters:** Clipy exists only on macOS, so every Windows and Linux user, and most Mac users, see a first screen about an app they never had ("Clipy's settings weren't found on this computer"). The person leaves the dialog knowing nothing about the main gesture. The paste permission is then discovered as an orange error inside Settings → General.
- **Fix:** Make the welcome three short steps: (1) "Copy as you always do. Press ⌘⇧V to get anything back", showing the real shortcut as keycaps with a "Change" link; (2) on macOS only, the paste-permission row with the existing "Ask for permission" button; (3) one line on privacy ("Passwords and card numbers remove themselves after 60 s"). Show the Clipy block only when Clipy's settings file is actually found, collapsed behind "Bring my Clipy settings over". Never show it on Windows or Linux.
- **Where:** `src/onboarding.rs:39-135`.

### H2. Changing "History limit" can erase history while you type **(code)**
- **Screen:** Settings → General, "History limit: 50 items" (`set-general.png`).
- **What is wrong:** The field is an egui `DragValue`, which applies each keystroke (egui 0.37 default `update_while_editing: true`). Any settings change immediately calls `trim()`, which deletes unpinned items above the limit. Raising the limit from 50 to 500 by typing passes through "5" (the minimum), so the history is cut to 5 items before the second digit is typed. Dragging the number left does the same. There is no confirmation and no undo.
- **Why it matters:** The person is trying to keep *more* history and loses almost all of it.
- **Fix:** Call `.update_while_editing(false)` on that field and only trim when the value is committed. If the new limit is lower than the current count, ask first: "This removes the 38 oldest items. Lower the limit?".
- **Where:** `src/settings_ui.rs:204-211` (the `number` helper), `src/settings_ui.rs:329`, `src/settings_ui.rs:281-290`, `src/store.rs:1232-1251`.

### H3. Keys that edit text delete history items while the cursor is in the search box **(code)**
- **Screen:** History.
- **What is wrong:** The History search field is focused whenever the tab opens, and `history_keys` runs every frame without checking for text focus. It consumes forward-Delete (no modifier) and ⌘⌫ (Ctrl+Backspace on Windows and Linux) and removes the selected item. So pressing Delete to fix a typo in the search text, or Ctrl+Backspace to delete a word, deletes a clipboard item instead. No toast, no undo.
- **Why it matters:** Delete and Ctrl+Backspace are everyday text-editing keys on Windows and Linux keyboards. The person loses an item without noticing, because the list just closes up.
- **Fix:** While the search field has text in it, leave Delete and ⌘⌫/Ctrl+Backspace to the text field. In all cases show a toast "Deleted. Undo" (see H5).
- **Where:** `src/app.rs:1267-1277`, `src/app.rs:1359-1371`. Compare `list_keys` at `src/app.rs:1050-1054`, which does check `text_edit_focused()`.

### H4. Snippets screen is clipped at the default window size
- **Screen:** Snippets, 900×600 (`snippets.png`, `pt-snippets.png`, `light-snippets.png`).
- **What is wrong:** The "Shortcut to open this folder" row (label + 140 px recorder + ▾ + ✕) is wider than the 390 px middle column. Its ✕ button is cut in half by the editor panel, and because the row widens the layout, everything below is cut too: the search field has no right edge, row text runs under the editor with no ellipsis ("Thanks for getting in touch! I'll get back to you"), and the shortcut and language tags touch the panel edge. With no folder selected the shorter label fits (`empty-snippets.png`), which confirms the cause. In the editor panel the "Shortcut to paste this snippet" field is cut off at the bottom with no scrollbar showing.
- **Why it matters:** This is the first thing seen on the Snippets tab at the size the app opens at. It looks broken, and the "remove shortcut" button is half hidden.
- **Fix:** Put the label on its own line above the recorder, or shorten it to "Shortcut". Give the row list an explicit width (`ui.set_max_width`) so one wide row can't widen the column. Elide row text with "…" by measured width.
- **Where:** `src/snippets_ui.rs:401-408` (folder), `src/snippets_ui.rs:343-353` (All snippets).

### H5. Deleting is instant everywhere, with no undo, and two hidden delete gestures are on by default **(code)**
- **Screens:** History, Snippets, pop-up, Settings → Advanced (`set-advanced.png`).
- **What is wrong:**
  - A snippet is something the person wrote. The red "Delete" button and ⌘⌫ remove it immediately. Deleting a *folder* asks first, deleting a *secret* asks first, a snippet does not.
  - History items go on ⌘⌫, Delete, the preview's Delete button, the right-click menu, and ⌥⌫ in the pop-up. Only the ⌥-click path shows a toast.
  - "Hold ⌥ Option / Alt to delete it from the history" and "Hold ⇧ Shift to paste it and then delete it" are both on by default. Alt-clicking or Shift-double-clicking a row silently destroys it. These live under Settings → Advanced, where a new user won't look.
- **Why it matters:** A clipboard manager is a safety net. People will not expect a modifier-click to delete, and they can't get the item back.
- **Fix:** One mechanism solves all of it: keep the last deleted item (or snippet) in memory and show a toast "Deleted · Undo" for about 5 seconds. Then turn the two modifier gestures off by default, and give snippets the same two-step confirm that folders have.
- **Where:** `src/snippets_ui.rs:206-208` and `468-473`; `src/app.rs:1029-1048` (`modified_use`), `1359-1371`, `1751-1754`, `2053-2056`; `src/popup.rs:454-458`; defaults at `src/store.rs:502-503`.

### H6. History past the tenth item is folded away, and the arrow keys walk into the folded part **(code)**
- **Screen:** History (`history.png`: "Recent 1 – 10"; `tall-history.png`, a 900×1100 render, shows the closed "▸ Recent 11 – 16" under it).
- **What is wrong:** With more than 10 unpinned items the list is cut into groups of 10. Only the first group is open. "Recent 11 – 20" and later start collapsed. The keyboard order (`self.visible`) still contains every item, so pressing ↓ on item 10 moves the selection to item 11, which is not drawn: the highlight disappears from the list while the preview changes. The header also says "Recent 1 – 10" while the rows under it are numbered 3 to 12, because numbering continues from the pinned items.
- **Why it matters:** With the default limit of 50, four fifths of the history is hidden behind small triangles that look nothing like the "PINNED" header above them. Someone scrolling for a thing copied this morning won't find it. The grouping comes from Clipy's *menu* (where submenus are needed); a scrolling list doesn't need it.
- **Fix:** Show the window's history as one continuous list. Keep the group setting for the menu-bar menu only, where it lives in Settings anyway ("Items per folder"). If grouping stays, open a group when the selection enters it.
- **Where:** `src/app.rs:1563-1590`, `1335-1342`; default `group_size: 10` at `src/store.rs:455`.

### H7. The window breaks below about 840 px wide, but can be shrunk to 620
- **Screens:** All, at the 620×420 minimum (`min-history.png`, `min-pt-history.png`, `min-snippets.png`, `min-pt-general.png`).
- **What is wrong:**
  - Top bar: the "Recording" pill and theme switch are drawn on top of the Secrets and Settings tabs. Settings can't be read or clicked. The real app also has a "Quit" button there (hidden in screenshots), so the overlap starts even earlier, and earlier still in Portuguese ("Configurações").
  - History: the filter chips wrap to three rows and leave room for two list rows. Titles are cut mid-word with no ellipsis ("Order #48213 — tr").
  - Snippets: the middle column shrinks to about 110 px. The folder name field, its delete button and the label draw over each other.
  - Settings: text wraps to three-word lines because the label column keeps its full width.
- **Why it matters:** Small laptop screens, split-screen use and Windows at 150% scaling all land in this range. The "Interface size: Large/Larger" option in Appearance makes it worse, and that option is the one people with poor eyesight will choose.
- **Fix:** Raise the minimum to about 760×480 as a stopgap. Properly: drop tab labels to icons when the bar is tight (the tab icons already exist), move Quit out of the top bar (it is in the tray menu and on ⌘Q), let the filter chips scroll sideways in one row, and collapse the Snippets folder column into a dropdown below about 800 px.
- **Where:** `src/main.rs:43-46`; `src/views.rs:12-103`; `src/app.rs:1500-1519`; `src/snippets_ui.rs:115-119`, `176-181`.

### H8. Errors are shown as green-tick success toasts for 1.8 seconds
- **Screen:** Toast (all screens). `toast.png` shows "✓ Couldn't reach the clipboard" (message forced by a review hook to see the styling).
- **What is wrong:** There is one toast style: a green ✓ and the text, for 1.8 s, not clickable. It is used for "Copied" and also for "Couldn't reach the clipboard", "Couldn't read the secret: …", "That picture is missing", "Couldn't format: …", "This item can't be a snippet", and raw operating-system error text (`e.to_string()` when a backup fails to save). Some failures show nothing at all: a failed snippet export is silent. The toast also sits on top of the last visible list row and hides its text.
- **Why it matters:** A green tick says "it worked". A person who glances at it will paste and get the wrong thing. 1.8 s is too short to read "Copied. To paste for you, allow "ClipCraft" under Accessibility", which is the one message that tells them how to fix pasting.
- **Fix:** Give `toast` a kind (success, info, error). Errors: danger-colour ⚠ icon, stay until dismissed or at least 6 s, plain wording plus what to do next. Scale the hold time with text length. Show a toast when export fails.
- **Where:** `src/app.rs:483-485`; `src/views.rs:148-191`; call sites `src/app.rs:537`, `558`, `561`, `612`, `635`; `src/onboarding.rs:166`; `src/snippets_ui.rs:142-150`.

### H9. Unticked checkboxes, unselected radio buttons and field borders are nearly invisible
- **Screens:** Every Settings page, both themes (`set-popup.png`: "The full ClipCraft window" radio; `set-general.png`: "Start ClipCraft when I log in"; `light-general.png`).
- **What is wrong:** An empty checkbox is a `#121A30` square with a `#223052` edge on a `#0B1020` card. Measured contrast: fill 1.10:1, border 1.45:1. In the light theme the border is 1.31:1. The same hairline is the only edge on text fields, dropdowns and ghost buttons. The accepted floor for control boundaries is 3:1.
- **Why it matters:** On the Pop-up page it is hard to tell there are two options under "Shortcut opens". Off-state checkboxes look like blank space beside a label. People with low vision, a dim laptop screen or sunlight on the display can't see what is clickable.
- **Fix:** Use `hair_strong` at minimum for interactive edges and lighten it (dark: about `#4E65A0`, light: about `#8794B0`, both ≥ 3:1). Give empty checkboxes and radios a visible 1.5 px ring in the `weak` text colour. Keep the faint hairline only for dividers.
- **Where:** `src/views.rs:438-447`; palette `src/theme.rs:38-78`.

---

## Medium priority

### M1. The preview panel puts up to eight buttons in five rows, half of them about code
- **Screen:** History preview (`code.png`, `pt-code.png`, `temp.png`).
- **What is wrong:** For a text item the panel shows Copy, Paste, Pin, Save to Secrets…, Make temporary, "Python ▾" (or "Show as code ▾"), Format, Add to snippets ▾, Delete. They wrap differently for every item type and language, so nothing stays in the same place. "Python ▾" is a language picker with no label. On a temporary item two buttons compete as primary: cyan "Copy" and violet "Save to Secrets…". The content itself starts 400 px down and is cut by the window edge.
- **Why it matters:** Someone who pastes addresses and e-mail text is offered "Show as code" and "Format" on every item, and the thing they came to look at (the text) gets the least room.
- **Fix:** Row 1, fixed: Copy, Paste, Pin, and a "More ▾" menu holding Save to Secrets, Make temporary, Add to snippets, Show as code, Format. Delete right-aligned on the same row as the spec says. Show the code controls inline only when the item is already code. Put the content box directly under the buttons and the details grid below it.
- **Where:** `src/app.rs:1941-2057`.

### M2. "Copy", "Paste" and "Use" are three words for overlapping things, and the main button isn't the default action
- **Screens:** History, Snippets, Secrets, pop-up, hints strip.
- **What is wrong:** The glowing primary button is "Copy" (⌘⏎). Enter and double-click do "Use", which pastes when auto-paste is on (the default). The hints strip calls that "Use (paste)". The right-click menu has "Copy", but it runs the *Use* path, so it pastes and hides the window.
- **Why it matters:** The visually loudest button is the secondary action, and the same word does two different things depending on where it is clicked.
- **Fix:** Make the primary button match Enter. With auto-paste on: primary "Paste" (⏎), secondary "Copy only" (⌘⏎). With it off: primary "Copy". Drop the word "Use". In the context menu, offer both "Paste" and "Copy only" and wire each to the matching path.
- **Where:** `src/app.rs:1941-1948`, `1741-1746`, `1151-1163`; `src/snippets_ui.rs:197-203`; `src/secrets_ui.rs:262-267`.

### M3. The bin inside the search box clears the whole history
- **Screen:** History (`history.png`, top right of the search field).
- **What is wrong:** A bin icon sits at the right end of the search field, exactly where a "clear this field" ✕ normally is. It opens "Clear history?". The spec puts a ⌘F keycap and a ✕ there.
- **Why it matters:** People click the icon at the end of a search box to empty the box. Here it offers to wipe everything. There is a confirmation by default, but that can be turned off in Settings, and then it clears with one click.
- **Fix:** Remove it from the search field. "Clear history…" already exists in the tray menu, the pop-up footer and as a shortcut. If it must be on this screen, put it in a "⋯" menu at the right of the filter chips.
- **Where:** `src/app.rs:1463-1472`.

### M4. The same action has different shortcuts in the window and in the pop-up
- **Screens:** `hints.png` versus `hints-popup.png`.
- **What is wrong:** Pin is ⌘P in the window and ⌥P in the pop-up. Delete is ⌘⌫ versus ⌥⌫. Show/hide (⌘I) and Save to Secrets (⌘S) don't exist in the pop-up. The pop-up preview for a secret has no "Show" button at all.
- **Why it matters:** The pop-up is where people spend their time. Whatever they learn there fails in the full window, and the reverse.
- **Fix:** Pick one set. The window's set (⌘P, ⌘⌫, ⌘I) is the more conventional one. Keep the Maccy-style ⌥ keys as silent aliases if wanted.
- **Where:** `src/popup.rs:393-401`; `src/app.rs:1149-1163`, `1180-1193`.

### M5. The shortcut overlay covers what it labels and cuts its own text
- **Screens:** `hints.png`, `pt-hints.png`, `hints-popup.png`.
- **What is wrong:**
  - The ⌥⌘⌫ and ⌘F badges sit on top of each other and on the bin icon. Row badges cover the "10 min ago" times.
  - In the strip, "Go to History, Snippets, Secrets, S…" is cut (column too narrow). Same in Portuguese.
  - "⌘O Open in Secrets" renders in the mono font as "⌘0", next to a real "⌘1–9".
  - The strip takes the bottom 190 px, so the list it documents shrinks to three rows.
  - On Windows and Linux the trigger is holding Ctrl for 0.6 s. That happens during ordinary Ctrl+C / Ctrl+V while editing a snippet, and the strip pushes the layout up. **(code)**
- **Why it matters:** This overlay is the only place most shortcuts are documented. Half of it is unreadable, and on non-Mac systems it can appear uninvited.
- **Fix:** Wrap long descriptions onto two lines, or shorten ("Go to tab 1–4"). Offset badges so they never overlap each other or text. Write "⌘O" as "⌘ O" with a proportional font for the letter. Add a "Keyboard shortcuts" entry to Settings → Shortcuts that shows the full list as a normal page, and consider "?" or F1 as the trigger on Windows and Linux.
- **Where:** `src/app.rs:1216-1253`; badge painting `src/theme.rs:623-674`.

### M6. Quick pop-up: destructive footer, unlabeled buttons, hard-cut titles
- **Screens:** `popup.png`, `pt-popup.png`, `empty-popup.png`, `light-popup.png`.
- **What is wrong:**
  - "Clear history…" is a permanent footer row, one of only two, in the most-used surface of the app.
  - The two icon buttons at the top right (side panel, expand) have no labels. Tooltips exist, but the pop-up selects on hover and is usually driven by keyboard.
  - Long titles are cut at the pixel with no "…" ("Meeting notes: move the launch review to Thursday 3p"). The last visible row is sliced in half with no fade.
  - "Nothing here yet." is shown both for an empty history and for a search with no results.
  - The preview pane is on the left and the list on the right, the reverse of the main window.
  - With app icons on, a temporary item shows the source app's icon instead of the orange timer badge, and pop-up rows have no countdown. Only the masked title in greyer text hints that it will disappear. **(code)**
  - Snippet search here matches title, folder and description but not the snippet text. The Snippets tab also matches the text. **(code)**
- **Fix:** Move "Clear history…" out of the footer (keep "Settings…" and add "Open ClipCraft"). Use `job.wrap.overflow_character = Some('…')`. Show "No matches for "abc"" when a query is active. Keep a small timer mark on temporary rows whatever the leading icon is. Put the preview on the right, or at least make both views agree.
- **Where:** `src/popup.rs:580-584`, `518-527`, `100-101`, `561-562`, `485-489`, `652-670`, `262-268`.

### M7. Two different section-header styles in one list, and stock widgets mixed with custom ones
- **Screens:** `history.png` (amber "PINNED ───── 2" above a plain "▾ Recent 1 – 10"), `secrets.png`, `dlg` screenshots.
- **What is wrong:** "PINNED" uses the custom header from the spec. "Recent 1 – 10" is egui's stock collapsing header with a different font, an indent guide line and no count. Elsewhere stock and custom controls sit side by side: in Secrets the "Paste" button is 24 px high next to 32 px "Copy" and "Show"; "+ New" in Secrets is a tiny stock button while Snippets uses a square "+" for folders and a labelled "+ New snippet"; number fields are drag-values; the dialogs and the right-click menu are unstyled egui.
- **Why it matters:** The uneven button heights and three different "add" controls make the app feel unfinished, and the person has to relearn where "new" is on each tab.
- **Fix:** One header component for both sections (caps label, hairline, count, optional chevron). Route every button through `ghost_button`/`primary_button`. One "+ New …" pattern in the same place on Snippets and Secrets.
- **Where:** `src/app.rs:1556`, `1579-1582`; `src/secrets_ui.rs:206`, `265`; `src/snippets_ui.rs:124`, `425`.

### M8. Only seven items fit at the default size
- **Screen:** `history.png`.
- **What is wrong:** Rows are 40 px with 8 px between them (2 px explicit + 6 px default spacing; the spec says "row gap 2"). With the search box, chips and two headers, 900×600 shows seven rows. Titles are trimmed by a fixed character count (60), not by the space available, so they are cut early on wide windows and overflow on narrow ones.
- **Why it matters:** The point of the screen is scanning recent copies. Seven is very few.
- **Fix:** Set `item_spacing.y = 0` inside the list so the gap is the specified 2 px (about nine rows). Make "Compact" density reach 32 px rows. Elide by measured width.
- **Where:** `src/app.rs:1611-1614`; `src/views.rs:262-270`.

### M9. Arrow keys work from the History search box but not from the Snippets or Secrets search boxes **(code)**
- **What is wrong:** In History you can type a query and press ↓ and Enter. In Snippets and Secrets, `list_keys` returns nothing while a text field has focus, so after typing in "Search snippets" or "Find by name" the arrows and Enter do nothing until you click a row.
- **Fix:** Let ↑, ↓ and Enter through from single-line search fields on all three tabs.
- **Where:** `src/app.rs:1050-1054`.

### M10. The pin that appears on hover can't be clicked **(code)**
- **Screen:** History rows.
- **What is wrong:** Hovering a row fades in a pin icon at the right. It is only painted. Clicking it selects the row like a click anywhere else.
- **Why it matters:** An icon that appears under the pointer reads as a button. People will click it and conclude pinning is broken.
- **Fix:** Make it a real hit target that toggles the pin (and add a small bin beside it), or don't draw it.
- **Where:** `src/app.rs:1710-1716`.

### M11. Dates are shown as "2026-11-24 20:37" in both languages
- **Screens:** History preview, Secrets, pop-up preview, About (`history.png`, `pt-secrets.png`, `set-about.png`).
- **What is wrong:** One fixed format, `%Y-%m-%d %H:%M`, everywhere.
- **Why it matters:** Brazilian users read 24/11/2026. US users read Nov 24, 8:37 PM. The ISO form looks like a log file.
- **Fix:** "Today 20:37", "Yesterday 20:37", then a short localized date ("24 Nov 2026" / "24 de nov. de 2026").
- **Where:** `src/store.rs:1468-1475`.

### M12. A revealed password stays revealed
- **Screens:** Secrets, History preview.
- **What is wrong:** The spec says "Show" re-masks after 10 s with a countdown ring. In the build, a revealed secret stays visible until you press Hide or select something else, and closing the window with Esc doesn't reset it, so it is still on screen the next time the window opens. The same holds for revealed temporary items. Separately, a secret's value can't be edited: to change a password you must delete the secret and create it again.
- **Why it matters:** The feature exists so a password isn't left on screen. Someone shows a Wi-Fi password to a guest, presses Esc, and it is displayed again at the next ⌘⇧V.
- **Fix:** Re-mask after 10 s (with the ring from the spec) and whenever the window hides. Add "Change value…" to the secret detail.
- **Where:** `src/secrets_ui.rs:252-281`; `src/app.rs:694-700`, `1300-1310`.

### M13. Custom-drawn controls have no accessible names and no visible keyboard focus **(code)**
- **What is wrong:** Tabs, filter chips, history rows, the recording pill, the theme switch, settings navigation and pop-up rows are painted by hand on `allocate_exact_size` rectangles. None sets `widget_info`, so a screen reader gets unnamed "clickable" items and never hears a row's text. None paints a focus state, so pressing Tab moves an invisible focus. Section labels are spelled with spaces ("P I N N E D"), which a screen reader reads letter by letter.
- **Also:** small text is used widely: 8.5 px countdown digits, 10.5 px caps, 11–11.5 px times and status bar. Light-theme secondary text measures 3.96–4.21:1 on its backgrounds and light accent text 3.2–3.8:1 (amber "PINNED", orange "Temporary", green success), all under the 4.5:1 target. Dark-theme text is fine (4.99:1 and up).
- **Fix:** Add `resp.widget_info(|| WidgetInfo::selected(WidgetType::…, true, selected, label))` to each custom control. Paint a 1.5 px primary ring when `resp.has_focus()`. Write "PINNED" normally and use the existing letter-spacing. Darken light `weak` to about `#5A6781` and the light accents by one step. Minimum text size 11 px.
- **Where:** `src/views.rs:45-66`, `339-398`; `src/app.rs:1608-1614`; `src/theme.rs:482-566`; `src/settings_ui.rs:225-244`; `src/app.rs:1556`, `1566`.

### M14. Settings is organised by how the code grew, and speaks programmer
- **Screens:** `set-general.png`, `set-popup.png`, `set-menu.png`, `set-types.png`, `set-exclude.png`.
- **What is wrong:**
  - General opens with "Shortcut opens: The quick pop-up or the full window: see the Pop-up section." A row with no control that sends you elsewhere, and isn't a link.
  - "Copying the same thing" (whether duplicates are saved) is on the *Menu bar* page.
  - "Types" is mostly about code: "Mark what I copy as code", "Default language", "Standard formatter: Indent with 2/4/8 spaces".
  - Pop-up → Search offers "Exact / Fuzzy / Pattern (regular expression) / Mixed" with the note "Tries exact words first, then a pattern, then fuzzy."
  - That search mode is used by the History and Snippets tabs too (`src/app.rs:939`, `1013`), yet it is set on the Pop-up page. The same page gives "Picture height in the list: 40 px" (`tall-popup.png`); offer Small / Medium / Large.
  - Exclude apps has "Ignore text matching" with the example `^\d{6}$`. The "Examples ▾" menu helps, but the page still asks for a regular expression.
  - General has "Remove items older than: 0 days" with the note "0 days = keep until the list is full" (`tall-general.png`). A magic zero meaning "off" should be a checkbox. It is also a live-updating number field like the one in H2, so check that typing "30" doesn't act on "3" first.
  - Menu bar has "Items shown at the top level" and "Maximum text length: 60 characters" (it means how much of each item's first line the menu shows).
  - Privacy's "How it works" talks about the Luhn check, key prefixes (`sk-`, `ghp_`, `AKIA`) and JWT structure.
  - Shortcuts ends with a block of reference text written as key strings: "⏎ · double-click · a click in the pop-up or menu · ⌘1–9 · its own shortcut → copies, and pastes if "Paste automatically" is on." (`tall-shortcuts.png`). It documents behaviour instead of offering a control.
  - Ten sections is a lot for a clipboard tool. "Advanced" holds two dangerous toggles and a reset.
- **Why it matters:** A non-programmer has to read past several things they can't evaluate to find the three settings they want (start at login, how many items, the shortcut).
- **Fix:** Put the shortcut recorder itself at the top of General. Move duplicate handling to General. Fold code options into one collapsed "Code" group at the bottom of Types (or under Advanced). Replace the regex field with the three presets as checkboxes ("Don't save 6-digit codes", "…long numbers", "…anything containing: [word]") and keep the raw pattern box under "Advanced pattern". Rename "Maximum text length" to "Show the first … characters of each item". Rewrite "How it works" as three plain sentences with the technical detail behind a second "Details" expander.
- **Where:** `src/settings_ui.rs:303-306`, `620-630`, `679-740`, `524-544`, `857-895`, `88-119`.

### M15. Settings pages give no sign that they scroll, and About overflows sideways
- **Screens:** every Settings page (`set-general.png`: card cut at "Every hour"), `set-about.png`, `pt-set-about.png`.
- **What is wrong:** The glass card is simply cut by the status bar, with no scrollbar visible and no fade. On About, the row "Not allowed to paste yet: … [Open Accessibility settings]" doesn't wrap, so the card grows wider than the window: the button reads "Open Accessibility sett" and the card's right edge and the fourth stat tile run off screen. At 1200 px wide the text fits but the card's right edge is still outside the window (`big-about.png`), so the card width itself is wrong, not only that row. The action buttons in the status list ("Open Accessibility settings", "Resume") are 16 px-high stock small buttons, the smallest targets in the app. Also on About, "macOS (aarch64)" is shown under the app name.
- **Fix:** Make the scrollbar always visible in Settings (`ScrollBarVisibility::AlwaysVisible`) or add a bottom fade. In `status()`, use `horizontal_wrapped` or put the action button on its own line. Say "macOS, Apple silicon" or leave the architecture to "Copy support details".
- **Where:** `src/settings_ui.rs:263`; `src/about_ui.rs:66-84`, `133-140`.

### M16. Empty states are a single grey sentence
- **Screens:** `empty-history.png`, `empty-snippets.png`, `empty-popup.png` (compare `empty-secrets.png`, which is good).
- **What is wrong:** An empty History shows six filter chips each with "0", the text "Nothing copied yet. Copy some text or a picture in any app." and, in the other pane, "Copy something and it shows up here." Neither mentions the shortcut. Snippets says "Pick a snippet, or press + to make one" (the "+" button makes a *folder*; snippets are made with "+ New snippet"). "No matches." offers no way out and doesn't say a filter is active.
- **Fix:** Reuse the Secrets pattern (icon, one bold line, one helper line). History: "Copy anything. Then press ⌘⇧V in any app to get it back." Hide zero-count chips. Snippets: one message with a primary "New snippet" button. No matches: "Nothing matches "abc" in Images" with "Clear search" and "Show all".
- **Where:** `src/app.rs:1407-1411`, `1536-1548`; `src/snippets_ui.rs:184-186`, `437-446`; `src/popup.rs:561-562`.

### M17. "Recording" is the wrong word, and the pill doesn't look clickable
- **Screens:** top bar, tray menu ("Pause recording"), toasts.
- **What is wrong:** A green dot with "Recording" suggests the microphone or the screen. The pill is styled like a status badge. It is in fact the pause button.
- **Why it matters:** A privacy-minded person seeing "● Recording" in a new app may assume the worst. Someone who wants to pause before copying a password won't know this is the control.
- **Fix:** "Saving copies" / "Paused", with a pause/play glyph in place of the dot on hover. Tray: "Pause saving". Portuguese: "Salvando cópias" / "Pausado".
- **Where:** `src/views.rs:339-366`, `96-99`; `src/tray.rs:296`; `src/app.rs:1137-1140`.

### M18. Confirmation dialogs have no clear safe or dangerous button
- **Screens:** Clear history (`dlg-clear.png`), Save to Secrets (`dlg-secret.png`), Restore factory settings (`dlg-reset.png`).
- **What is wrong:** "Clear history?" has three equal-weight buttons: "Keep pinned, clear the rest", "Clear everything", "Cancel". Nothing marks which is destructive or which is the default. Its body text says "This removes what you copied" without saying it can't be undone or whether the system clipboard is also wiped. In "Save to Secrets", Enter anywhere saves. In the reset dialog the person must type RESET even for the mildest level ("Only the settings").
- **Fix:** Order as Cancel (ghost) … "Clear everything" (danger style) … "Keep pinned, clear the rest" (primary). State "This can't be undone." Require the typed word only for "Everything".
- **Where:** `src/views.rs:194-221`; `src/secrets_ui.rs:76-92`; `src/onboarding.rs:137-182`.

### M19. The welcome dialog applies Clipy's settings on Enter, and reports import errors in green **(code)**
- **What is wrong:** "Use these 16 settings from Clipy" is pre-ticked, and pressing Enter anywhere in the dialog accepts it. On this machine that would import "Maximum text length 20", cutting every menu title to 20 characters, and "Items to remember 3000". If a snippet file can't be read, the error text is shown in the success colour.
- **Fix:** Leave the box unticked, or ask as a separate explicit step. Show import errors in the danger colour with an icon.
- **Where:** `src/onboarding.rs:36`, `104-106`, `111-113`.

### M20. The temporary countdown is a number in 8.5 px type inside an 18 px ring
- **Screen:** History rows with a temporary item (`tall-history.png`, rows 9 and 12); preview (`temp.png`).
- **What is wrong:** The seconds are drawn at 8.5 px. The time can be set up to one hour, and "3600" won't fit inside the ring. The preview shows "Size: 19 characters · 4 words · 1 line" for a masked card number, which describes hidden content.
- **Fix:** Show the ring alone in the row and the time as text beside it ("40 s", "12 min"). Hide the Size row while content is masked.
- **Where:** `src/app.rs:1692-1707`, `2068-2080`.

### M21. Closing the window leaves the app running without saying so **(code)**
- **What is wrong:** With "Closing the window keeps ClipCraft running in the icon" on (the default), the red close button hides the window. Nothing tells the person the first time. The setting's wording ("running in the icon", "Start hidden in the icon") is also odd.
- **Fix:** The first time, show a system notification or a toast before hiding: "ClipCraft is still running. Find it in the menu bar, or press ⌘⇧V." Reword to "Keep ClipCraft running in the menu bar when I close the window".
- **Where:** `src/app.rs:870-878`; `src/settings_ui.rs:373-376`.

---

## Low priority

- **L1. Mixed spelling.** "Behavior" (General) next to "Accent colour", "Colour", "colour swatch" (Appearance, Pop-up). Pick one. `src/settings_ui.rs:307`, `548`, `558`.
- **L2. Theme switch is three bare icons.** The spec says "Auto/Light/Dark". The half-circle for "match system" isn't self-explanatory. Tooltips exist. Consider dropping it from the top bar, since Appearance has the labelled version. `src/views.rs:369-398`.
- **L3. Details grid.** Spec: 88 px right-aligned labels. Built: left-aligned, variable width. `src/app.rs:2062`.
- **L4. "(13 chars)".** Masked text uses the abbreviation "chars", hard-coded in English. Use "13 characters" and translate. `src/store.rs:1578-1580`.
- **L5. Placeholders are unexplained.** "Placeholders: {date} {time} {clipboard}" under the snippet editor. Add a tooltip or make each one a button that inserts it. `src/snippets_ui.rs:303`.
- **L6. By-hand shortcut builder lists raw key names:** "ArrowLeft", "BracketLeft", "Semicolon". Show "←", "[", ";". `src/shortcuts.rs:151-159`.
- **L7. The ▾ beside each shortcut recorder** is an unlabeled 28 px button whose purpose (build the shortcut by ticking boxes) only appears in a tooltip. `src/shortcuts.rs:322`.
- **L8. Status bar** repeats the chip counts and shows the global shortcut as three tiny keycaps. Fine as is. It could carry the paused state, which is otherwise only in the pill.
- **L9. Light theme grid.** The background grid shows through the list area more than in dark and adds noise behind text (`light-history.png`). Lower its alpha in light.
- **L10. "Secret" badge in light theme** is pale violet on pale violet (3.78:1). `src/views.rs:286-295`.
- **L11. Ctrl+Alt+Backspace** is the Clear-history shortcut on Linux. On some X11 setups that combination ends the session. `src/app.rs:1097`, `src/popup.rs:582`.
- **L13. Reduce motion** is a manual checkbox, off by default (`tall-appearance.png`). Follow the operating system's reduce-motion setting on first run. `src/settings_ui.rs:498`.
- **L14. Worth keeping.** Appearance (live preview, density, interface size) and About ("Is everything working?" health list, privacy statements) are the two best pages in Settings. The Secrets empty state is the model for the others.
- **L12. "Stored in: your macOS Keychain"** on the Secrets screen is good. Raw vault errors (`Couldn't save it: {e}`) will be English system text in both languages. `src/secrets_ui.rs:88`.
- **Already known (not re-examined):** ↑↓ glyphs render as boxes on Linux; the Linux `.desktop` file says `Categories=Office`; Exclude apps shows a notice and disables the list on Wayland.

---

## Portuguese wording and translation problems

The Portuguese that exists is natural and consistent ("Fixar", "Tirar do histórico", "Some sozinho em 5s"). The problems are gaps and a few word choices.

### P1. Text that stays in English because it never goes through `t()` (High)
All of these have a translation in `src/i18n_pt.rs` that is never used, or none at all. Seen in `pt-popup.png`, `pt-set-general.png`, `pt-set-shortcuts.png`, `pt-code.png`.

| Where | English shown in the Portuguese interface | Source |
|---|---|---|
| Pop-up footer | "Clear history…", "Settings…" | `src/popup.rs:582-583`, drawn at `:592` |
| Pop-up footer hint (footer off) | "⏎ paste · ⌘⏎ copy · ⌥P pin…" | `src/popup.rs:598-604` |
| Pop-up preview | "Application", "Dimensions", "Size", "First copy", "Last copy", "Copies", "Pasted", title "Secret" | `src/popup.rs:891-925`, `:823` |
| History preview | "196 characters · 20 words · 9 lines" (also English-only plural rule) | `src/app.rs:2071-2078` |
| History preview badges | "Pinned", "Temporary", "Hidden" (`pt-temp.png`: "Número de cartão [Temporary]") | `src/app.rs:1906-1911`; `src/views.rs:286` |
| History empty states | "Nothing copied yet. Copy some text or a picture in any app.", "No matches." | `src/app.rs:1540-1546` |
| Settings → General | "Not allowed to paste yet: switch on "ClipCraft" under Privacy & Security → Accessibility.", "Allowed to paste into other apps" | `src/views.rs:230`, `:235` |
| Settings → Shortcuts | "Show each action's shortcut as a badge on its button", "Show a strip at the bottom listing the screen's shortcuts" | `src/settings_ui.rs:927-928` |
| Settings → Privacy, "How it works" | The whole explainer (three headings, eleven bullet points) | `src/settings_ui.rs:94-117` |
| Settings → Exclude, Examples menu | "Six-digit codes", "Anything with "password"", "Long numbers (10+ digits)" | `src/settings_ui.rs:888-893` |
| Shortcut builder | "⌃ Control", "⌥ Option", "⇧ Shift", "⌘ Command" (acceptable on Mac; "Win" on Windows) | `src/shortcuts.rs:328-334` |
| Search-mode note, pattern field hint, menu picture size | "Finds a pattern, like \d{4} for four digits in a row.", "a pattern, like ^\d{6}$", "tall" | passed through `t()` but no entry in `src/i18n_pt.rs` (`src/settings_ui.rs:542`, `:879`, `:669`) |

A unit test that walks the UI source for string literals passed to `label`, `button`, `checkbox`, `badge`, `RichText::new` and checks each has a `PT` entry would stop this recurring.

### P2. "Saved" is translated twice, and the wrong one wins (High)
`("Saved", "Salvo")` at `src/i18n_pt.rs:32` and `("Saved", "Salvos")` at `:584`. The table is collected into a map, so the later entry wins. The date label on a secret reads "Salvos 2026-11-24" (`pt-secrets.png`, `pt-history.png`). It should be "Salvo em". Give the two meanings different English keys.

### P3. "Excluir apps" reads as "Delete apps" (High)
In Brazilian Portuguese "excluir" is the everyday word for *delete* ("excluir arquivo", "excluir conta"). The section name "Excluir apps", "Escolher apps para excluir" and "Nenhum app excluído" all read as uninstalling applications. Use "Ignorar apps" / "Apps ignorados" / "Escolher apps para ignorar" / "Nenhum app ignorado". The radio labels on the same page already say "Ignorar os apps da lista". `src/i18n_pt.rs:16`, `355-356`, `493`, `548`.

### P4. "Secrets" and "Snippets" are left in English (Medium)
`("Secrets", "Secrets")`, `("Secret", "Secret")`, `("secrets", "secrets")`, `("Snippets", "Snippets")` (`src/i18n_pt.rs:7-8`, `28`, `81`). The result is mixed phrases: "Nenhum secret ainda", "Secret apagado", "Salvar em Secrets…", the field label "Secret" above a password, "3 secrets" in the status bar. For people who don't program, "secret" is a foreign word with no meaning attached. Suggested: tab "Cofre", item "segredo" ("Salvar no Cofre…", "Segredo apagado", "3 segredos"). "Snippets" is more defensible as a loanword, but "Textos prontos" or "Modelos" would be understood by everyone.

### P5. "Gravando" (Medium)
Same problem as "Recording" (M17), stronger in Portuguese: "Gravando" with a dot is what a camera or voice recorder shows. Use "Salvando cópias" / "Pausado"; "Pausar gravação" → "Pausar o salvamento"; "Gravação pausada" → "Pausado: novas cópias não são salvas".

### P6. Smaller wording issues (Low)
- Filter chip "Temporário" is singular beside "Fixados", "Imagens". Use "Temporários". `src/i18n_pt.rs` entry for "Temporary" (it is shared with the badge; split the keys).
- "há 1 d" → "há 1 dia" / "há 3 dias". "há 32s" → "há 32 s".
- "Pausar ou retomar o que você copia" drops the verb: "Pausar ou retomar o salvamento do que você copia". `:73`.
- "{} guardados no {}" builds the article "no" into the sentence. It works for the three real vault names because they happen to be masculine, and breaks for anything else ("3 guardados no só na memória" in `pt-set-privacy.png`, sample data only). Safer: "{} guardados · {}". `src/i18n_pt.rs:397`.
- "{} pastas com {} snippets adicionadas." is wrong for one folder ("1 pastas"). Use "Adicionado: {} pasta(s), {} snippet(s)" or handle plurals.
- "Fechar a janela deixa o ClipCraft rodando no ícone" / "Iniciar escondido no ícone": say "na barra de menus" / "na bandeja".
- "Um guardião de histórico, snippets e secrets da área de transferência." is stiff. "Guarda tudo o que você copia: histórico, textos prontos e segredos."
- "Usar (colar)" inherits the "Use" problem (M2).
- "Privacidade" as the nav label for "Privacy & secrets" hides where secrets settings are. "Privacidade e cofre".
- Dates: see M11 ("24/11/2026 20:37").
- "RESTAURAR" as the word to type is fine. Make sure the comparison ignores accents and case (it uses `eq_ignore_ascii_case`, which is enough for this word).
- The Portuguese filter row wraps to two lines at 900 px ("Secrets 3" alone on the second line, `pt-history.png`), which costs a list row. Shorter labels or hiding zero-count chips fixes it.

---

## Where the build differs from the spec

| Spec (`docs/archive/cryo-console-design-2026-11.md`) | Built | Reference |
|---|---|---|
| Row gap 2 | 8 px (2 + default item spacing 6) | `src/app.rs:1614` |
| Section header: chevron, caps, fading hairline, count, for all sections | Only PINNED. "Recent" is a stock collapsing header | `src/app.rs:1579` |
| Search: ⌘F keycap, ✕ when non-empty | Also a bin that clears history | `src/app.rs:1464` |
| Theme control: 3 segments "Auto/Light/Dark" | Icons only | `src/views.rs:372` |
| Delete: right-aligned | Wraps inline with the other buttons | `src/app.rs:2053` |
| Preview is a glass card (r14, top highlight, shadow) | Flat side panel | `src/app.rs:1401-1405` |
| Details grid: 88 px right-aligned labels | Left-aligned | `src/app.rs:2062` |
| Secrets "Show" re-masks after 10 s with a ring | Stays shown | `src/secrets_ui.rs:268-281` |
| Toast: success ✓ | ✓ used for errors too | `src/views.rs:183` |
| Settings labels in a 160 px column | 200 px (`LABEL_W`), which squeezes controls at small widths | `src/settings_ui.rs:85`, `:183` |
| Ghost pin "appears" on hover | Appears, but isn't interactive | `src/app.rs:1713` |

Animations and micro-interactions (section F of the spec) can't be judged from stills.

---

## What I could not check

- **Anything in motion or interactive:** hover and press states, the sliding tab indicator, copy flash, delete animation, toast timing, pulse, the animated background, reduce-motion.
- **Real keyboard flows.** H2, H3, H5, H6, M9, M10 and M19 come from reading the code. Each needs a one-minute manual confirmation.
- **Windows and Linux rendering.** Everything was rendered on macOS (Apple silicon). Font fallback, Ctrl-based shortcut labels, the tray menu, Wayland notices and high-DPI scaling on those systems were not seen.
- **The native tray / menu-bar menu,** file dialogs, the macOS permission prompt, system notifications.
- **Real data.** All screenshots use the built-in sample store: 18 items, no very long text, no large images, no right-to-left or CJK text, no history of several thousand items.
- **Scrolled content.** Only the top of each Settings page and list is visible in a 900×600 still. Lower parts of Settings were read in code and in taller review renders.
- **The other accent colours, glow levels, density and interface-size options** in Appearance. Only the defaults (Cyan, Normal, Comfortable) were rendered. Contrast numbers are for the default accent.
- **Screen reader output.** M13 is inferred from the absence of `widget_info` calls, not from running VoiceOver, NVDA or Orca.
- **The light theme in a shipped binary.** Light renders came from a scratch build with `demo_store` patched to honour an environment variable. It uses the same palette code, so it should match, but a `CLIPCRAFT_THEME=light` hook in the real binary would make this checkable in future.

## Reproducing the screenshots

Every run used a fresh data folder:

```sh
d=$(mktemp -d "$TMPDIR/ccrev.XXXX")
CLIPCRAFT_DATA_DIR="$d" [VARS…] target/release/clipcraft --screenshot out.png
```

| Screenshot | Variables |
|---|---|
| `history`, `snippets`, `secrets` | `CLIPCRAFT_START_TAB=history\|snippets\|secrets` |
| `set-<section>` | `CLIPCRAFT_START_TAB=settings:<general\|appearance\|popup\|menu\|types\|exclude\|shortcuts\|privacy\|advanced\|about>` |
| `welcome`, `popup`, `picker`, `code`, `popup-desc`, `hints`, `hints-popup`, `record` | `CLIPCRAFT_OPEN_WELCOME=1`, `CLIPCRAFT_OPEN_POPUP=1`, `CLIPCRAFT_OPEN_PICKER=1`, `CLIPCRAFT_SELECT_CODE=1`, `CLIPCRAFT_OPEN_POPUP=1 CLIPCRAFT_POPUP_DESC=1`, `CLIPCRAFT_SHOW_HINTS=1`, `CLIPCRAFT_SHOW_HINTS=1 CLIPCRAFT_OPEN_POPUP=1`, `CLIPCRAFT_TEST_RECORD=1` |
| `pt-*` | the same plus `CLIPCRAFT_LANG=pt` |
| `light-*`, `empty-*`, `min-*`, `temp`, `dlg-*`, `tall-*` | scratch build only (review hooks for light theme, empty store, window size, selecting a temporary item, opening dialogs). Not available in the shipped binary. |

Suggested permanent hooks so these states can be checked without patching: `CLIPCRAFT_THEME=light|dark`, `CLIPCRAFT_EMPTY=1`, `CLIPCRAFT_SIZE=WxH`, `CLIPCRAFT_SELECT=temp|image|secret`, `CLIPCRAFT_OPEN_DIALOG=clear|reset|secret`.
