# ClipCraft 0.4.3 feature inventory, mapped to the new design

> **Historical (2026-11-26), not maintained.** The feature inventory of ClipCraft 0.4.3, used to
> check that the Slate redesign lost nothing. Where it and the code disagree, the code wins.

This list was made from the code (`src/*.rs`, the string table in `src/i18n_pt.rs`, `README.md`,
`CHANGELOG.md`, `design/*.md`) and from `--screenshot` renders of today's app. Each line says
where the feature lives in the new design ("Slate"). Frame names are the PNG names in this
folder, without `.png`. Nothing is removed. Where something moved, the "Change" column says so.

Legend for "Where": a frame name such as `01-01-history-text`, or a part of every frame
("sidebar", "status bar").

Revised after the design critique (`CRITIQUE.md`; every change is listed in `README.md`, "Changes
after critique"). Controls that moved behind a pop-over, a menu or a disclosure are marked "moved",
with the frame that shows where they went.

## 1. Window structure and navigation

| Feature today | Where in the new design | Change |
|---|---|---|
| Four tabs in a top bar: History, Snippets, Secrets, Settings | Sidebar (every `01`–`04` frame) | Top tabs become a left sidebar with sub-items (filters, folders, settings sections); it is an icon rail at narrow widths (`01-14-history-narrow-760x480`) |
| "Saving copies" / "Paused" pill in the top bar (click to pause, `⌥⌘P`) | Sidebar row "Saving copies" with a switch (`01-01-history-text`, paused in `01-10-history-paused`); a state button in the rail (dot = saving, pause glyph = paused; `01-14-history-narrow-760x480`) | A real switch with a text label, so the state is not colour only. Paused shows a pause icon and the word |
| Status bar: counts of items, pinned, temporary, secrets; "Open from any app" + shortcut | Counts: sidebar (History, and its filters All / Pinned / Temporary / Secrets, each with its count: `01-01-history-text`) and About → "Your library right now" (`04-10-about`). "Open from any app" + shortcut: status bar of every main-window frame | Moved: the four counts were printed in the sidebar and again in the status bar; they now live in the sidebar only (zero counts are hidden). The bar keeps a 32 × 32 keyboard button that opens the shortcut strip |
| "Last copy: from {app} — saved / not saved (reason)" message | Status bar, left (`01-01-history-text`, `01-10-history-paused`, variants in `08-01-toasts`); when there is no message the same place shows the key hint "↑ ↓ to move, Return to paste" | Same bar |
| Dot on Settings tab and beside About when an update is out | Dot on Settings while another tab is open (`00-03-components`); inside Settings the dot is on About only (`04-10-about`, states in `04-11-about-update-states`) | One dot at a time |
| "NEW" badge on Privacy & secrets | The "NEW" badge beside the section title (`04-08-privacy`) | The badge sits at the title: it did not fit beside "Privacidade e secrets" in the sidebar |
| Window minimum size, narrow layout at 760×480, chips scroll with ‹ › | `01-14-history-narrow-760x480`, `01-16-history-narrow-pt`, `04-13-settings-narrow` | Sidebar collapses to a rail; the filters become one pop-up button (funnel icon, filter name and its count: "All 18") |
| Closing the window keeps ClipCraft running; one-time "ClipCraft is still running" hint with "Got it" | `06-04-still-running` | Same |
| Dock icon hidden while hidden (macOS) | Setting in `04-01-general` | Same |
| Global shortcuts unavailable / tray icon couldn't be created messages | Banner style of `01-11-history-paste-blocked`; error toast in `08-01-toasts` | Same |

## 2. History

| Feature today | Where | Change |
|---|---|---|
| Search field with hint "Search history · ↑ ↓ move · Enter to paste/copy", `⌘F`, clear (✕), Esc clears then hides | Field: `01-01-history-text`, clear button in `01-08-history-no-match`. Hint: status bar ("↑ ↓ to move, Return to paste"; Enter on Windows and Linux, `10-02-window-windows`) | Moved: the hint line left the list header for the status bar; `⌘F` is a quiet text hint inside the field |
| Search modes: Smart, Exact words, Letters in order (fuzzy), Pattern (regex); highlight matches (colour / underline / off) | Setting in `04-01-general` and `04-03-popup`; highlight shown in `01-08-history-no-match`, `05-01-popup-preview` | Same |
| Filter chips All, Text, Images, Pinned, Temporary, Secrets with counts; shown only when they have items | Sidebar, under History (`01-01-history-text`; focused in `01-13-history-keyboard-focus`; chosen in `01-08-history-no-match`) | The chips become sub-items of History in the sidebar, so they fit in Portuguese. In the narrow window they are one "All ▾" button beside the search field (`01-14-history-narrow-760x480`) |
| Sections PINNED and RECENT with counts | Section headers "Pinned" and "Recent" in `01-01-history-text`; their counts are in the sidebar (Pinned 2, All 18) | Counts moved to the sidebar |
| Row: number, kind badge, title, language badge, pin, time; picture thumbnail; colour swatch for colour codes; source-app icon (pop-up) | `01-01` … `01-06`; pop-up rows with the app icon on the tile corner in `05-01-popup-preview` | One row anatomy for window and pop-up: index, tile, title, badge, pin slot, time. Titles are never coloured |
| Item kinds: plain text, text shown as code (21 languages), picture, colour code, hidden item (card number / password / secret key), temporary item with countdown, secret (name only) | `01-01-history-text`, `01-02-history-code`, `01-03-history-image`, `01-04-history-colour`, `01-05-history-temporary`, `01-06-history-secret` | Same |
| Preview panel: title and kind badges, content, details (Copied, Used, Size in characters · words · lines, picture dimensions, Application) | Detail panel in `01-01` … `01-06` | Same content; labels are now Copied, Last used, Times used, Size, From (one vocabulary for window and pop-up) |
| Paste (copy, step aside, paste into the app in front), Copy only, Pin / Unpin, Delete | Action bar in `01-01` | Same |
| More ▾: Save to Secrets…, Make temporary / Keep it (not temporary), Add to snippets ▸ (folders, New folder…), Show as code ▸ (Plain text, Detect automatically, languages) | `01-07-history-more-menu`; "Keep" and "Save to Secrets…" as buttons in `01-05-history-temporary` | "Keep it (not temporary)" is now "Keep" with a tooltip |
| Code: language menu, Format (JSON, SQL, brace languages, others), "Formatted / Already tidy / Couldn't format" messages | `01-02-history-code`; messages in `08-01-toasts` | Same |
| Picture: preview, name (rename), size | `01-03-history-image` | Same |
| Hidden item: masked, Show / Hide (`⌘I`), masked again after 10 s ("Hidden again in {} s"), "Removes itself in {}" with a bar; red in the last 10 s | `01-05-history-temporary` | Same |
| Secret in history: name only, Show, Open in Secrets (`⌘O`), Remove from history ("The secret itself stays saved in Secrets"), Stored in | `01-06-history-secret` | Same; "Open in Secrets" is a link beside "Remove from history" so both fit on one line |
| Use an item: Enter, double-click, `⌘1–9`; `⌘⏎` / `⌘`-click copies only; hold ⌥ to delete it after, ⇧ to paste and delete | Keys in `01-12-history-shortcut-overlay`; settings in `04-09-advanced` | Same |
| Delete with Undo toast (`⌘Z`), "Restored", "Couldn't bring it back" | `08-02-toast-undo-in-context`, `08-01-toasts` | Same |
| Clear history… (`⌥⌘⌫`), keeps pinned or clears everything | `07-01-clear-history` | Same |
| Empty state: "Nothing copied yet" with the global shortcut | `01-09-history-empty` | One centred message; the detail panel is hidden while the list is empty |
| No matches: "Nothing matches “{}”", "Nothing matches “{}” in {}", "Nothing in {}", "Show all" | `01-08-history-no-match` (the other wordings are listed beside the window) | Title "No matches", then the sentence, one action |
| Paused banner / state | `01-10-history-paused` | One-line banner with a "Resume" text button |
| "Pasting is blocked by macOS" banner: Ask for permission, Open Accessibility settings, the two help lines | `01-11-history-paste-blocked`: one-line banner with "Fix…"; the opened banner with the three lines and both buttons is drawn beside the window | Moved: the steps and the two buttons are one click away ("Fix…") |
| Shortcut badges on buttons and the strip at the bottom while ⌘ / Ctrl is held | `01-12-history-shortcut-overlay` | Same |
| Keyboard focus ring, Tab order (sidebar and filters → search → rows with pin and bin → actions) | `01-13-history-keyboard-focus`, `12-02-focus-order-and-targets` | Same |
| Sort history by last used / time copied / most used | Setting in `04-01-general` | Same |
| (new) Loading and error states of the list | `01-17-history-loading`, `01-18-history-error` | Added |

## 3. Snippets

| Feature today | Where | Change |
|---|---|---|
| Folders list with count, "All snippets", New folder (`⇧⌘N`), each folder's shortcut shown | Sidebar, under Snippets (`02-01-snippets-text`, Portuguese in `02-06-snippets-pt`); in the narrow window a pop-up button above the list, whose menu lists the folders (`02-08-snippets-narrow-760x480`, `02-09-snippets-narrow-pt`) | The folder column becomes sub-items of Snippets in the sidebar. Each folder shows its snippet count on the right and its shortcut on a second line (today it shows one or the other) |
| Folder header: rename, delete folder (asks again in place: "Delete folder" + Cancel), shortcut to open this folder (record, "By hand ▾", remove), "In the menu and pop-up" switch | Header row of the list (folder name, its shortcut as keycaps, ··· button) in `02-01-snippets-text`. The ··· button opens the "Folder" pop-over with the name field, the recorder, "Type the shortcut", "Show in the menu-bar menu and the snippets pop-up" and Delete folder: open, recording and with the already-used error in `02-05-snippets-folder-edit`; the delete question in `02-07-snippets-delete-folder`; the "All snippets" pop-over beside `02-03-snippets-all-search` | Moved behind the ··· button, so the list gets the column. "By hand ▾" is the keyboard icon button "Type the shortcut" |
| Snippet list: New snippet (`⌘N`), Search snippets ("Search all folders"), number, kind, title, first line, shortcut, language badge, picture snippets | `02-01`, `02-03-snippets-all-search` | Same |
| Editor: Paste, Copy only, Delete (asks again in place), Title, Shortcut to paste this snippet, Description (shown in the pop-up), Folder (move), Show as (code language), Format, text box, Insert: date / time / clipboard placeholders | `02-01-snippets-text`, `02-02-snippets-code-description`; the delete question in `02-10-snippets-delete-confirm` | Same; Format is a labelled button (unavailable for plain text) |
| Import… (ClipCraft .json or Clipy .xml), Export… | "Folder" pop-over (`02-05-snippets-folder-edit`, `02-07-snippets-delete-folder`, beside `02-03-snippets-all-search`); Import… also in `02-04-snippets-empty` | Moved into the folder pop-over |
| Empty states: "Make a folder to start", "No snippets here yet", "Pick a snippet…" | `02-04-snippets-empty` ("No folders yet" with New folder and Import…; the empty-folder wording is beside the window) | One message per window |
| Sample folders (Replies, Stamps) | Sample data in `02-*` | Same |
| "{}: {} is already used by another shortcut" error | `02-05-snippets-folder-edit` | Same |

## 4. Secrets

| Feature today | Where | Change |
|---|---|---|
| List with count, New secret (`⌘N`), Find by name | `03-01-secrets`; the count is on the Secrets tab in the sidebar | Rows also show "last used" |
| Detail: Name, masked value with character count, Paste, Copy only, Show / Hide (`⌘I`) with auto re-mask, Pin in history / Unpin, Change value…, Delete → "Delete for good" + Cancel | `03-01-secrets`, `03-02-secrets-shown`, `03-03-secrets-delete-confirm` | Same; the confirm button reads "Delete secret" |
| Details: Saved on, Used, Stored in (Keychain / Credential Manager / Secret Service), the "never enters the history, wiped from the clipboard after…" note | `03-01-secrets` | Same |
| Empty state | `03-04-secrets-empty` | Same |
| (new) The system vault is locked | `03-06-secrets-vault-locked` | Added |
| Save to Secrets dialog (Name, Secret, Show) | `07-04-save-to-secrets` | Same |
| Change value dialog and "Replace the value saved in {}?" confirmation | `07-05-change-secret-value`, `07-06-replace-value-confirm` | Same |
| Errors: couldn't save / read / delete in the system vault | `08-01-toasts` | Same |

## 5. Settings (ten sections, `⌥⌘↑ ↓` moves between them)

The section list moves from a column inside Settings to sub-items of Settings in the sidebar. In
the narrow window it is a pop-up button above the content (`04-13-settings-narrow`). Each
frame shows the whole section; in the app the content scrolls.

| Section and its settings | Where |
|---|---|
| **General**: Open ClipCraft shortcut (record / By hand ▾ / remove); Shortcut opens (pop-up or full window); Search (Smart, Exact words, Letters in order, Pattern); Start when I log in; Paste automatically (+ the not-allowed-to-paste help and buttons); Hide the window after choosing; History limit (with "Lower the history limit?"); Sort history by; Automatic deletion: clear when ClipCraft quits, clear periodically (hour/day/week), remove items older than N days (with "Remove old items?"); Window: keep running when closed, start hidden, hide the Dock icon | `04-01-general`, `04-12-general-pt`, dialogs `07-07-lower-history-limit`, `07-08-remove-old-items` |
| **Appearance**: live preview (real rows and the real action row); Language (Match system / English / Português); Theme: one grid of seven cards (System, Light, Dark, Midnight, Sepia, Forest, High contrast) that replaces the Theme switch and the colour-theme cards, all stored values kept; Accent colour (Cyan, Blue, Violet, Emerald, Amber, Rose; `00-05-accents`); Glow (Off/Soft/Normal/Strong), Glass panels and Background (Moving grid / Still grid / Plain), all three working in Light and Dark as today (`11-09-history-light-effects`, `11-10-history-dark-effects`, `11-03-history-midnight`); Density (Compact/Comfortable/Spacious); Interface size (Small/Normal/Large/Larger); Icons (Line / Emoji); monospace previews; Reduce motion. **New:** Colour theme (Default, Midnight, Sepia, Forest, High contrast) | `04-02-appearance`; the themes in `11-01-history-light` to `11-06-history-high-contrast`, `11-07-popups-all-themes`, `11-08-components-all-themes` |
| **Pop-up**: Pop-up appears (pointer / under the icon / middle / last place); Highlight matches; Show: preview panel, search field, app icons, colour swatches, footer; Pictures in the list (Small/Medium/Large/Custom); Snippet description delay; "Keys in the pop-up" reference | `04-03-popup` |
| **Menu bar / Tray menu**: show the icon; icon style (Clipboard / Stack / Bookmark); items at the top level; items per folder; item text length; copying the same thing (save again / replace previous); show icons; number the items; start at 0; number keys as shortcuts; show snippet folders; snippets above the history; clear-history item; ask before clearing; show pictures (width × height); colour swatches | `04-04-menu-bar` |
| **Types**: save text; save pictures; Marked confidential (keep as temporary / don't save / save like anything else); other Apple devices; short-lived note; Code: spot code, default language, formatter indent, format automatically | `04-05-types` |
| **Exclude apps**: ignore listed / ignore all except listed; app list with + − and Recent apps ▾; type a name; Wayland note; Don't save text like this: 6-digit codes, long numbers, anything containing words, advanced patterns with Examples ▾ and "Not a valid pattern" (a status line with an icon) | `04-06-exclude-apps`, picker `07-09-app-picker` (loading: `07-12-app-picker-loading`). The Wayland note is drawn on Linux only (`10-05-keys-and-fonts` lists it) |
| **Shortcuts**: global shortcuts (Open history, Snippets, Secrets, Clear history, Open settings), each with record / Type the shortcut (was "By hand ▾") / remove; snippet shortcut note; Discover them (badges, strip); "Using an item" rules; full keyboard reference | `04-07-shortcuts`, `07-10-shortcut-by-hand` |
| **Privacy & secrets**: intro; How it works (three parts; moved behind the disclosure "How ClipCraft spots sensitive text" at the foot of the page, opened beside the window); Temporary items delete after N s; also wipe the clipboard; Passwords, cards, keys: spot automatically, make temporary / don't record / keep hidden, hide until Show; Secrets count and Manage secrets…; Check for updates automatically; Your data: Export history… | `04-08-privacy` |
| **Advanced**: Bring over from Clipy (Import settings and snippets…); Restore factory settings…; Also clear the system clipboard; Skip one copy note; hold ⌥ to delete, hold ⇧ to paste and delete | `04-09-advanced`, `07-02-restore-factory`, `07-03-restore-everything-confirm` |
| **About**: version, system; Updates (available with notes, up to date, checking, failed, nothing published, automatic checks off; Open the release page; Check for updates); Your library right now (counts, % full, "{} copies kept since {}.", most used); Is everything working? (saving, paste permission with Ask for permission, tray icon, global shortcuts, vault, storage, login item); Your privacy; Beyond a classic clipboard manager; Handy (Open the data folder, Copy support details, Show the welcome again); Credits | `04-10-about`, `04-11-about-update-states` |

## 6. Quick pop-up

| Feature today | Where | Change |
|---|---|---|
| Opens from any app (`⇧⌘V`), at the pointer / under the icon / middle / last place | `05-01-popup-preview` | Same |
| History / Snippets switch (Tab), Preview toggle (`⌃Space`), Window button (open the full window) | Header of `05-01`: search field, then the History / Snippets switch (two icon segments), Preview and Window buttons | One header row instead of two |
| Search field ("Type to search", fuzzy and pattern variants); can be switched off (just type) | `05-01`, `05-04-popup-minimal` | Same |
| Rows: source-app icon, pin, title, language badge, `⌘1–9`, picture height, colour swatch, secrets by name | `05-01`, `05-02-popup-compact` | The same row as the window; the row number is the `⌘` digit; the app icon sits on the tile corner |
| Preview panel: Show / Unpin / Delete, content, First copy / Last copy / Copies, Application, Dimensions, size | `05-01-popup-preview` | The window's detail panel: adds Paste and Copy only; "More actions" holds Save to Secrets…; labels are Copied / Last used / Times used / Size / From |
| Without preview panel | `05-02-popup-compact` | Same |
| Snippets tab: "Folder › Title", description panel that opens after a rest | `05-03-popup-snippets-description` | Same |
| Footer: Clear history, Open ClipCraft, Settings… (`⌘,`); can be switched off | `05-01`, off in `05-04-popup-minimal` | One 32 pt bar: Open ClipCraft, Settings…, and Clear history… last, at the far right |
| Empty ("Nothing here yet.", "Make them on the Snippets screen…") and no match | `05-05-popup-empty-nomatch` | Same |
| Keys strip and badges while ⌘ / Ctrl is held | `05-06-popup-shortcuts` | Same |
| A folder's own shortcut opens the pop-up on that folder | `05-03` (folder filter in the header) | Same |

## 7. Welcome, import and reset

| Feature today | Where |
|---|---|
| Welcome: language, three steps (Copy as you always do + shortcut with Change; Let ClipCraft paste for you + permission buttons; Private by default + update note), Start using ClipCraft, Skip | Three pages of one 480 × 400 sheet: `06-01-welcome` (language, shortcut), `06-07-welcome-paste-permission` (blocked; allowed beside it), `06-08-welcome-privacy`; all three in Portuguese in `06-03-welcome-pt` |
| "Bring my Clipy settings over": found settings list, Use these N settings, Import snippets file…, history can't be brought over | Page 3, opened: `06-02-welcome-clipy`; closed: `06-08-welcome-privacy` |
| The two other outcomes: "Clipy's settings weren't found on this computer." and "Clipy's settings file was found, but none of its settings matched ours." | `06-05-welcome-clipy-not-found`, `06-06-welcome-clipy-no-match` |
| Restore factory settings: three levels, Save a backup first…, type RESET for "Everything" | `07-02-restore-factory`, `07-03-restore-everything-confirm` |
| "Show the welcome again" | `04-10-about` |

## 8. Dialogs (all of them)

| Dialog | Where |
|---|---|
| Clear history? (Cancel / Clear everything / Keep pinned, clear the rest) | `07-01-clear-history`, `07-11-dialogs-pt` |
| Restore factory settings | `07-02-restore-factory`, `07-03-restore-everything-confirm` |
| Save to Secrets | `07-04-save-to-secrets` |
| Change the value of “{}” and Replace the value saved in {}? | `07-05-change-secret-value`, `07-06-replace-value-confirm` |
| Lower the history limit? | `07-07-lower-history-limit` |
| Remove old items? | `07-08-remove-old-items` |
| Choose apps to exclude (search, Recently used, Applications, Browse…, Add) | `07-09-app-picker`, loading in `07-12-app-picker-loading` |
| Build the shortcut by hand (⌃ ⌥ ⇧ ⌘ + key, Use this shortcut), now titled "Type the shortcut", with Cancel | `07-10-shortcut-by-hand` |
| Welcome to ClipCraft | `06-01-welcome` |
| ClipCraft is still running | `06-04-still-running` |
| In-place confirmations (no dialog): delete folder, delete snippet, delete secret | `02-07-snippets-delete-folder`, `02-10-snippets-delete-confirm`, `03-03-secrets-delete-confirm` |
| Button order per system (Cancel / Confirm) | `07-13-button-order-per-system` |

## 9. Messages (toasts)

| Kind | Examples | Where |
|---|---|---|
| Success | Copied, Pasted, Saved “{}” to Secrets, Formatted, Backup saved, Added to “{}” | `08-01-toasts` |
| Info | Shown as {} code, Already tidy, Saving copies again, Paused: new copies aren't saved | `08-01-toasts` |
| Error | Couldn't reach the clipboard, Couldn't format it, Couldn't save the secret, Couldn't import that file | `08-01-toasts` |
| Undo | Deleted + Undo (`⌘Z`) | `08-01-toasts`, `08-02-toast-undo-in-context` |

## 10. Menu-bar / tray menu

| Item today | Where |
|---|---|
| Header "History" / "History (paused)"; pinned items; numbered recent items with number-key shortcuts; folders "11 – 20"; "Nothing copied yet" | `09-01-tray-macos`, `09-04-tray-states`; pinned items sit under their own "Pinned" header |
| Snippets header and folder submenus (above or below the history), "Empty" | `09-01-tray-macos` |
| Secrets submenu with a lock (names only) | `09-01-tray-macos` |
| Pause saving (tick), Ignore next copy (tick), Clear history / Clear history… | all `09-*`; while paused the item reads "Resume saving" (`09-04-tray-states`) |
| Open ClipCraft…, Edit snippets…, Manage secrets…, Settings… (`⌘,`) | all `09-*` |
| "Version {} is available…" line, Check for updates | `09-04-tray-states` |
| Quit ClipCraft (`⌘Q`) | all `09-*` |
| Icons for pinned / temporary, pictures and colour swatches in the menu | `09-01-tray-macos` |
| Tray icon styles: Clipboard, Stack, Bookmark | `09-01`, `04-04-menu-bar` |

The tray menu is drawn by each system, so `09-*` shows the native look. Only its order and
grouping are designed here.

## 11. Keyboard shortcuts

Every shortcut of `src/keys.rs` is listed in `04-07-shortcuts`, and the per-screen strips are
in `01-12-history-shortcut-overlay` and `05-06-popup-shortcuts`.

| Scope | Shortcuts |
|---|---|
| Global (set by the user) | Open history `⇧⌘V`, Snippets `⇧⌘B`, Secrets, Clear history, Open settings; one per snippet folder and per snippet |
| Everywhere in the window | `⌥⌘← →` previous / next tab, `⌥⌘1–4` go to tab, `⌘,` Settings, `⌥⌘P` pause or resume, `⌥⌘⌫` Clear history…, `⌘Q` quit |
| History | `⌘F` search, `↑ ↓` move, `⏎` paste (or copy), `⌘⏎` copy only, `⌘1–9` item 1–9, `⌘P` pin, `⌘I` show / hide, `⌘S` Save to Secrets…, `⇧⌘S` Add to snippets, `⌘T` temporary / keep, `⌘E` code / plain text, `⇧⌘F` format, `⌘O` Open in Secrets, `⌘⌫` delete, `⌘Z` undo delete, `esc` clear the search or hide |
| Snippets | `↑ ↓` move, `← →` folders, `⏎` use, `⌘⏎` copy only, `⌘1–9`, `⌘N` new snippet, `⇧⌘N` new folder, `⌘E`, `⇧⌘F`, `⌘⌫` delete snippet |
| Secrets | `↑ ↓`, `⏎`, `⌘⏎`, `⌘N` new secret, `⌘I` show / hide, `⌘P` pin in history, `⌘⌫` delete |
| Settings | `⌥⌘↑ ↓` previous / next section |
| Pop-up | `⏎`, `⌘⏎` or `⌘`-click copy only, `⌘1–9`, `⇥` History / Snippets, `⌘P`, `⌘I`, `⌘S`, `⌘⌫`, `⌃Space` preview, `⌥⌘⌫` clear history, `⌘,` settings, `esc` close |
| While choosing | hold ⌥ to delete from history, hold ⇧ to paste and then delete (both are settings) |

On Windows and Linux `⌘` reads `Ctrl`, `⌥` reads `Alt`, `⇧` reads `Shift`, `⏎` reads `Enter`
(`10-05-keys-and-fonts`).

## 12. Accessibility kept

| Today | Where |
|---|---|
| Screen-reader names for every button, tab, chip, row and switch, with state; hidden items read "Hidden item"; secrets by name only | Annotations in the `.figcraft` file (category "Accessible name"); shown in `12-01-screen-reader-names` |
| Focus ring and Tab order in reading order, including a row's pin and bin | `01-13-history-keyboard-focus`, `12-02-focus-order-and-targets` |
| Enter presses the focused button; in a list Enter uses the selected item | Note in `12-02` |
| Contrast AA in every theme and accent | Six themes and seven accents (Light and Dark) checked by `tools/tokens.py`; tables in `README.md` and `CONTRAST.md`; accents shown in `00-05-accents` |
| Text at least 11 pt, controls at least 32 pt (the status-bar button and every segment included) | `00-02-type-space-radius`, `12-02` |
| Interface size 0.9 / 1.0 / 1.15 / 1.3, density, reduce motion | `04-02-appearance`; what Reduce motion changes: `00-06-motion` |
| English and Portuguese | `01-15-history-pt`, `01-16-history-narrow-pt`, `02-06-snippets-pt`, `03-05-secrets-pt`, `04-12-general-pt`, `05-07-popup-pt`, `06-03-welcome-pt`, `07-11-dialogs-pt` |

## 13. Behaviour with no screen of its own (unchanged, listed so nothing is lost)

- Clipboard watcher; temporary items removed every half second, never written to disk.
- Sensitive-text spotting (card numbers with the Luhn check, key prefixes, password-like words).
- Secrets stored in the system vault; fingerprints so a copied secret never enters the history.
- Copies marked short-lived or confidential, and copies from other Apple devices.
- Duplicate handling (save again or replace the previous entry).
- SQLite storage, data folder, `CLIPCRAFT_DATA_DIR`, the `--screenshot` hooks.
- Daily update check against GitHub Releases (one request, no personal data).
- Start at login, start hidden, Dock icon handling, tray icon styles.
- Clipy import (settings, snippets .xml), ClipCraft .json import / export, history export, backup before reset.
- Bundled symbol fonts on Windows and Linux.

## 14. Things I was not sure how to place

| Item | Decision |
|---|---|
| Accent colour, Glow, Glass panels, Background (grid) come from the current "Cryo Console" look | All four are kept and work as today. The seven accents apply to the Default colour theme in Light and Dark (`00-05-accents`); the four optional colour themes bring their own accent. Glow, glass and the grid work in Light, Dark, Midnight, Sepia and Forest (`04-02-appearance`, `11-09-history-light-effects`, `11-10-history-dark-effects`, `11-03-history-midnight`); only the new High contrast theme draws none of them. Most frames are drawn with the effects off for clarity. Which defaults to ship is the owner's decision. |
| Theme switch in the top bar (in the old design spec, not in today's build) | Stays in Settings → Appearance, as in today's build |
| "Link" and "file" item kinds | The app stores links as plain text and does not store files. Links get a chain-link tile in the row (`01-01-history-text`), nothing else. No file kind is designed. |
| The count beside each snippet folder | Kept: the sidebar shows the count and, on a second line, the shortcut. Two lines were chosen because "Todos os snippets" plus a count plus "Ctrl+Shift+B" does not fit on one line in the 224 pt sidebar. |
| "Hold ⌥ to delete / ⇧ to paste and delete" while choosing | Kept as settings (`04-09-advanced`) and in the shortcut list; no frame shows the modifier being held. |
| Emoji icon set (Settings → Icons → Emoji) | Kept as a setting; it reuses today's emoji glyphs unchanged, so only the line icons are drawn (`00-04-icons`). |
| About → Credits names the "Cryo Console" design today | The frame says "The look is the “Slate” design." The app string would change with the redesign. |
