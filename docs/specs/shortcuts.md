# Shortcuts: one keymap, collision warnings, remapping (spec)

Status: **decided (2026-12-08), built in 0.15.0** (#366, then #376). §10 says what was built,
what was decided differently while building, and what is left (§10.5 is the second part). §2 to §9 are the design as it was
approved.

Written against `release/0.14.0` at `2c7e929` (0.13.1 plus the Settings split, #336). Every
`file:line` in §2 to §4 is from that commit and has moved since (the names have not); §10.1
lists what changed in the code before the build started. Paths are under `apps/clipcraft/src/`
unless they start with `crates/`.

This spec builds on [slate.md](slate.md) (tokens, keycaps §4.12, the strip §5.3, the per-system
words §5.2) and [tours.md](tours.md) (anchors, events, practice mode).

Words used here:

- An **action** is one thing a key can do ("Pin / unpin").
- A **chord** is one key press with its modifiers (`⇧⌘V`, `Ctrl+Shift+V`, `F2`).
- A **binding** gives an action a chord in a scope.
- A **scope** is where a binding works: from any app, the window, one screen, the pop-up, a
  dialog.
- The **keymap** is every binding in force: the defaults plus the person's changes.

## Contents

1. [What is decided here](#1-what-is-decided-here)
2. [Inventory](#2-inventory)
3. [Collisions](#3-collisions)
4. [Settings → Shortcuts today](#4-settings--shortcuts-today)
5. [Design](#5-design)
6. [Architecture](#6-architecture)
7. [Migration plan](#7-migration-plan)
8. [Tests](#8-tests)
9. [Open questions for the owner (decided)](#9-open-questions-for-the-owner)

## 1. What is decided here

Goals:

- One registry knows every shortcut: what it does, where it works, its default on each system,
  whether it can be changed.
- Every screen handles keys and shows keys from that registry, so the two cannot drift.
- A person can change any shortcut that is safe to change, sees a clash while recording, and
  can undo every change.
- Nothing about today's keys changes until the person changes it. Existing `settings.json`
  files load as they are, and a file written by the new version still loads in 0.13.

Not goals:

- Sequences of several chords ("press G then H"), per-app shortcuts, importing another tool's
  keymap, mouse gestures.
- Global shortcuts on Wayland (today "Global shortcuts are unavailable here"); the design
  leaves room for it (§5.6) but does not add it.
- Changing a default. Each default that clashes with something is listed in §3 and asked in
  §9; none changes without the owner's word.

## 2. Inventory

About 120 bindings were found: 6 global actions (plus one per snippet folder and per snippet)
and about 110 inside the app, counting each row below once per key. **Only the global ones can be changed today.** They are also the only ones
that are stored (`settings.json`: `hotkey_history`, `hotkey_snippets`, `hotkey_secrets`,
`hotkey_clear`, `hotkey_settings`, `hotkey_queue`; a folder's and a snippet's `hotkey` in the
snippet files). Everything else is a literal in the code that handles it, and a second literal
in the code that shows it.

How to read the tables:

- **macOS** and **Windows, Linux** are the defaults. `⌘` in the code is egui's
  `Modifiers::COMMAND`: ⌘ on a Mac, Ctrl elsewhere. Where the two systems differ by more than
  that, the cell says so.
- **Handled** is where the key press is read.
- **Shown**: `L` is the hand-written list `keys.rs:58` (`lines`), which feeds the strip shown
  while ⌘ / Ctrl is held (`shell.rs:1547`) and the reference in Settings → Shortcuts
  (`keys.rs:323`). `B` is a badge or menu label built at the site with `theme::sc`
  (`theme.rs:1283`). `—` means the key is shown nowhere.
- Every row is **not remappable** and **hard-coded** unless the table says otherwise.

### 2.1 From any app (global)

Remappable today: yes, all of them. Stored: yes. Registered through `global-hotkey`
(`hotkeys.rs:189` `apply`), checked by one rule (`hotkeys.rs:113` `check_shortcut`), shown with
`platform::pretty_hotkey` (`platform.rs:736`).

| Action | Default (macOS) | Default (Windows, Linux) | Stored in | Recorded in |
| --- | --- | --- | --- | --- |
| Open history | `⇧⌘V` | `Ctrl+Shift+V` | `hotkey_history` (`crates/clipcraft-model/src/settings_file.rs:363`) | Settings → Shortcuts (`settings_ui/shortcuts.rs:14`), welcome (`onboarding.rs:458`) |
| Snippets | `⇧⌘B` | `Ctrl+Shift+B` | `hotkey_snippets` (`:364`) | Settings, Snippets screen (`snippets_ui.rs:1536`) |
| Secrets | none | none | `hotkey_secrets` | Settings |
| Clear history | none | none | `hotkey_clear` | Settings |
| Open settings | none | none | `hotkey_settings` | Settings |
| Paste next, one by one | `⇧⌘Space` | `Ctrl+Shift+Space` | `hotkey_queue` (`:400`); registered only while a queue runs (`hotkeys.rs:213`) | Settings |
| Open one snippet folder | none | none | the folder's `hotkey` (`crates/clipcraft-model/src/snippet.rs:116`) | Snippets screen (`snippets_ui.rs:1725`) |
| Paste one snippet | none | none | the snippet's `hotkey` (`snippet.rs:71`) | Snippets editor (`snippets_ui.rs:2147`) |

Derived from the open shortcut, not stored: the open shortcut again moves to the next item
(`hotkeys.rs:530`); the open shortcut with ⇧ (or ⌥ if it has ⇧) moves back
(`hotkeys.rs:260` `reverse_combo`, read in `popup.rs:194`); letting go of its modifiers pastes
when "Paste when I let go of the shortcut keys" is on (`hotkeys.rs:301`).

### 2.2 Everywhere in the window

Handled in `app.rs:2027` (`global_keys`), which runs before the screens' own keys
(`app.rs:1952`). Off while a dialog, a sheet or the recorder is open.

| Action | macOS | Windows, Linux | Handled | Shown |
| --- | --- | --- | --- | --- |
| Previous / next tab | `⌥⌘←` `⌥⌘→` | `Ctrl+Alt+←` `→` | `app.rs:2036` | L |
| Previous / next tab (second key) | `⌃⇧⇥` `⌃⇥` | `Ctrl+Shift+Tab` `Ctrl+Tab` | `app.rs:2043` | — |
| Go to tab 1–4 | `⌥⌘1`–`4` | `Ctrl+Alt+1`–`4` | `app.rs:2053` | L |
| Settings | `⌘,` | `Ctrl+,` | `app.rs:2042` | L, tray menu (`tray.rs:519`) |
| Help and tours | `⌘?`, `F1` | `F1` | `keys.rs:861` | L (`F1` not shown on a Mac) |
| Pause or resume saving | `⌥⌘P` | `Ctrl+Alt+P` | `app.rs:2040` | L, B |
| Clear history… | `⌥⌘⌫` | `Ctrl+Shift+Delete` | `keys.rs:832`, `app.rs:2041` | L |
| Quit ClipCraft | `⌘Q` | `Ctrl+Q` | `app.rs:2047` | L, tray menu on a Mac (`tray.rs:532`) |
| Previous / next Settings section | `⌥⌘↑` `⌥⌘↓` | `Ctrl+Alt+↑` `↓` | `app.rs:2038` | L |
| Undo delete | `⌘Z` | `Ctrl+Z` | `app.rs:890` (not while typing) | L, B |
| Show the shortcut badges and strip | hold `⌘` | hold `Ctrl` alone | `theme.rs:1389`, `:1448` | Settings text |
| Sidebar: move, fold a folder | `↑ ↓`, `← →` | same | `shell.rs:515`–`545` | — |

### 2.3 The lists (History, Snippets, Secrets, the pop-up)

Shared code: `keys.rs:588` (`take_list_keys`, Snippets and Secrets), `keys.rs:682`
(`take_pick_keys`), `keys.rs:553` (`take_nav_keys`). History reads its own in
`history_ui.rs:491` (`history_keys`); the pop-up in `popup.rs:156` (`take_popup_keys_with`).

| Action | macOS | Windows, Linux | Where it works | Handled | Shown |
| --- | --- | --- | --- | --- | --- |
| Search | `⌘F` | `Ctrl+F` | all four | `keys.rs:744` | L, B |
| Move | `↑ ↓` | same | all four | `history_ui.rs:567`, `keys.rs:617`, `popup.rs:225` | L |
| Move (second keys) | `⌃N` `⌃P` | none | all four | `keys.rs:560` | L |
| Move (Vim keys, off by default) | `j k`, `h l` | same | all four | `keys.rs:564` | Settings text |
| Use the item (paste or copy) | `⏎` | `Enter` | all four | `history_ui.rs:569`, `keys.rs:621`, `popup.rs:228` | L, B |
| Copy only | `⌘⏎` | `Ctrl+Enter` | all four | `history_ui.rs:588`, `keys.rs:622`, `popup.rs:227` | L, B |
| Use item 1–9 | `⌘1`–`9` | `Ctrl+1`–`9` | all four | `history_ui.rs:762`, `keys.rs:643`, `popup.rs:255` | L, tray menu (`tray.rs:353`) |
| Select a range | `⇧↑` `⇧↓` | `Shift+↑` `↓` | History, Snippets, pop-up | `keys.rs:695`, `popup.rs:199` | L |
| Move, keeping the selection | `⌘↑` `⌘↓` | `Ctrl+↑` `↓` | History, Snippets, pop-up | `keys.rs:697`, `popup.rs:201` | L (not for the pop-up) |
| Add or remove from the selection | `⇧Space` | `Ctrl+Space` in the window, `Shift+Space` in the pop-up | History, Snippets, pop-up | `keys.rs:708`, `popup.rs:203` | L |
| Delete | `⌘⌫`, `Delete` | `Ctrl+Backspace`, `Delete` | all four | `history_ui.rs:333`, `keys.rs:626` | L (`Delete` not shown) |
| Delete (pop-up only) | also `⌥⌫` | also `Alt+Backspace` | pop-up | `popup.rs:185` | — |
| Clear the selection or the search, or hide | `esc` | `Esc` | all four | `history_ui.rs:571`, `snippets_ui.rs:697`, `popup.rs:229` | L |

### 2.4 History (and the same keys in the pop-up where marked)

| Action | macOS | Windows, Linux | Pop-up too | Handled | Shown |
| --- | --- | --- | --- | --- | --- |
| Paste as plain text | `⇧⏎` | `Shift+Enter` | **no** | `history_ui.rs:546` | L, B (`detail.rs:1339`) |
| Paste and delete (Advanced, off) | `⇧⏎` | `Shift+Enter` | no | `history_ui.rs:540` | L |
| Delete while choosing (Advanced, off) | `⌥⏎` | `Alt+Enter` | no | `history_ui.rs:539` | Settings text |
| Pin / unpin | `⌘P` | `Ctrl+P` | yes, also `⌥P` / `Alt+P` | `history_ui.rs:570`, `popup.rs:231` | L, B (`widgets.rs:2911`) |
| Move the pin up or down | `⌥↑` `⌥↓` | `Alt+↑` `↓` | no | `keys.rs:689` | L |
| Title of a pin | `F2` | `F2` | no | `history_ui.rs:509` | L |
| Edit text… | `⇧⌘E` | `Ctrl+Shift+E` | no | `history_ui.rs:506` | L, B |
| Show / hide hidden text | `⌘I` | `Ctrl+I` | yes | `history_ui.rs:586`, `popup.rs:232` | L |
| Save to Secrets… | `⌘S` | `Ctrl+S` | yes | `history_ui.rs:584`, `popup.rs:233` | L, B |
| Add to snippets | `⇧⌘S` | `Ctrl+Shift+S` | no | `history_ui.rs:583` | L, B |
| Make temporary / keep | `⌘T` | `Ctrl+T` | no | `history_ui.rs:585` | L, B |
| Code / plain text | `⌘E` | `Ctrl+E` | no (Snippets: yes) | `history_ui.rs:508`, `snippets_ui.rs:569` | L, B |
| Format code | `⇧⌘F` | `Ctrl+Shift+F` | no (Snippets: yes) | `history_ui.rs:507`, `snippets_ui.rs:565` | L |
| Open in Secrets | `⌘O` | `Ctrl+O` | no | `history_ui.rs:587` | L |
| Open link in browser | `⌘L` | `Ctrl+L` | yes | `keys.rs:879` | L |
| Copy link without tracking | `⇧⌘L` | `Ctrl+Shift+L` | yes | `keys.rs:879` | L |
| Copy link as Markdown | `⇧⌘M` | `Ctrl+Shift+M` | yes | `keys.rs:879` | L |
| Copy color as HEX, RGB, HSL | `⇧⌘H` `⇧⌘R` `⇧⌘G` | `Ctrl+Shift+H` `R` `G` | yes | `keys.rs:900` | L (as "⇧⌘H R G") |
| Show copied files in the file manager | `⌘R` | `Ctrl+R` | no | `files_ui.rs:96` | L |
| Copy the path of files, or the text in a picture | `⇧⌘C` | `Ctrl+Shift+C` | no | `files_ui.rs:94` | L |
| Paste as… | `⇧⌘A` | `Ctrl+Shift+A` | yes (and Snippets) | `transform_ui.rs:32` | L, B |
| Paste the picked items one by one | `⇧⌘O` | `Ctrl+Shift+O` | yes | `queue.rs:554` | L |
| Preview panel | — | — | pop-up only: `⌃Space` / `Ctrl+Space` | `popup.rs:234` | L |
| History / Snippets / Symbols | — | — | pop-up only: `⇥` / `Tab`, going round the three tabs (#428) | `popup.rs:230` | L |
| Move over the Symbols grid; the group before / after | — | — | pop-up only: `←` `→` and `⌘[` `⌘]` / `Ctrl+[` `Ctrl+]` (`symbols.*`; `↑` `↓` are the list keys) | `popup/symbols.rs` | L |
| Settings, Help, Clear history… | — | — | pop-up: as in §2.2 | `popup.rs:163`, `:165`, `:235` | L |
| Type to search with the field hidden | any letter, `⌫` | same | pop-up only | `popup.rs:1085`–`1098` | — |

### 2.5 Snippets and Secrets

| Action | macOS | Windows, Linux | Screen | Handled | Shown |
| --- | --- | --- | --- | --- | --- |
| Folders (previous / next) | `← →` | same | Snippets | `keys.rs:619` | L |
| Move the snippet up or down | `⌥↑` `⌥↓` | `Alt+↑` `↓` | Snippets | `keys.rs:689` | L |
| New snippet / New secret | `⌘N` | `Ctrl+N` | Snippets, Secrets | `keys.rs:630` | L, B |
| New folder | `⇧⌘N` | `Ctrl+Shift+N` | Snippets | `keys.rs:624` | L |
| Insert a placeholder (opens the Insert picker of the text) | `⌘I` | `Ctrl+I` | Snippets | `snippets_ui/editor.rs` | tooltip of Insert |
| Show / hide | `⌘I` | `Ctrl+I` | Secrets | `keys.rs:627` | L |
| Pin in history | `⌘P` | `Ctrl+P` | Secrets | `keys.rs:628` | L |

### 2.6 Dialogs, sheets, choosers, tours

| Action | macOS | Windows, Linux | Scope | Handled | Shown |
| --- | --- | --- | --- | --- | --- |
| Cancel / close / deny | `esc` | `Esc` | every dialog, sheet, pop-over, menu | `snippets_ui.rs:341`, `:1775`, `:1932`, `ask_ui.rs:76`, `transform_ui.rs:183`, `reorder.rs:391`, `splash.rs:273`, `onboarding.rs:364`, `ai_confirm_ui.rs` | button labels |
| Press the focused button | `⏎`, `Space` | same | every dialog | `widgets.rs:3494`, `views.rs:422` (Cancel has the focus) | — |
| Fill in / save | `⌘⏎` | `Ctrl+Enter` | "Fill in" sheet, "Edit text" | `ask_ui.rs:77`, `pins.rs:449` | sheet text (`pins.rs:441`) |
| Next field | `⏎` | `Enter` | "Fill in" sheet | `ask_ui.rs:78` | — |
| Add / confirm in a text row | `⏎` | `Enter` | Secrets editor, Exclude, app picker, welcome | `secrets_ui.rs:177`, `:272`, `settings_ui/exclude.rs:249`, `:373`, `app_picker.rs:440`, `onboarding.rs:373` | — |
| Pick a transform | `T O L U C E Q`, `P` `F`, `⏎` (the last used) | same | "Paste as" chooser (modal) | `transform_ui.rs:164`–`181` | in the chooser |
| Stop pasting one by one | `esc` | `Esc` | while a queue runs | `queue.rs:430`, `:534` | indicator |
| Move in the language menu | `↑ ↓ ⏎` | same | language drop-down | `settings_ui/language.rs:102` | — |
| Segmented control: previous / next | `← →` | same | a focused control | `widgets.rs:1266` | — |
| Leave the tour | `esc` | `Esc` | tour card has the focus | `tour_ui.rs:1240`, `tour_offer.rs:229` | card |
| Go to the tour card and back | `F6`, `⌥⌘T` | `F6` | during a tour or an offer | `tour_ui.rs:1248`, `tour_offer.rs:236` | card |
| Stay inside the card | `⇥` `⇧⇥` | `Tab` `Shift+Tab` | tour card | `tour_ui.rs:1286`, `tour_offer.rs:272` | — |
| Cancel recording a shortcut | `esc` | `Esc` | the recorder | `shortcuts.rs:324`, `:424` | recorder text |
| A list in a dialog (#369: the text-rule catalogue) | `↑ ↓`, `⇞ ⇟` move; `⏎` adds or tries; `← → Home End` between tag chips | `↑ ↓`, `Page Up/Down`; `Enter`; `← → Home End` | the catalogue's search field and chips | `settings_ui/rules_dialog.rs` | — |
| A grid of cards (#370: the AI apps gallery) | `← → ↑ ↓ Home End` move, `⏎` or `Space` opens | same | the gallery | `ai_apps_ui.rs` | — |

### 2.7 Text fields

These belong to egui's `TextEdit` and to the system; ClipCraft does not define them, and the
lists step aside while a field other than an empty search box has the focus
(`keys.rs:418` `other_text_focused`, `keys.rs:915` `list_may_take_edit_keys`).

| Keys | What they do |
| --- | --- |
| `⌘A`, `⌘C`, `⌘X`, `⌘V`, `⌘Z`, `⇧⌘Z` (Ctrl elsewhere, also `Ctrl+Y`) | select all, copy, cut, paste, undo, redo |
| arrows, `Home`, `End`, with `⇧` to select; `⌥←` `⌥→` / `Ctrl+←` `→` by word; `⌘←` `⌘→` to the ends | move the cursor |
| `⌫`, `Delete`, `⌥⌫` / `Ctrl+Backspace` by word | delete |
| `⌃A` `⌃E` `⌃B` `⌃F` `⌃N` `⌃P` (Mac only) | move, as in every Mac text field |
| `Ctrl+H` `Ctrl+K` `Ctrl+U` `Ctrl+W` (every system) | delete a character, to the line's end, to its start, a word |
| `⏎` in a one-line field, `⇥` | end editing, next control |

### 2.8 Where keys are shown

One action's key is written in up to five places, by five routes:

| Route | Where | Count |
| --- | --- | --- |
| `keys::lines` literals | the strip, the Settings reference | 89 literals in `keys.rs` |
| `theme::sc("⌘", "P")` at the site | button badges, row menus, the detail panel, tours | 41 calls in 14 files outside `keys.rs` |
| `per_os("…⇧⌘O…", "…Ctrl+Shift+O…")` sentences | Settings notes, tour steps, hints, toasts | key glyphs in about 430 string literals across the app's source (tests included); about 30 translated sentences per language carry a key |
| `platform::pretty_hotkey` + `views::hotkey_keys` | stored global shortcuts, as text and as keycaps | `platform.rs:736`, `views.rs:475` |
| `shortcuts::held_modifiers`, `platform::key_label`, tray `Accelerator` strings | the recorder, "Type the shortcut", the tray menu | `shortcuts.rs:176`, `platform.rs:777`, `tray.rs:353` |

## 3. Collisions

"Real" means it happens today with the defaults. "Possible" means it needs a certain keyboard,
system setting or other app. "Latent" means nothing is wrong today, but the code allows it.

### 3.1 Inside ClipCraft

| # | What | Kind |
| --- | --- | --- |
| C1 | **Matching is loose, so the order of the code decides who wins.** egui's `consume_key` ignores extra ⇧ and ⌥. `⌘P` also matches `⌥⌘P` and `⇧⌘P`; `⏎` matches `⇧⏎` and `⌥⏎`. These pairs only work because the longer chord is read first: `⌘P`/`⌥⌘P`, `⌘1–4`/`⌥⌘1–4`, `⌘↑↓`/`⌥⌘↑↓`, `⌘⌫`/`⌥⌘⌫`, `⌘E`/`⇧⌘E`, `⌘F`/`⇧⌘F`, `⌘S`/`⇧⌘S`, `⌘O`/`⇧⌘O`, `⌘L`/`⇧⌘L`, `⌘N`/`⇧⌘N`, `⌘R`/`⇧⌘R`, `⏎`/`⇧⏎`/`⌥⏎`, `↑↓`/`⇧↑↓`/`⌥↑↓`, `Space`/`⇧Space`. Comments at eight sites say so (`history_ui.rs:502`, `popup.rs:161`, `keys.rs:743`, …). | Latent |
| C2 | **Ghost chords.** For the same reason every action also fires with ⇧ or ⌥ added when nothing longer takes it: `⇧⌘P` pins, `⌥⌘S` saves to Secrets, `⇧⌘T` makes temporary, `⇧⌘Z` (redo in a text field) undoes a delete in a list, and `⇧⌘E` on Snippets (where "Edit text…" does not exist) switches code on and off. None is shown anywhere. Once keys can be remapped, a person who gives `⇧⌘P` to another action gets both. | Real, minor today; blocks remapping |
| C3 | **`⇧⏎` means two things by screen.** In History it pastes as plain text (`history_ui.rs:546`); in the pop-up, Snippets and Secrets it is a plain `⏎`. The pop-up is meant to have the window's keys (#31). | Real |
| C4 | **`Ctrl+Space` means two things on Windows and Linux.** In the window it adds to the selection (`keys.rs:712`); in the pop-up it opens the preview panel and the selection key is `Shift+Space` (`popup.rs:203`, `:234`). | Real |
| C5 | **`⌘P` is "Pin / unpin" in History and the pop-up, and "Pin in history" in Secrets.** The scopes never overlap and the meaning is close. Fine; the keymap must allow it. | By design |
| C6 | **`⇧⏎` has two owners by a setting**: "Paste as plain text" or, with Advanced "⇧⏎ pastes and deletes", "Paste and delete" (`history_ui.rs:540`). Fine; the keymap needs "this binding only while that setting is on". | By design |
| C7 | **Keys that work but are shown nowhere**: `Ctrl+Tab` / `Ctrl+Shift+Tab` for tabs, `Delete`, the pop-up's `⌥P` and `⌥⌫`, `F1` on a Mac, `F6` / `⌥⌘T` outside a tour card, `⌘↑↓` in the pop-up, the sidebar arrows. The list in `keys.rs` is written by hand, apart from the handling. | Real |
| C8 | **A stored global shortcut is not checked against the window's own keys.** `plan` (`hotkeys.rs:160`) finds two global shortcuts that are alike, and nothing else. Give "Open settings" the keys `⌘,`, or a snippet `⌥⌘P`, and the system takes the key before the window sees it: the in-app action silently stops. | Possible |
| C9 | **`⌥P` in the pop-up on a Mac** types `π` on most layouts. The key press is consumed (`popup.rs:231`), the text event may not be (compare `keys.rs:575`, which removes it for the open shortcut). To check on a Mac: the pop-up's search may get a `π` when pinning with `⌥P`. | Possible, to verify |
| C10 | **In-app keys go by what the key types, global ones by where the key is.** The recorder on a Mac maps key positions to US names (`shortcuts.rs:201`); egui matches the letter of the layout. On AZERTY the box shows `Q` for the key printed `A`, and in-app `⌘A`-style keys follow the printed letter. | Possible, to verify on a non-US layout |

With exact matching (§6.3) the defaults have **no** collision inside ClipCraft on any system:
C3 and C4 are inconsistencies, not clashes. That is the base the collision test (§8) pins.

### 3.2 With the system

| # | ClipCraft | The system | Kind |
| --- | --- | --- | --- |
| S1 | Preview panel `⌃Space` (pop-up, Mac) | macOS: "Select the previous input source", on when more than one input source is set up. The system takes the key first. | Real for people with two keyboards or an input method |
| S2 | `Ctrl+Space` (selection in the window, preview in the pop-up; Windows, Linux) | Windows and most Linux input methods (IBus, Fcitx) switch the input method with it. | Real for people who type Chinese, Japanese or Korean |
| S3 | `Ctrl+Alt+←` `→` `↑` `↓` (tabs, Settings sections; Windows, Linux) | GNOME moves between workspaces with `Ctrl+Alt+←` `→` (and `↑` `↓` on vertical layouts); some Windows graphics drivers rotate the screen. `Ctrl+Tab` works as the second key for tabs; the sections have none. | Real on GNOME |
| S4 | `Ctrl+Alt+P`, `Ctrl+Alt+1`–`4` (Windows, Linux) | `Ctrl+Alt` is `AltGr` on Windows. On layouts where `AltGr+1`–`4` or `AltGr+P` type a character (many European ones), the key may arrive as text or as the action, by layout. | Possible, to verify on a German and a Polish layout |
| S5 | `⌥⌘T` (go to the tour card, Mac) | Several Mac apps use it for their toolbar; no system use. In-app only, so no clash. | None |
| S6 | `⌘?` (Help, Mac) | The system's key for a Help menu. ClipCraft has no menu bar and uses it for its own help: the same meaning. | None |
| S7 | `Ctrl+Shift+Delete` (Clear history, Windows, Linux) | Chosen because `Ctrl+Alt+Backspace` can end an X11 session (`keys.rs:830`). Nothing else takes it. | None |
| S8 | Global rule `reserved` (`hotkeys.rs:92`) | It refuses `⌘`/`Ctrl` + `C V X Z A Q W Tab`, `⌘Space`, `⇧⌘Z`, `Alt+Tab`, `Alt+F4`. It does not know `⌃Space`, `⌘H`, `⌘M`, `` ⌘` ``, `⇧⌘3`–`5`, `⌃⌘Q`, `⌃⌘Space`, `⌃`-arrows (Mac); `Win+V` (Windows clipboard history), `Win+L`, `Win+D`, `Alt+Space`, `Ctrl+Esc` (Windows); `Super` alone, `Super+L`, `Alt+F2`, `Ctrl+Alt+T`, `Ctrl+Alt+Delete` (GNOME, KDE). Some the system refuses to hand over; others are taken and break a habit. The person is told neither. | Possible |

### 3.3 The default global shortcuts and other apps

| # | Default | Who else uses it | Kind |
| --- | --- | --- | --- |
| G1 | Open history `Ctrl+Shift+V` (Linux) | **Paste** in GNOME Terminal, Konsole and most Linux terminals. A global shortcut takes the key from every app, so pasting in a terminal with the keyboard stops while ClipCraft runs. | **Real, and the most serious** |
| G2 | Open history `Ctrl+Shift+V` (Windows) | Paste as plain text in browsers, chat apps and recent office apps; paste in Windows Terminal. | Real |
| G3 | Open history `⇧⌘V` (Mac) | Paste without formatting in several browsers and chat apps; a preview command in some editors. (The system's own "Paste and Match Style" is `⌥⇧⌘V`.) | Real, common for clipboard managers |
| G4 | Snippets `⇧⌘B` / `Ctrl+Shift+B` | Shows or hides the bookmarks bar in the common browsers; "build" in some code editors. | Real |
| G5 | Paste next `⇧⌘Space` / `Ctrl+Shift+Space` | The default quick-access key of a popular password manager; parameter hints in some code editors. Only taken while a queue runs. | Possible |
| G6 | Any global shortcut on a Mac | macOS lets two apps register the same keys and does not say so: `register` succeeds and one of them never hears the key. | Possible, cannot be detected |

What the person is told today: when registering fails, one red line in Settings → Shortcuts
with the library's own English error in brackets (`hotkeys.rs:219`), and the same in a banner.
When it "succeeds" but another app has the keys (G6), or when the keys break another app's
command (G1–G4), nothing.

## 4. Settings → Shortcuts today

Rendered with `--screenshot` on sample data (light and dark, English and Portuguese, the
recorder listening, "Type the shortcut" open, a narrow window). The pictures are not in the
repository; the paths are in the hand-over note of this branch.

What works well:

- The recorder shows the modifiers while they are held, refuses a plain key with a sentence
  that says why, and "Type the shortcut" is a real way round a key another app swallows.
- Each control has a name and a role; the focus ring is visible; keycaps follow the system's
  order (`⌃⌥⇧⌘`, `Ctrl+Alt+Shift`).
- The strip and the badges while ⌘ / Ctrl is held are a good way to learn keys in place.

Problems:

| # | Problem |
| --- | --- |
| P1 | **Two different things share one page with no visible line between them**: six boxes that can be changed, then about 110 keys that cannot. Nothing says "these are fixed", so the list reads as broken: the keys look like the boxes above but do nothing when clicked. |
| P2 | **The reference is a wall.** Six groups, two columns, one size, no search, no way to jump. Finding "what does `⌘T` do" or "which key pins" means reading. The page is several screens tall. |
| P3 | **The same sentence is printed twice** on the page ("If the keys do nothing, another app already uses that combination…"), and a third time under the box while recording. |
| P4 | **A refused shortcut is reported far from its box.** All errors are joined in one red block under the six boxes (`settings_ui/shortcuts.rs:57`); the box that failed looks like the ones that work. The system's error text is English in every language. |
| P5 | **No clash is shown while recording.** Recording `⌘,` for "Open history" is accepted without a word (C8). Two global shortcuts alike are accepted too; the second silently does not register and the error appears afterwards, in the block of P4. |
| P6 | **No way back.** There is "Remove this shortcut" but no "Restore default"; after clearing "Open history" a person has to remember `⇧⌘V`. Nothing marks a shortcut as changed. |
| P7 | **Recording by keyboard is half there.** Enter on the box starts it and Esc cancels it, but while it listens Tab is swallowed too (`shortcuts.rs:408`), the hint is plain text that a screen reader is not told about, and the result is not announced. The box's accessible name is its content only ("⇧⌘V"), not "Open history, shortcut ⇧⌘V". |
| P8 | **Keys are read out as symbols.** `⇧⌘V` is drawn, and that is also the accessible text; a screen reader says the symbol names or nothing. There is no spoken form ("Shift Command V"). |
| P9 | **The words differ.** The page says "shortcut", "keys", "combination" and "the open shortcut" for the same thing; "Snippets" and "Secrets" are action names beside "Open history" and "Open settings" (they open those screens too). Three keys are written three ways: `⇧⌘H R G`, `⌘1–9`, `↑ ↓`. |
| P10 | **Settings that change keys live elsewhere.** "hold ⌥ / hold ⇧ while choosing" is described here and switched on in Advanced (#345 moves it here); the pop-up's own keys are described in Settings → Pop-up. |
| P11 | **"Win" is shown on Linux** for the Super key, in the recorder and "Type the shortcut" (`shortcuts.rs:189`, `:742`). |
| P12 | **Sentences carry keys inside them.** "…(⇧⌘O in History or the pop-up)…" is one translated string per system. When a key can be changed, each of these sentences (about 30 per language) would be wrong. |
| P13 | **`⌃` is hard to read.** In the strip and in sentences the Control symbol is drawn like a caret, so "⌃N P" reads as "^N P" (`hints-history-dark.png`, `settings-light.png`). The keycap form with the word beside it ("⌃ Control", as in "Type the shortcut") does not have the problem. |
| P14 | **"Type the shortcut" covers what it is for.** The pop-over opens over the labels of the rows below its button, and its title does not name the action, so with it open nothing on screen says which shortcut is being typed (`type-shortcut-light.png`). |
| P15 | **The strip cuts its own text** at four columns ("Copy link without tra…", "Move, keeping the sel…") and scrolls inside 5 rows; 30 keys do not fit a place meant for a glance (`hints-history-dark.png`). |

## 5. Design

### 5.1 Principles

1. **Nothing changes until the person changes it.** Every default stays as it is today.
2. **One page shows every shortcut the same way**: an action, where it works, its keys, and
   whether it can be changed. A fixed key says why it is fixed.
3. **A clash is shown before it is saved**, with what it clashes with and where, and the ways
   out. Nothing is ever taken from another action silently.
4. **Every change can be undone**: per shortcut, per group, all at once, and by `⌘Z` right
   after.
5. **The whole editor works with the keyboard and a screen reader**, and recording never traps
   the focus.
6. **ClipCraft says what it cannot know.** It cannot always tell that another app has a key;
   it offers a way to test instead of claiming success.

### 5.2 The page

After #345 the section is App → Shortcuts. Its settings ("Paste when I let go…", "Vim keys",
badges, strip, "While choosing an item") move into one group at the top, "How the keys
behave", folded to its title when the page opens from a search. The list follows.

```
Shortcuts

┌ 🔍 Search an action or press keys…                    ⌘F ┐  [ All ▾ ]  [ Restore defaults… ]
└───────────────────────────────────────────────────────────┘
⚠ 1 shortcut is not working · 2 changed                                       [ Show them ]

▸ How the keys behave                                                              5 settings

FROM ANY APP                                                              works in every app
  Open history                      [ ⇧ ⌘ V ]                              Works      ⋯
  Open Snippets                     [ ⇧ ⌘ B ]                              Works      ⋯
  Open Secrets                      [ Add… ]                                           ⋯
  Clear history                     [ ⌃ ⌥ ⌫ ]  ● changed                   ⚠ Not working  ⋯
      Another app or the system already has ⌃⌥⌫.        [ Try other keys ]  [ Remove ]
  Open Settings                     [ Add… ]                                           ⋯
  Paste next, one by one            [ ⇧ ⌘ Space ]                          While pasting one by one  ⋯

EVERYWHERE IN THE WINDOW
  Previous tab                      [ ⌥ ⌘ ← ]  [ ⌃ ⇧ ⇥ ]                               ⋯
  Next tab                          [ ⌥ ⌘ → ]  [ ⌃ ⇥ ]                                 ⋯
  Pause or resume saving            [ ⌥ ⌘ P ]                                           ⋯
  Quit ClipCraft                      ⌘ Q                                  🔒 The system's key
  …

HISTORY AND THE POP-UP
  Pin / unpin                       [ ⌘ P ]  [ ⌥ P ]  pop-up only                       ⋯
  Use the item                        ⏎                                    🔒 Fixed
  …
```

- **One row per action.** Its chords are chips. A chip that can be changed is a button; a
  fixed one is plain keycaps with a lock and a short reason at the right (§5.9). `[ Add… ]`
  is the chip of an action with no key.
- **Groups are scopes**, in the order a person meets them: From any app · Everywhere in the
  window · Lists (History, Snippets, Secrets, pop-up) · History and the pop-up · Snippets ·
  Secrets · Pop-up only · Dialogs and sheets · Tours · Text fields (all fixed, folded).
  Snippet folders' and snippets' own shortcuts are listed under From any app, read-only, with
  "Change on the Snippets screen" (one click), so a clash with them can be explained.
- **Where it works** is the group. An action that works in several places says so in small
  text after its chips ("pop-up only", "not in Secrets").
- **Changed** shows as a dot and the word "changed" (never colour alone); the `⋯` menu then
  offers "Restore default (`⌘P`)", naming the default.
- **Status** is per row, at the row: Works · Not working (with the reason and the ways out,
  under the row) · While pasting one by one · Not available here (Wayland). In-app rows show
  no status unless something is wrong.
- **`⋯` menu**: Change… · Add another… · Type the keys… (global only) · Remove · Restore
  default · Test it (global only).
- **Filter** `[ All ▾ ]`: All · Changed · Can be changed · Not working or clashing.
- A narrow pane (under 520 points) puts the chips under the action name; nothing is cut.

### 5.3 Searching

One field, two ways:

- **By words**: the action's name, the scope's name, or a key's name ("pin", "pop-up",
  "space"). The search uses the mode chosen in Settings (`clipcraft-search`), on the
  translated names and on the English ones, so "pin" finds "Fixar" too.
- **By pressing keys**: a small button at the field's right, "Find by keys" (`⌥⌘K` while the
  field has the focus; shown on the button). It listens for one chord, then lists every
  action that has it, in every scope: "`⌘P`: Pin / unpin (History, pop-up) · Pin in history
  (Secrets)". This answers "what does this key do?" and "is this key free?". Esc leaves it.

```
┌ 🔍 ⌘ P                                               ✕ ┐  [ ⌨ Find by keys ]
└──────────────────────────────────────────────────────────┘
2 actions use ⌘P. They never work at the same time.

HISTORY AND THE POP-UP
  Pin / unpin                       [ ⌘ P ]  [ ⌥ P ]  pop-up only                       ⋯
SECRETS
  Pin in history                    [ ⌘ P ]                                             ⋯
```

No result: "Nothing uses `⌃⌥K`. It is free." with nothing else, or "No action is called
“…”." with "Clear search".

### 5.4 Recording a key

Activating a chip (click, Enter or Space) opens the recorder **in the row**, under it. It is
not a dialog over the page: the row, its group and its neighbours stay visible.

```
  Pin / unpin                       [ ⌘ P ]  [ ⌥ P ]  pop-up only                       ⋯
  ┌──────────────────────────────────────────────────────────────────────────────────┐
  │ New keys for “Pin / unpin” (History and the pop-up)                               │
  │                                                                                    │
  │      ┌────────────────────────┐                                                    │
  │      │   Press the keys…      │     Now: ⌘ P                                       │
  │      └────────────────────────┘                                                    │
  │  Esc cancels · Tab leaves without changing · [ Type the keys… ]                    │
  └──────────────────────────────────────────────────────────────────────────────────┘
```

States of the box, in order:

1. **Listening**: "Press the keys…". While modifiers are held they show as keycaps (`⌥ ⌘ …`).
2. **Heard**: the chord as keycaps. Listening stops at the first full chord, so the next key
   press is an answer, not a new chord. The focus goes to the default button.
3. Then one of §5.5's results.

Rules:

- **Esc always cancels** and **Tab always leaves** (the focus moves on, nothing changes):
  neither can be recorded for anything, so neither is lost (§5.9).
- While listening, every other key goes to the recorder and nothing else: the app's own
  shortcuts and the global ones are off (as today, `shortcuts.rs:455`).
- "Type the keys…" opens today's builder (modifier tick boxes and a key list), for a chord
  another app swallows and for people who cannot hold several keys. It runs the same checks.
- Clicking outside, or the screen changing, cancels (as today).

### 5.5 What the recorder answers

The check runs on every chord heard, before anything is saved. Four outcomes.

**(a) Free.** Saved at once; the row shows the new chip and a toast "“Pin / unpin” is now
`⌥⌘J`. Undo". No extra step for the common case.

**(b) Cannot be used.** A blocking reason; the box goes back to listening.

```
  │      ┌────────────────────────┐                                                    │
  │      │         ⌘ V            │                                                    │
  │      └────────────────────────┘                                                    │
  │  ✕ ⌘V pastes in every text field. It cannot be given to an action.                 │
  │    Press other keys, or Esc to cancel.                                             │
```

Reasons, each with its own sentence: a text-editing key (§2.7) in a scope where typing
happens; a fixed key (Esc, Tab, Enter, Space, the arrows alone); a key the system keeps
(S8's list, per system); a global shortcut with no ⌘, ⌃ or ⌥ (today's rule); a key egui
cannot see (the Windows / Super key for an in-app action).

**(c) Used by another action whose scope overlaps.** The person chooses.

```
  │      ┌────────────────────────┐                                                    │
  │      │        ⌥ ⌘ P           │                                                    │
  │      └────────────────────────┘                                                    │
  │  ⚠ ⌥⌘P is “Pause or resume saving” (Everywhere in the window).                     │
  │    That works in History too, so one of them has to give way.                      │
  │                                                                                    │
  │   ( ) Swap: “Pause or resume saving” gets ⌘P                                       │
  │   ( ) Take it: “Pause or resume saving” is left with no key                        │
  │                                                                                    │
  │                          [ Cancel ]   [ Other keys ]   [ Swap ]                    │
```

- The radio choice changes the confirm button's label ("Swap" / "Take it"). **Cancel has the
  focus**, as in every question of the app; no choice is preselected, and the confirm button
  is off until one is.
- **Swap** is offered only when the other action can take this action's old chord without a
  clash of its own; otherwise the line says why not and only "Take it" remains.
- **Take it** from a fixed action is never offered (then it is outcome b).
- If the chord is used by **several** actions, each is listed, and the choices are "Take it
  from all of them" or Cancel.
- If the other is a **global** shortcut ("…is “Open Settings”, from any app. It would take
  the key before the window sees it."), the choices are the same; if it is a snippet's or a
  folder's own shortcut, its name is shown and "Take it" clears that one.

**(d) Used elsewhere, where the two never meet.** Saved at once, with a quiet note instead of
a question:

```
  Pin / unpin                       [ ⌘ N ]  ● changed                                  ⋯
      ⌘N is also “New snippet” (Snippets) and “New secret” (Secrets). Both keep working:
      they are different screens.
```

The note stays while the row is open and can be found again with the filter "Clashing"
(as "shared", not as an error). It is the "keep both" of the issue: allowed exactly when the
scopes do not overlap, and never offered when they do.

**(e) A warning that does not block** (the advisory list, §6.4): the chord is free inside
ClipCraft, but the system or a common app uses it.

```
  │  ⓘ Ctrl+Shift+V pastes in most Linux terminals. As a shortcut that works from any    │
  │    app, it would take that key from them.                                           │
  │                          [ Cancel ]   [ Other keys ]   [ Use it anyway ]            │
```

Shown for global shortcuts always, and for in-app ones only when the system takes the key
before ClipCraft (S1–S3). One line, a fact, no product names where a kind of app will do.

### 5.6 A global shortcut the system refuses

Three cases, each with its own words, at the row:

| Case | How ClipCraft knows | What the row says |
| --- | --- | --- |
| The system refuses the keys while recording | `register` fails | The recorder stays open, the old shortcut stays registered: "✕ `⌃⌥⌫` is already taken by the system or another app. ClipCraft could not get it." `[ Other keys ]` `[ Cancel ]`. Nothing is saved. |
| A saved shortcut stops registering (another app took it since, or at the next start) | `register` fails in `apply` | "⚠ Not working: another app or the system has `⌃⌥⌫`." `[ Try other keys ]` `[ Remove ]`. Also the count above the list, the dot on Settings → Shortcuts in the sidebar, and the History banner for "Open history" (as today), each a link to the row. |
| The system accepts it but cannot say whether it works (macOS; G6) | it cannot | After a global shortcut is saved, the row says "Press `⌃⌥⌫` now to test it." When the press arrives: "✓ Heard it." If the person moves on without it, the hint goes away; "Test it" stays in `⋯`. |

The system's own error text goes to the support details (Settings → About), not into the
sentence. On Wayland the group "From any app" shows one status for all its rows ("This
system does not let an app take keys from other apps. Set a key in your system's keyboard
settings that runs `clipcraft-cli show`."), the rows stay readable, and the chips are off.
The command line named there is the one #233 added; if it has no such command yet, the
sentence waits for it.

### 5.7 Restoring defaults

- **One shortcut**: `⋯` → "Restore default (`⌘P`)". If the default is now used by another
  action, the recorder opens on outcome (c) with the default as the chord heard.
- **One group**: a link at the group's title, shown only when the group has changes:
  "Restore this group".
- **All**: `[ Restore defaults… ]` asks first, and says what will change:

```
┌ Restore every shortcut? ────────────────────────────────────────────┐
│ 4 shortcuts go back to their original keys:                          │
│   Pin / unpin              ⌥⌘J  →  ⌘P                                │
│   Open history             ⌃⌥V  →  ⇧⌘V                               │
│   Clear history            ⌃⌥⌫  →  no key                            │
│   Pause or resume saving   no key  →  ⌥⌘P                            │
│ Shortcuts of snippets and folders are not changed.                   │
│                                  [ Cancel ]   [ Restore 4 shortcuts ]│
└──────────────────────────────────────────────────────────────────────┘
```

  Cancel has the focus. After it, one "Undo" in the toast puts all four back.
- **Undo**: every change (set, swap, take, remove, restore) is one step for `⌘Z` while the
  Shortcuts page is in front, and the toast's "Undo" for a few seconds. A swap undoes as one.

### 5.8 The same keys everywhere

One function formats a chord; nothing else writes a key.

| Form | macOS | Windows | Linux | Used for |
| --- | --- | --- | --- | --- |
| Compact | `⇧⌘V` | `Ctrl+Shift+V` | `Ctrl+Shift+V` | badges, menus, the strip, sentences |
| Keycaps | `⇧` `⌘` `V` | `Ctrl` `Shift` `V` | `Ctrl` `Shift` `V` | Settings, tours, the recorder |
| Spoken | "Shift Command V" | "Control Shift V" | "Control Shift V" | the accessible name, translated |
| Stored | `Cmd+Shift+V` | `Ctrl+Shift+V` | `Ctrl+Shift+V` | `settings.json` (§6.5) |

Rules:

- Modifier order is the system's: `⌃ ⌥ ⇧ ⌘` on a Mac, `Ctrl+Alt+Shift+Win` on Windows,
  `Ctrl+Alt+Shift+Super` on Linux (P11).
- Key names: arrows are `← → ↑ ↓` on every system. On a Mac `⏎ ⌫ ⌦ ⇥ esc Space`; elsewhere
  `Enter Backspace Delete Tab Esc Space`. Letters upper case. `F1`–`F12` as they are.
- A family is written once by the formatter: `⌘1–9`, `↑ ↓`. Two chords of one action are
  joined with the translated "or" in a sentence and shown as two chips in a list; the
  hand-written `⇧⌘H R G` becomes three rows.
- An action with no key shows `—` in a list, no badge on a button, and **its sentence
  changes** rather than showing a hole: a tour step or a hint has a second wording without a
  key ("Choose “Pin” in the item's menu.").
- **No translated sentence contains a key.** The key goes in as `{}` and the formatter fills
  it (P12). Changing "Pin / unpin" then changes its badge, its menu line, the strip, Settings,
  the tour step and the tray menu in the same frame.
- A tour step that waits for a key already waits for the action's event
  (`TourEvent::HotkeyPressed`, tours.md §3.5), so it keeps working with any key.

### 5.9 What cannot be changed, and why

Fixed rows are listed on the page with a lock and one of these reasons.

| Keys | Reason shown |
| --- | --- |
| `Esc`: cancel, close, clear the selection, leave a tour, stop recording | "Fixed: the one key that always gets you out." |
| `Tab`, `Shift+Tab`: next and previous control | "Fixed: moves between controls everywhere, for keyboard and screen-reader use." |
| `Enter`, `Space` on a focused button; `Enter` to use the selected item; `Enter` in a field | "Fixed." (More keys can be *added* to "Use the item"; Enter cannot be taken away.) |
| `↑ ↓ ← →` to move in lists, menus, the sidebar | "Fixed. You can add other keys for moving." (`⌃N` `⌃P` and the Vim keys become ordinary, changeable extra chords of "Move down" and "Move up".) |
| The text-field keys of §2.7 | "The system's text keys." They cannot be given to an action in any scope where a text field can have the focus, which is every list (the search box). |
| `⌘Q` on a Mac | "The system's key." On Windows and Linux "Quit ClipCraft" (`Ctrl+Q`) can be changed. |
| The digits of `⌘1–9` and `⌥⌘1–4` | The modifiers can be changed, as one row ("Use item 1–9: `⌘` + digit"); the digits cannot. |
| The letters of the "Paste as" chooser | "Fixed: each is the letter shown in the list." |
| The keys of a question from an AI tool (Deny has the focus; Esc denies) | "Fixed, so that a key typed for another app can never allow a change." (`ai_confirm_ui.rs:11`) |
| The open shortcut again (next item), with ⇧ (previous), letting go (paste) | "Follows “Open history”." Shown as read-only rows under it. |
| ⇧-click, ⌘-click, holding ⌘ / Ctrl for the badges, holding ⌥ / ⇧ while choosing | Not key presses; they stay settings in "How the keys behave". |

Everything else can be changed: the 6 global actions and most of the in-app ones.

### 5.10 Keyboard and screen-reader use of the editor

- **Moving**: Tab goes search → filter → "Restore defaults…" → the list → out. Inside the
  list `↑ ↓` move by row and `← →` move between a row's chips and its `⋯` (one Tab stop for
  the whole list, as the app's other lists). `Home` / `End` go to the first and last row;
  typing a letter does not jump (the search field is for that).
- **On a chip**: Enter or Space records · `⌫` or Delete removes (with Undo in a toast) ·
  the `⋯` menu opens with the system's context-menu key or from its button.
- **Recording**: starts on Enter; "Recording keys for Pin / unpin. Press the new keys.
  Escape cancels, Tab leaves." is announced. The chord heard is announced in its spoken form,
  then the result: "Free. Saved.", or "Option Command P is used by Pause or resume saving,
  everywhere in the window. Choose: swap, take it, other keys, cancel." The focus then sits
  on Cancel, and Tab reaches the radio choices and buttons in reading order.
- **Never a trap**: Esc and Tab are never recorded. A person who cannot press two keys at
  once uses the system's Sticky Keys (the recorder waits for a non-modifier key, so it works)
  or "Type the keys…".
- **Names and roles**: a chip is a button named "Pin / unpin, shortcut Command P, changed"; a
  fixed one is text named "Quit ClipCraft, shortcut Command Q, cannot be changed: the
  system's key". Group titles are headings. The status under a row is tied to the row as its
  description. Announcements use egui's AccessKit live region; `--screenshot` does not dump
  the accessibility tree, so these names are checked by unit tests on the built node names
  and by hand with VoiceOver, Narrator and Orca before the PR.
- **Looks**: a clash is an icon and a word, never only a colour; the listening box has a
  2-point accent ring (3:1 against the surface) and its text is at least 4.5:1 in every
  theme, High contrast included. Nothing blinks; with Reduce motion the ring does not pulse.
- **Targets**: chips and `⋯` are at least the control height (32 points) tall.

### 5.11 Words

One word per thing, in the four languages (GLOSSARY.md has "shortcut"; "keys" needs a row):

- **shortcut**: an action's key or keys, as a thing ("Restore every shortcut").
- **keys**: what is pressed ("Press the keys…", "Other keys"). Not "combination", "combo",
  "hotkey" or "binding" in the interface.
- **From any app** (not "global"); **Everywhere in the window**.
- The global actions are named as actions: "Open history", "Open Snippets", "Open Secrets",
  "Open Settings", "Clear history", "Paste next, one by one".
- **changed**, **Restore default**, **Remove**, **Swap**, **Take it**, **Other keys**.

## 6. Architecture

### 6.1 Where it lives: a new crate, `crates/clipcraft-keymap`

Chosen over putting it in `clipcraft-model`:

- `clipcraft-model` is "plain data types and their serde … a change there is a file-format
  change" (AGENTS.md). The registry is behaviour: defaults that grow with every feature,
  matching, clash rules, formatting. Putting it there would make every new shortcut look like
  a format change, and pull `clipcraft-i18n` into the model.
- It compiles without egui and without a system call, so it can be unit-tested for all three
  systems on one machine and its chord parser can be fuzzed (`crates/clipcraft-keymap/fuzz/`),
  as the other parsers of outside input are.
- **Only the stored shape goes into `clipcraft-model`**: one small type, `KeymapFile`, with
  its lenient reader (§6.5), because that *is* file format.

Dependencies: `clipcraft-keymap` → `clipcraft-model` (for `KeymapFile`) and `clipcraft-i18n`
(action and scope names, the spoken form). No `egui`, no `global-hotkey`. The app adds one
thin module, `apps/clipcraft/src/keymap.rs`, that turns `egui::Key` + `Modifiers` into the
crate's `Chord` and back, turns a `Chord` into a `global_hotkey::HotKey`, and holds the live
`Keymap`.

### 6.2 The types

```rust
/// The systems a default can differ on. The registry holds all three as data, never `cfg!`,
/// so a test on a Mac checks the Windows and Linux defaults too.
pub enum Os { Mac, Windows, Linux }

pub struct Mods { pub ctrl: bool, pub alt: bool, pub shift: bool, pub meta: bool } // meta: ⌘ / Win / Super
pub enum KeyCode { A, …, Z, Digit0, …, Digit9, F1, …, F24, Enter, Escape, Tab, Space, Backspace,
                   Delete, ArrowUp, …, Home, End, PageUp, PageDown, Comma, Period, Slash, … }
pub struct Chord { pub mods: Mods, pub key: KeyCode }

/// A stable name, part of the file format once shipped: "history.pin", "window.pause",
/// "global.open_history". Never renamed; a retired id stays in a list so it is not reused.
pub struct ActionId(pub &'static str);

pub enum Scope { Global, Window, Lists, History, Snippets, Secrets, Settings, Popup,
                 Dialog, Sheet, Chooser, Queue, Tour, TextField }

pub enum Remap {
    Free,                       // the person may change, add and remove
    ModifiersOnly,              // a family: ⌘ + 1–9
    AddOnly,                    // the default stays (Enter, arrows); more may be added
    Fixed(Why),                 // shown with its reason (§5.9)
}

pub enum When { Always, NotTyping, ListHasFocus, Setting(Flag), NotSetting(Flag) }
pub enum Flag { VimKeys, AltDeletes, ShiftPasteDeletes, TrayNumbers /* existing settings */ }

pub struct Default { pub os: OsSet, pub chord: Chord, pub when: When, pub only_in: Option<Scope> }

pub struct Action {
    pub id: ActionId,
    pub name: &'static str,     // English text = the i18n key
    pub scopes: &'static [Scope],
    pub defaults: &'static [Default],
    pub remap: Remap,
    pub family: Option<Family>, // Digits(1..=9), UpDown, LeftRight
}

pub static ACTIONS: &[Action] = &[ … ];   // the one registry
```

A `Keymap` is built from `ACTIONS`, the running `Os`, the person's `KeymapFile` and the global
shortcuts stored in the old fields:

```rust
impl Keymap {
    pub fn new(os: Os, file: &KeymapFile, globals: &GlobalShortcuts, dynamic: &[Dynamic]) -> (Keymap, Vec<Problem>);
    pub fn chords(&self, id: ActionId) -> &[Bound];                 // for handling
    pub fn action_at(&self, chord: Chord, active: &[Scope], state: &State) -> Option<ActionId>;
    pub fn label(&self, id: ActionId, form: Form) -> Option<String>; // for showing (§5.8)
    pub fn check(&self, id: ActionId, chord: Chord) -> Verdict;      // for the recorder (§5.5)
    pub fn set(&mut self, id: ActionId, chords: Vec<Chord>) -> Change;   // returns what to undo
    pub fn swap(&mut self, a: ActionId, b: ActionId, chord: Chord) -> Change;
    pub fn restore(&mut self, which: Which) -> Change;               // One(id) | Scope(s) | All
    pub fn to_file(&self) -> KeymapFile;                             // only what differs from the defaults
}
pub enum Verdict { Free, Blocked(Why), Clash(Vec<Other>), Shared(Vec<Other>), Advice(Vec<Note>) }
```

`dynamic` is the snippets' and folders' own global shortcuts (name and chord), so `check` can
name them; they stay stored where they are.

### 6.3 Matching and scopes

- **Exact modifiers.** `action_at` matches the four modifiers exactly, so `⌘P` is not `⇧⌘P`
  (C1, C2). The order of the handling code stops mattering.
- **Scopes overlap by a fixed table**, in the crate and tested:
  - `Global` overlaps every scope (the system takes the key first).
  - `Window` overlaps `History`, `Snippets`, `Secrets`, `Settings`, `Lists`.
  - `Lists` overlaps `History`, `Snippets`, `Secrets`, `Popup`.
  - `History`, `Snippets`, `Secrets`, `Settings` do not overlap each other. `Popup` does not
    overlap `Window` or the screens (the pop-up replaces the window).
  - `Tour` overlaps `Window`, the screens and `Popup`.
  - `Dialog`, `Sheet`, `Chooser` are modal: they overlap only `Global` and `TextField`.
  - `TextField` overlaps every scope where a field can have the focus; its keys are the
    reserved set of §2.7.
- **Two bindings clash** when they have the same chord on the same system, their scopes
  overlap, and their `When` can both be true (`Setting(X)` and `NotSetting(X)` cannot).
- **The app tells the keymap what is active** each frame (`[Window, Lists, History]`, or
  `[Popup, Lists]`, or `[Sheet]`) and the state (`typing`, `list_has_focus`, the flags). The
  rules now spread over `other_text_focused`, `list_may_take_edit_keys`, `enter_for_list`
  and `vim_may_take` become `When` values checked in one place; those functions stay as the
  state's sources.
- **In-app keys go by the key's meaning** (egui's logical key), global ones by position, as
  today (C10). `Chord` is the same type for both; the app module converts each way. The
  recorder shows the name the layout prints when the system gives it.

### 6.4 The system's keys and the advice list

Two tables in the crate, per `Os`, data only:

- `RESERVED`: chords that are refused (outcome b): the text keys in typing scopes, and for
  global shortcuts today's `reserved` list (`hotkeys.rs:92`) moved here unchanged.
  **Nothing is added to the refused list for global shortcuts**: `apply` checks stored
  shortcuts with the same rule, so a new entry would switch off a shortcut somebody already
  uses (the comment at `hotkeys.rs:89` says why). New knowledge goes to the advice list.
- `ADVICE`: chords that are allowed with a note (outcome e): S1–S3, S8, G1–G5. Each entry is
  a chord, a system (and for Linux, optionally GNOME or KDE), and one sentence in ClipCraft's
  own words, as an i18n key. Entries are facts checked on that system when they are added;
  the test only checks the table's shape.

### 6.5 Storage

Three rules: store only what the person changed; keep the old fields; never make an older
ClipCraft fail.

- **Global shortcuts stay where they are.** `hotkey_history`, `hotkey_snippets`,
  `hotkey_secrets`, `hotkey_clear`, `hotkey_settings`, `hotkey_queue`, and each folder's and
  snippet's `hotkey`, keep their names, their text form (`CmdOrCtrl+Shift+V`) and their
  meaning (empty = none). The keymap reads and writes them through `GlobalShortcuts`. So
  0.13 and older keep the person's global shortcuts after a downgrade, and backups, exports
  and imports are untouched.
- **In-app changes go into one new optional field** of `settings.json`:

```json
"keymap": {
  "macos":   { "history.pin": ["Alt+Cmd+J"], "window.pause": [] },
  "windows": { "history.pin": ["Ctrl+Alt+J"] }
}
```

  - One map per system, because the defaults differ per system and a backup can be restored
    on another one. A build reads only its own system's map and writes the others back
    untouched.
  - A key is an action id. The value is the action's whole list of chords: `[]` means "no
    key"; a missing id means "the default". Only actions that differ from the default are
    written, so a new default in a later version reaches everyone who did not change it.
  - Chord text is the grammar the global fields already use (`Ctrl`, `Alt`, `Shift`, `Cmd`,
    then a key name). `CmdOrCtrl` is read and never written here.
  - `#[serde(default, skip_serializing_if = "KeymapFile::is_empty", deserialize_with =
    "lenient")]`: the field is absent until the first change, so a file written by a person
    who never remaps is byte-for-byte what 0.13 writes.
- **Lenient reading, entry by entry** (as `tours`, `ai_tools` and `auto_backup` are read):
  - not an object → empty, and the rest of the file still loads;
  - an unknown system or action id → kept as it was read and written back (a newer version's
    entry survives this one);
  - a value that is not a list of strings, or a chord that cannot be read → that action uses
    its default, the raw value is kept, and Settings → Shortcuts says "1 saved shortcut
    could not be read" with the id;
  - a chord that is reserved, or clashes with another saved one → the earlier action in
    registry order keeps it, the other falls back to its default if that is free, else to no
    key, and the page shows it under "Not working or clashing". The file is not rewritten
    until the person changes something.
- **An older ClipCraft (≤ 0.13)** reads `settings.json` with no `deny_unknown_fields`, so it
  ignores `keymap` and loads everything else; the file is not set aside. When it next saves,
  it drops the field: the in-app changes are lost on a downgrade, the global ones are not.
  This is the same as every field added since 0.3 and is noted in the CHANGELOG.
- **`settings_rev` is not bumped**: no default changes.
- Backup, restore and "Start over" carry or clear the field with the rest of the settings;
  the restore test gets a file with `keymap` in it.

### 6.6 How a screen uses it

Handling:

```rust
// before
let pin = i.consume_key(Modifiers::COMMAND, Key::P);
// after
let pin = keymap::take(ctx, act::HISTORY_PIN);          // exact match, consumes the key and its text
```

`keymap::take` asks the `Keymap` for the action's chords, checks the active scopes and
`When`, and removes the key press (and the text it typed, as `keys.rs:575` does today for one
case, which also fixes C9). A screen may also ask once per frame for everything pressed:
`keymap::pressed(ctx) -> SmallVec<ActionId>` and `match` on it; the screens with many keys
(History, the pop-up) move to that form.

Showing:

```rust
// before
shortcut_badge(ui, &th::sc("⌘", "P"));
// after
if let Some(k) = keymap::label(ctx, act::HISTORY_PIN) { shortcut_badge(ui, &k); }
```

- `keys::lines` becomes a walk over `ACTIONS` filtered by scope: the strip and the Settings
  page cannot list a key that is not handled, or miss one that is (C7).
- Tours: `tour_catalogue/shared.rs:33` `caps(mods, key)` becomes `caps(action)`, and a step's
  text takes the label as `{}` with a second wording for "no key" (§5.8).
- The tray menu's accelerators (`tray.rs:353`, `:519`, `:532`) are built from the same labels.
- `theme::sc` and `per_os` stay for words that are not shortcuts; an ast-grep rule (§8)
  stops new key literals outside the crate.

Global shortcuts: `hotkeys::wanted` reads the six actions from the `Keymap` instead of
`HotAction::setting`; `check_shortcut`, `plan` and `apply` keep their behaviour, with `plan`'s
"already used by another shortcut" replaced by the keymap's `check` so the answer is the same
in the recorder and at start-up.

### 6.7 What stays out

- The recorder's capture (the AppKit monitor in `shortcuts.rs`, the only `unsafe` there)
  stays in the app.
- `global-hotkey` and its registration stay in `hotkeys.rs`.
- The MCP server and `clipcraft-cli` get no keymap tools: shortcuts are the person's own
  setting, and an AI tool changing what a key does is the kind of change
  [docs/dev/mcp.md](../dev/mcp.md) keeps away from tools.

## 7. Migration plan

Each step is one PR (one purpose), passes every check, and leaves the app working. Steps 1–4
change no behaviour and need no CHANGELOG line.

| Step | What | Behaviour |
| --- | --- | --- |
| 1 | **The crate.** `clipcraft-keymap` with the types, `ACTIONS` holding every row of §2 with today's defaults for the three systems, the formatter, the scope table, `check`, and the tests of §8. Nothing in the app reads it yet. A test in the app compares `keys::lines` with the registry's labels for every screen and system, so the registry is proven equal to today's list before anything moves. | None |
| 2 | **Showing.** `keys::lines`, the strip, the Settings reference, badges, menus, the detail panel, the tray menu and `caps` read labels from the keymap. `--screenshot` of every screen with `CLIPCRAFT_SHOW_HINTS=1` is the same before and after, except the rows of C7 that now appear (listed in the PR). | None but the missing rows |
| 3 | **Sentences.** The translated sentences that carry a key take it as `{}` (P12); all four locale files change in the same PR; the "no key" wordings are added. | None |
| 4 | **Handling, screen by screen**, each its own PR: (a) the window's keys, (b) Snippets and Secrets (`take_list_keys`), (c) History, (d) the pop-up, (e) sheets, the chooser, the queue and the tours. Each replaces `consume_key` with `keymap::take`; the screen's key tests stay and must pass unchanged. Matching becomes exact here; a test per screen presses each ghost chord of C2 and expects nothing. | Ghost chords stop (CHANGELOG: "Fixed") |
| 5 | **Storage.** `KeymapFile` in `clipcraft-model` with its lenient reader, the fuzz seed, the 0.13 round-trip tests. Still no UI: the field can only be written by hand. | None |
| 6 | **The editor**, in Settings → Shortcuts (after #345): the list, search, the recorder with the four outcomes, restore, undo, the status of global shortcuts, strings in four languages, screenshots. `HotAction`'s six boxes become six rows of the same list. | The feature (CHANGELOG: "Added") |
| 7 | **The owner's answers to §9** that change a default or a behaviour (C3, C4, S1–S3, G1), one PR each, each with its CHANGELOG line. | As decided |
| 8 | **Closing the door.** The ast-grep rule against raw key reads and key literals, README "Shortcuts" rewritten from the registry, ARCHITECTURE.md gets the crate, `docs/dev/testing.md` gets the new hooks (`CLIPCRAFT_KEYMAP=<file>` to render the page with changes, `CLIPCRAFT_OPEN_POPOVER=record-clash|record-blocked|record-advice`). | None |

Step 4 can stop after any screen: a screen not yet moved keeps its literals, and step 1's
comparison test keeps the registry honest about them. Step 6 must not land before step 4 is
complete, or a changed key would work on one screen and not on another.

## 8. Tests

In `clipcraft-keymap` (no egui, all three systems on any machine):

1. **No default clash.** For every `Os`, every pair of bindings with the same chord, scopes
   that overlap and `When` that can both hold fails the test, naming both actions, the chord
   and the system. This is the test the issue asks for; a new shortcut that collides cannot
   be merged.
2. **No default on a reserved key.** No default of a remappable action is in `RESERVED` for
   its scope and system.
3. **Ids are unique, stable and never reused**: the list of ids is pinned in a file under the
   crate's `testdata/`; removing or renaming one fails until it is added to `RETIRED`.
4. **Every action has a name with a translation** in all four languages (through the i18n
   check), and a spoken form.
5. **The scope table is symmetric**, and `Global` overlaps everything.
6. **Formatting**: each form of §5.8 for a table of chords on each system; modifier order;
   families; `None` for an action with no key.
7. **`check`**: free, blocked (each reason), clash, shared, advice; swap possible and not.
8. **`set`, `swap`, `restore`** return a change that, applied in reverse, gives the first
   keymap back (a property test over random sequences).
9. **`to_file` writes only differences**; `new(to_file())` gives the same keymap; a keymap
   with no change writes nothing.
10. **Lenient reading**: each case of §6.5, with the raw value kept; the fuzz target feeds
    arbitrary JSON to the reader and arbitrary text to the chord parser.

In `clipcraft-model`:

11. A `settings.json` with `keymap` loads into the 0.13 shape of `Settings` (the existing
    "older build" test, `store.rs:5306`) without an error, and one without it serialises
    with no `keymap` key.
12. The stored 0.6.2 and 0.13 test files (`apps/clipcraft/src/testdata/`) load, and their
    global shortcuts come out as the same chords.

In the app:

13. Step 1's comparison of `keys::lines` with the registry (removed when step 2 lands).
14. Per screen: each action's default chord triggers it; the ghost chords do not; a changed
    chord triggers it and the old one does not; typing in a field triggers nothing.
15. Global: a stored shortcut that clashes with an in-app one is reported (C8); the old six
    fields round-trip; a folder's shortcut appears in `check`'s answer.
16. The editor: recording each outcome, the focus after each, Esc and Tab while listening,
    undo of a swap, "Restore defaults" with its count, the names AccessKit gets for a chip in
    each state.
17. An ast-grep rule (`no-raw-key`): `consume_key`, `key_pressed` and `theme::sc` with a key
    literal outside `keymap.rs`, `shortcuts.rs`, the widgets that implement a control's own
    arrows, and tests.
18. Screenshots for the PR: the page, a search by keys, each recorder outcome, the restore
    question; English and Portuguese, light, dark and High contrast, 900 and 520 points wide.

## 9. Open questions for the owner

**Decided on 2026-12-08: the owner accepted every recommendation below (Q1–Q10), and confirmed Q9's reading.** The record is on issue #366.

| # | Question | Recommendation |
| --- | --- | --- |
| Q1 | **The Linux default for "Open history"** is `Ctrl+Shift+V`, which is paste in most terminals (G1). Change it for new installs? | Yes, for new installs on Linux only; existing files keep what they have. Pick the keys after trying two candidates on GNOME and KDE (`Ctrl+Alt+V`, `Alt+Shift+V`). Until then, show the advice line (§5.5 e) in the welcome and in Settings on Linux. Keep macOS and Windows as they are. |
| Q2 | **`⇧⏎` in the pop-up** (C3): make it "Paste as plain text" as in History? | Yes. It is what #31 intended and nobody relies on `⇧⏎` being a plain Enter. |
| Q3 | **`Ctrl+Space` on Windows and Linux** (C4, S2): the window's selection key and the pop-up's preview key. | Make the selection key `Shift+Space` on every system (as on the Mac and in the pop-up), and move the preview panel off `⌃Space` / `Ctrl+Space` (S1, S2) to a key the system does not take, chosen in step 7. Both stay changeable. |
| Q4 | **`Ctrl+Alt+arrows` and `Ctrl+Alt+P` / `1–4` on Windows and Linux** (S3, S4). | Keep them (they can now be changed), add the advice line on GNOME, and give "Previous / next Settings section" a second key. Decide a new default only if S4 is confirmed on a real European layout. |
| Q5 | **Exact matching** removes the ghost chords (C2): `⇧⌘P` will no longer pin. | Yes; it is required for remapping. One CHANGELOG line. |
| Q6 | **How many keys per action?** | Up to three. Today's seconds (`Ctrl+Tab`, `Delete`, `⌥P`, `⌃N`) need two, and one more leaves room for a personal one. |
| Q7 | **`Tab` in the pop-up** switches History / Snippets, so it cannot move the focus there. Keep it fixed, or make it changeable? | Changeable, default unchanged. A person who needs Tab for focus can move the switch to another key; the pop-up's controls then become reachable by Tab. |
| Q8 | **"Win" or "Super" on Linux** (P11). | "Super". |
| Q9 | **The issue says "the type shortcuts"** must keep working. This spec reads it as the shortcuts typed by hand with "Type the shortcut" and the snippets' and folders' own shortcuts, all of which stay stored as they are. If it means something else (a shortcut per kind of item in Settings → Types does not exist today), say so. | Confirm the reading. |
| Q10 | **Should the keymap go into the export of settings and to another computer?** It is in `settings.json`, so a backup carries it, per system. | Yes, as designed; no separate "export shortcuts" in this work. |


## 10. What was built in 0.15.0

The implementation (branch `wip/366-keymap`, milestone 0.15.0) follows §7 in order but stops
where the work was too large to land whole. **No screen is half-migrated**: a screen reads the
keymap for exactly the actions marked `Free` in the registry, and every other action is in the
registry with its real defaults and the reason `NotYet`, so a clash with it is found, it cannot
be taken, and it is not offered for remapping.

### 10.1 What changed in the code since the inventory was written

The inventory (§2) was checked against `release/0.15.0` at `3c954ff` before building on it.

- **#345 (0.14.0), Settings in four groups.** Settings has 14 sections, so `⌥⌘↑ ↓` walks 14
  (`help_ui.rs` pins it). Shortcuts is under "App", and the page now holds the settings that
  change keys: "Paste when I let go of the shortcut keys", "Vim keys in lists", "While
  choosing an item" (`⌥` deletes, `⇧` pastes and deletes), "Discover them" (badges and the
  strip). §5.2's "How the keys behave" group is these.
- **#369 (0.15.0), the text-rule catalogue.** A dialog (`settings_ui/rules_dialog.rs`) with keys
  of its own, none of them global and none changeable: while its search field has the focus,
  `↑ ↓` and `Page Up` `Page Down` move the selected entry and `⏎` adds it (or tries the text);
  on the tag chips `← →`, `Home` and `End` move between chips (one tab stop for the row) and
  `Space` or `⏎` switches one; `Esc` closes it. Added to §2.6 as "A list in a dialog".
- **#370 (0.15.0), the gallery of AI apps.** `ai_apps_ui.rs`: the cards are a grid with one tab
  stop; `← → ↑ ↓`, `Home` and `End` move between them (`ai_apps_ui.rs` reads them with
  `key_pressed` and holds the arrows with an `EventFilter`), `⏎` or `Space` opens a card, `Esc`
  closes the steps and the confirmation. Added to §2.6 as "A grid of cards". The confirmation
  that fixes what Run starts has the same Cancel-focused buttons as every question (§5.9).
- **Nothing else moved** that §2 lists: no default changed, and no binding was added or removed
  outside those two dialogs. The line numbers of §2 to §4 are stale (`app.rs` `global_keys` is
  `app.rs:2042`, `keys.rs::lines` starts at `keys.rs:58`); the names are right.
- `theme::os()` already tells GNOME from KDE (`XDG_CURRENT_DESKTOP`), but treats any other Linux
  desktop as GNOME. The keymap reads the variable itself (`Desktop::from_env_value`) so the
  GNOME warning (Q4) is not shown on XFCE or Cinnamon.

### 10.2 Where each step stands

| Step (§7) | State |
| --- | --- |
| 1 The crate | **Done**: `crates/clipcraft-keymap` (types, the registry of 83 actions (21 changeable, the rest `NotYet` or fixed) with today's defaults on three systems, the formatter, the scope table, `check`, `set` / `take` / `swap` / `restore` with undo, `to_file`, the advice and refusal tables) with 45 tests, and the test that no default clashes on any system. The comparison of `keys::lines` with the registry (§8, test 13) was **not** written: for the unmigrated screens `keys::lines` is still hand-written, and the registry rows were copied from the same inventory. |
| 2 Showing | **Done for the migrated actions only**: the strip, the Settings reference, the badges and tooltips (the sidebar's tab keys, the Saving row, the pop-up footer and its preview button, the Help button), the tray menu's Settings accelerator, the tour steps that name one of these keys, and the Settings text about the preview key read the keymap. Every other screen still writes its keys by hand. |
| 3 Sentences | **Not done.** About 30 translated sentences per language still carry a key literal (§2.8). The few that name a migrated key take it as `{}` (`Help and tours ({})`, `Preview ({})`, the welcome tour's Help line), with a second wording when the key is removed. |
| 4 Handling | **Done for (a) the window's keys** (tabs, Settings, Help, pause, clear, quit, the Settings sections) **and the pop-up's Tab and preview key**, with exact modifiers. (b) Snippets and Secrets, (c) History, (d) the rest of the pop-up and (e) sheets, the chooser, the queue and the tours are **not migrated**: they still match loosely, so the ghost chords of C2 still work there. Q5 is therefore done for the migrated actions only. Two guards keep the loose screens from undoing a remap: the window's keys are read before every other key of the frame, and the pop-up's before its loose ones; and a key moved off a migrated action, or that key with Shift or ⌥ added, is dropped when nothing in front has it now (`keymap::drop_freed`), so a freed ⌥⌘1 does not reach History's ⌘1. |
| 5 Storage | **Done**: `clipcraft_model::keymap_file::KeymapFile` (the raw per-system maps, read leniently, written back as read), the `keymap` field of `Settings`, the test that an older build (the `Settings044` shape) reads a file that has one, that the store does not set it aside, and that a backup carries it per system. The fuzz target for the chord parser and the reader was **not** added. |
| 6 The editor | **Done, in part**: one row per changeable action with up to three keys, recording with the keyboard and by typing the keys, the clash question (swap, take it, other keys, cancel; "use it anyway" for a warning), "Restore default" per shortcut, "Restore defaults…" for all with the list of what changes, one Undo, search by words, the screen reader names and the live announcements. **Left**: search by pressing keys (§5.3), the filter, "Restore this group", the per-row status of a global shortcut that stopped registering (§5.6: the old red block under the group is kept), the "Test it" step, `⌘Z` for the page's Undo (the Undo button is there), the list of the fixed shortcuts with their reasons (the old hand-written reference is kept below the editor), and the Wayland note. |
| 7 The owner's answers | **Q2, Q3, Q4, Q7 done; Q1 is a warning only**: see §10.3. |
| 8 Closing the door | **Not done**: no ast-grep rule against raw key reads (most screens still have them), and the README "Shortcuts" is not generated. `docs/dev/testing.md` has the new hook, `ARCHITECTURE.md` and `AGENTS.md` list the crate. |

### 10.3 The decisions, as built

- **Q1.** A line under the global shortcuts on Linux: "Ctrl+Shift+V also pastes in most Linux
  terminals…", and the same sentence as a note when a person records it. **The default is not
  changed**: the candidates (`Ctrl+Alt+V`, `Alt+Shift+V`) have to be tried on GNOME and KDE
  first, which was not possible in this build. For a change to a new default for new installs
  only, `Settings::first_install` is the place (it already carries one new-install difference).
- **Q2.** `⇧⏎` in the pop-up pastes a History item as plain text (a snippet is what it is; several
  picked items are joined as before). Taken exactly, before the plain Enter.
- **Q3.** `Shift+Space` adds to or takes out of the selection on every system, in the window and
  the pop-up (it was `Ctrl+Space` on Windows and Linux in the window); in the search box it works
  only while the box is empty, as it already did on a Mac. The preview panel left `⌃Space` /
  `Ctrl+Space` for **`⇧⌘Y` / `Ctrl+Shift+Y`**, chosen because no system, text field or other key of
  ClipCraft uses it, it needs no layout-dependent punctuation and it is the same on every
  system. This is a choice made while building; the owner may pick another (it is one default in
  the registry and changeable by the person).
- **Q4.** `Ctrl+Alt+arrows`, `Ctrl+Alt+P` and `Ctrl+Alt+1–4` stay. On GNOME, giving `Ctrl+Alt+`
  an arrow shows "moves between workspaces in GNOME" (the first warning in the advice table).
  The Settings sections got a second key on Windows and Linux: `Ctrl+PageUp` / `Ctrl+PageDown`.
  The AltGr warning of S4 was **not** added: it is unverified on a real German or Polish layout.
- **Q5.** Exact modifiers for the migrated actions (see step 4).
- **Q6.** Up to three keys per action (`MAX_CHORDS`); a saved list is cut to three. A shortcut
  that works from any app has one (`Keymap::max_chords`): it is kept in its old one-key field.
- **Q7.** The pop-up's History / Snippets switch is `popup.switch`, default `Tab`, changeable.
  With Tab given up, Tab (and `Shift+Tab`, which used to switch too) moves between the pop-up's
  controls. `Tab` can be restored but never recorded (Tab leaves the box without changing
  anything).
- **Q8.** `Super` on Linux, `Win` on Windows, in the keymap's display and its spoken form. The
  older recorder's own text (`platform::pretty_hotkey`, the "Type the shortcut" builder) still
  says `Win` on Linux (P11 stays open there).
- **Q9, Q10.** As decided: the folders' and snippets' own shortcuts stay where they are, are
  named when one clashes, and cannot be taken from the page (the sentence sends the person to
  the Snippets screen); the keymap is in `settings.json`, per system, and travels with backups.

### 10.4 Deviations from §5 and §6, and why

- `Keymap::check` answers with a `Report` (blocked, already, clashes, shared, advice) rather than
  the `Verdict` enum: the page shows a clash and a warning together.
- `Remap` has `Free` and `Fixed(why)`; there is no `ModifiersOnly` or `AddOnly` yet. `⌘1–9` is
  one action with nine chords and `Fixed(NotYet)`; `⌥⌘1–4` are four actions.
- The recorder is in the row and the question under it, as §5.4 and §5.5 draw them, but chips are
  one tab stop each (not one for the whole list), and `← →` do not move between chips.
- The registry has no `Setting` / `Flag` consumers yet: the `When` values are there (and tested)
  for History's `⇧⏎` and the Vim keys, but only the migrated, always-on actions read the keymap.
- Chords are by what the key types (egui's logical key) for in-app keys, as §6.3 says, and the
  global ones keep the library's own names.

### 10.5 The second part (#376)

Every screen is on the keymap now, so §10.2's "not migrated" rows no longer hold, and the
`NotYet` reason is gone: an action is changeable (`Free`) or fixed for a reason a person is told
(`Esc`, `Tab`, `Keys`, `TextKeys`, `System`, `Chooser`, `Follows`, `Setting`; the page lists them
under "Fixed shortcuts" with the sentence for each). What was built, against the steps of §7:

| Step | State |
| --- | --- |
| 4 Handling | **Done** for History, Snippets, Secrets, the whole pop-up, the sheets, the chooser, the paste queue and the tour card (and the "Undo delete" key). Each reads `keymap::take_in` / `take_with` / `pressed_in` with exact modifiers; a key kept from the defaults keeps where and when it works (`Delete` outside a text field, the pop-up's `⌥P`). The loose-key guard of #366's review (`drop_freed`) is removed with its test; each screen has a test that a remapped key works and the old one and its ghosts do not (`history_ui`, `snippets_ui`, `keys` for Snippets and Secrets, `popup`, `ask_ui`, `queue`, `tour_offer`). Q5 holds everywhere: `⇧⌘P` no longer pins, `⌥⏎` no longer uses an item, `⇧⌘Z` no longer undoes a delete. |
| 2 Showing | **Done.** `keys::lines`, the strip, the reference, every `.hint_action(id)` badge, the menus, the pop-up's strip, the tour steps (`caps_for`) and the row numbers read the keymap. `theme::sc` with a key literal is left in the components gallery only. |
| 3 Sentences | **Done** for the 22 translated sentences that carried a key: each takes it as `{}` from the keymap (`keymap::key_or_none`, `pair_or_none`, `quick_or_none`), and a removed key reads "(no key)" instead of leaving a hole. The Mac and non-Mac pairs of one sentence became one string, so the English text is the new key; `Return` is gone as a word. A second, key-less wording of each sentence was **not** written: "(no key)" stands for it. |
| 6 The editor | The rest of the list: search by pressing keys ("Find by keys": it lists what has the chord, and says whether those meet), the filter (All, Changed, Not working), "Restore this group", a row's status when a global shortcut did not register (`HotkeysState::failed`), "Test it" for the global shortcuts (the press is heard and does not act), `⌘Z` for the page's Undo, the fixed shortcuts with their reasons, the Wayland note, and `←` `→` between the chips of a row. The chips are still one tab stop each, not one for the row. |
| 8 Closing the door | **Done** except where noted. The ast-grep rule `no-raw-key` (`consume_key`, `consume_shortcut` and `key_pressed` outside `keymap.rs` and tests; a text row's own Enter and a control's own arrows say so on the line), §8 test 13 (`keys::tests::every_screen_lists_the_keys_of_its_registry_actions`, on every system), the README table checked against the defaults (`the_readme_lists_the_registrys_keys`) and the fuzz targets `chord` and `keymap` (`crates/clipcraft-keymap/fuzz`). `fuzz.yml` lists them (its own commit: a workflow change). |

Registry changes this made: `list.quick` became nine actions (`list.quick_1` to `_9`, retired id
`list.quick`), the Vim letters left `list.up` and friends for four fixed actions (`list.vim_*`: they
follow the setting, so changing "Move up" does not drop them), `tour.stay` became `tour.stay_next`
and `tour.stay_back`. A custom list keeps `when` and `only_in` for a chord the action had by
default, and a chord's clash check uses the action's own `when` for it.

**Bugs fixed first.** A Mac's recorder named a key by its place on a US keyboard while matching
used what it types, so `⌘A` on AZERTY was recorded as `⌘Q`; both go by the same rule now
(`shortcuts::event_key`, `mac_recorded_key`, tested with a layout fake). A shifted symbol (`⇧⌘1`,
which the window reports as `!`) is folded onto its key and its Shift, so it fires. A character egui has
no key for (AZERTY's `&` on the key printed 1, QWERTZ's `"` on ⇧2) reaches the window as the key's
place, so the recorder names it by its place too; a key with no place on a US keyboard (ABNT2's `/?`)
is named by what it types. The older
recorder and stored shortcuts say Super on Linux (P11).

**Left for real hardware or later:** Q1 (the Linux default of "Open history"), S4 (the AltGr warning),
a key-less second wording of each sentence, and one tab stop per row of chips.
