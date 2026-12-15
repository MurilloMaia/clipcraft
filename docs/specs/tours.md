# Tours: in-app help spec

Status: built (T1–T9, #165–#185), documented (T10, #162) and audited (T11, #163; §12).
Written against `main` at 0.6.2 (after #144 split `app.rs`). The owner settled every
open question on 2026-11-27 (§11), and the rollout is tracked as issues #153–#163 in the "0.7
In-app tours" milestone (§10). Where the code and this spec differ, the code wins: the "As
built" notes below say where, and ARCHITECTURE.md ("In-app tours") describes the code.

This spec covers in-app help for ClipCraft. Every user flow gets a short interactive tour the
person can skip. A tour points at the real widget, waits for the person to really do the
action, and notices when they have done it. It never changes their real history, Secrets or
Snippets.

It builds on:

- [slate.md](slate.md) (tokens, components, accessibility rules) and
  [slate-audit.md](../archive/slate-audit-2026-11.md) (what was built);
- [../wireframes/FEATURES.md](../wireframes/FEATURES.md) (the feature inventory, written at 0.4.3:
  where it and the code disagree, the code wins);
- the code at 0.6.2: `shell.rs`, `history_ui.rs`, `detail.rs`, `widgets.rs`, `hotkeys.rs`,
  `window.rs`, `secrets.rs`, `importer.rs`, `screenshot.rs`, `hooks.rs`, plus `app.rs`,
  `onboarding.rs`, `popup.rs`, `store.rs` and `theme.rs`, where the flows start.

Words used here:

- A **tour** is a short, ordered list of **steps** about one flow.
- An **anchor** is the widget a step points at.
- A **coach mark** is the card beside the anchor plus the ring around it.
- **Practice mode** (the sandbox) is a memory-only copy of the app's data that a tour shows in
  place of the person's own data.
- The **hub** is the list of every tour (Settings → Help).

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Inventory of user flows](#2-inventory-of-user-flows)
3. [Tour model](#3-tour-model)
4. [Safety of the person's data](#4-safety-of-the-persons-data)
5. [UI in egui](#5-ui-in-egui)
6. [Accessibility](#6-accessibility)
7. [Copy](#7-copy)
8. [State and persistence](#8-state-and-persistence)
9. [Testing](#9-testing)
10. [Rollout: proposed issues](#10-rollout-proposed-issues)
11. [Decisions](#11-decisions)
12. [As built: where the app differs from this spec](#12-as-built-where-the-app-differs-from-this-spec)

---

## 1. Goals and non-goals

### Goals

- A new user reaches the core loop in about one minute: copy as usual, press the shortcut,
  pick, paste. They also know where help lives.
- Every flow in §2 has a tour, and every tour can be found and replayed from one place.
- A tour teaches by doing. Each step either just shows something (Next) or waits for a real
  action, and always has a way out ("Show me", "Skip").
- A tour can never add to, change or delete the person's history, Secrets or Snippets. It
  never writes the system clipboard and never touches the system vault. §4 says how.
- The overlay follows Slate: tokens, all 6 themes and 7 accents, the contrast bar of slate.md
  §7.3, full keyboard use, screen-reader names, and Reduce motion.
- It is cheap to keep in sync. Tests fail when an anchor disappears, a string lacks Portuguese,
  or a step can't be drawn.

### Non-goals

- No video, animation files, web view or remote content. Tours are code and strings in the
  binary, with no network.
- No analytics. ClipCraft sends nothing (README "Privacy"), so tour completion is never
  reported anywhere.
- No coach marks in the native tray menu. egui can't draw over it, so the tray tour explains
  it from inside the window (§2, F15).
- No change to the existing welcome sheet's three pages (`onboarding.rs`). The welcome tour
  starts after the sheet, from its last page (§3.2).
- No redesign of any screen. Tours only add the overlay, the hub, a status-bar Help button,
  and anchors on existing widgets.

---

## 2. Inventory of user flows

The list comes from the code, then was checked against FEATURES.md and the README. Each flow
says what the person wants (goal), the steps as built, how macOS, Windows and Linux differ, and
the code where it starts (the place a tour's detection hooks in, §3.5).

Shortcuts are written the macOS way. Off the Mac, ⌘ is Ctrl, ⌥ is Alt, ⇧ is Shift and ⏎ is
Enter (`theme::sc`, `views::hotkey_keys`). Where a key differs by more than that, the row says
so. Tour copy never hard-codes the global shortcut: it shows the person's own, from
`Settings::hotkey_history`.

### 2.1 Ranking

The flows are ranked by value to a new user: how soon they need it, times how often they use
it, times how likely they are to miss it alone. The rank sets the build order (§10) and the
hub's order (§3.7).

| Rank | Flow | Tour id | Why this rank |
|---|---|---|---|
| 1 | F01 First run and permissions | `welcome` | Without the shortcut and (on macOS) the paste permission, the app looks like it does nothing |
| 2 | F02 Global shortcut and the pop-up | `popup` | The core loop. It happens in another app, so people don't find it alone |
| 3 | F03 Using an item from the window | `history` | Enter, double-click, ⌘1–9, Copy only: daily use |
| 4 | F04 Search and filters | `search` | A history is only useful once it can be searched |
| 5 | F05 Pinning (favourites) | `pins` | Keeps the few things people reuse at the top |
| 6 | F06 Sensitive and temporary items | `temporary` | Surprising if not explained ("where did my password go?") |
| 7 | F07 Secrets | `secrets` | The main reason to choose ClipCraft (README "Why ClipCraft?") |
| 8 | F08 Snippets | `snippets` | High value, but a deliberate setup task |
| 9 | F09 Deleting, undo and clearing | `delete` | Needed once something wrong is saved. Undo is easy to miss |
| 10 | F10 The detail view | `detail` | Code, format, add to Snippets, More menu |
| 11 | F11 Pictures | `pictures` | Only for people who copy pictures |
| 12 | F12 Privacy controls | `privacy` | Pause, skip one copy, exclude apps, ignore patterns |
| 13 | F13 Appearance and language | `appearance` | Themes, accents, density, size, language, motion |
| 14 | F14 Shortcuts and key hints | `shortcuts` | Hold ⌘ for badges, change any shortcut |
| 15 | F15 Tray, closing and quitting | `tray` | Where the app went when the window closed |
| 16 | F16 Import and export | `import-export` | Once, when moving in or out |
| 17 | F17 Pop-up options | `popup-options` | Fine tuning |
| 18 | F18 Updates | `updates` | Rare, and About explains itself |
| 19 | F19 Is everything working? (health) | `health` | When something seems broken |
| 20 | F20 Restore factory settings | `reset` | Rare, risky, already guarded |
| 21 | F21 "Start fresh" for an unreadable history | `start-fresh` | Only when `history.db` can't be read. Offered then, never otherwise |
| 22 | F22 What gets saved (Settings → Content types) | `types` | Explains why a copy wasn't saved, and turns on code detection. Most people never need to change it |
| 23 | F23 Order and duplicates | `order` | Changes how the list behaves, so worth knowing, but the defaults suit most people |
| 24 | F24 The menu-bar / tray menu's options | `menu` | Fine tuning of a menu people already use |
| 25 | F25 Copied files | `files` | Only for people who copy files; offered the first time one shows up |
| 26 | F26 AI tools | `ai-tools` | Off by default, and what a tool can and cannot get is the first question people ask |
| 27 | F27 Backups and storage | `backups` | Set up once; Restore and Free up space are rare and guarded |

F25 to F27 came with catalogue revision 3 (0.15.0, §8.3). They are numbered in the order they
were added; in `TourId::ALL`, and so in the hub, each sits beside its neighbour: `files` after
`pictures`, `ai-tools` after `privacy`, `backups` after `import-export`.

"Favourites" in the brief means pins. The app has no separate favourites, and this spec adds
none.

### 2.2 The flows

#### F01 First run and permissions (`welcome`)

- **Goal:** set ClipCraft up so it can be opened from any app and can paste, and know that it
  keeps things private.
- **Steps today:**
  1. No `settings.json` means a new install. `Store::load_from` sets `first_run`, and
     `ShelfApp::new` opens the welcome sheet (`Dialogs::open_welcome`).
  2. Page 1, Start: language (Match system / English / Português), "Copy as you always do",
     and the shortcut with Change (the shortcut recorder,
     `RecKey::Action(HotAction::History)`). A shortcut the system refuses shows as a Danger
     status line.
  3. Page 2, Paste (macOS only): "Let ClipCraft paste for you" with the paste-permission row:
     Ask for permission (`platform::ask_paste_permission`) and Open Accessibility settings.
  4. Page 3, Privacy: a line that matches the sensitive-text settings, the update-check line,
     and on a Mac where Clipy's settings exist, "Bring my Clipy settings over" (an unticked
     tick box, #9).
  5. "Start using ClipCraft" (⏎) or Skip (esc). Either way `first_run` becomes false.
  6. Later, the system asks once more on the Mac. The first time a secret is saved or used, the
     Keychain asks to let ClipCraft use it ("Always Allow" stops it asking again). Unsigned
     builds may ask again after an update (README "Install").
- **Platform differences:**
  - macOS: three pages. The Accessibility permission is needed for pasting
    (`AXIsProcessTrusted`). Without it, choosing an item only copies it, and History shows the
    "macOS is blocking paste" banner with Fix…. The Keychain prompt comes with the first secret,
    never at start-up ("Opening the app never touches the Keychain", ARCHITECTURE).
  - Windows: two pages, with no paste permission. Credential Manager doesn't prompt.
    SmartScreen warns once at install time; that happens outside the app.
  - Linux: two pages. Pasting needs no permission. Secret Service may ask to unlock the login
    keyring the first time a secret is used. If no Secret Service runs, saving a secret fails
    with "Couldn't save the secret in the system vault." On Wayland, global shortcuts may not
    work, and excluding apps and showing the source app don't work (README "Linux"). The tray
    needs StatusNotifierItem (GNOME needs the AppIndicator extension).
- **Code:** `onboarding.rs` (`Welcome`, `welcome_ui`, `WelcomePage::all`),
  `views::paste_permission_row`, `platform::can_paste`, `history_ui::history_banner`.

#### F02 Global shortcut and the pop-up (`popup`)

- **Goal:** from any app, get something back and paste it there, without leaving the keyboard.
- **Steps today:**
  1. Press the history shortcut (default ⇧⌘V). `hotkeys::handle_global_hotkeys` either opens
     the pop-up (`OpenMode::Popup`, the default) or shows the full window.
  2. The pop-up opens where Settings → Pop-up says: at the pointer, under the menu-bar icon, in
     the middle, or at the last place. It is the same window, turned into a borderless 380 × 480
     list, or 720 × 480 with the preview.
  3. Type to search. ↑ ↓ move. ⏎ pastes (or copies, if "Paste automatically" is off). ⌘⏎ or
     ⌘-click copies only. ⌘1–9 picks a row. ⇥ switches between History and Snippets. ⌃Space
     shows or hides the preview. Esc closes.
  4. Picking steps aside (`platform::hide`) and, if allowed, presses ⌘V in the app you were in
     350 ms later (`monitor::paste_into_front_app`).
  5. The snippets shortcut (default ⇧⌘B) opens the pop-up on Snippets. Each folder's own
     shortcut opens it on that folder.
  6. Clicking into another app closes the pop-up (`app.rs`: focus lost after focus was seen).
- **Platform differences:** the paste permission as in F01 (macOS). On Linux under Wayland the
  global shortcut may never arrive. The History banner and Settings → Shortcuts then say
  "Global shortcuts are unavailable". "Under the icon" needs a tray icon, and falls back to the
  middle of the screen.
- **Code:** `hotkeys.rs` (`HotAction::History`, `handle_global_hotkeys`),
  `popup.rs` (`open_popup`, `open_popup_folder`, `popup_ui`), `app.rs` (`pick`).

#### F03 Using an item from the window (`history`)

- **Goal:** find an item in the window and use it.
- **Steps today:**
  1. Open the window: the tray's Open ClipCraft…, the shortcut in full-window mode, or the
     pop-up's Window button.
  2. Click a row, or use ↑ ↓, to select it. The detail panel shows it.
  3. Use it with ⏎, a double-click, Paste in the action row, or ⌘1–9. Copy only is ⌘⏎,
     ⌘-click or the Copy only button.
  4. Optional: hold ⌥ while choosing to delete the item afterwards, or hold ⇧ to paste and then
     delete. Both are settings in Settings → Shortcuts, off by default.
- **Platform differences:** keys as above. Delete is ⌘⌫ (Ctrl+Backspace). Clear history is ⌥⌘⌫
  on macOS and Ctrl+Shift+Delete elsewhere, since Ctrl+Alt+Backspace ends an X11 session
  (slate.md §11).
- **Code:** `history_ui.rs` (`history_tab`, `row`, `history_keys`, `click_how`),
  `detail.rs` (`action_row`), `app.rs` (`pick`, `use_clip`).

#### F04 Search and filters (`search`)

- **Goal:** narrow the history down to what they want.
- **Steps today:**
  1. ⌘F or click the search field ("Search history", with the quiet ⌘F hint). Typing narrows
     the list. The ✕ button clears it. Esc clears the text, then (when empty) hides the window.
  2. The search mode is set in Settings → General: Smart (default), Exact words, Letters in
     order (fuzzy, "mtng" finds "meeting"), or Pattern (regex).
  3. Filters sit in the sidebar under History: All, Text, Images, Pinned, Temporary and
     Secrets, each with a count. A filter with nothing in it is hidden. Below 860 pt the sidebar
     is a rail, and the filters become one pop-up button beside the search field ("All 18").
  4. No match: "No matches", then "Nothing matches “…” in …", then Show all.
- **Platform differences:** none beyond the keys.
- **Code:** `history_ui.rs` (`search_box`, `Filter`, `empty_state`), `shell.rs`
  (`NavTarget::Filter`, `sidebar_contents`), `search.rs`.

#### F05 Pinning (`pins`)

- **Goal:** keep reused items at the top, safe from Clear history (when "Keep pinned" is
  chosen) and from the history limit.
- **Steps today:** ⌘P, the row's pin button (on hover or focus), or the detail panel's pin
  button (`toggle_pin`). Pinned items sit in the "Pinned" section above "Recent", and the
  Pinned filter lists them. In the pop-up, ⌘P too. Secrets can be pinned in history from the
  Secrets screen (Pin in history).
- **Platform differences:** none beyond the keys.
- **Code:** `history_ui.rs` (`toggle_pin`, `row_icon_button`), `detail.rs` (`action_row`).

#### F06 Sensitive and temporary items (`temporary`)

- **Goal:** understand why some items are hidden and vanish, and control it.
- **Steps today:**
  1. Copying a card number (Luhn), a key (`ghp_`, `sk-`, `AKIA`, JWT…) or a password-like word
     makes a temporary, hidden item (`detect_sensitive`). It is never written to disk.
  2. The row shows a countdown. The detail panel shows "Removes itself in …" with a bar that
     turns red in the last 10 s.
  3. Show / Hide (⌘I) reveals the value for 10 s, or until the window loses focus.
  4. Keep (⌘T) makes it a normal item. Save to Secrets… (⌘S) moves it to the vault.
  5. Settings → Privacy & secrets sets the time (10 s to 1 h), wiping the clipboard, and what
     to do with sensitive text (make temporary / don't record / keep hidden).
- **Platform differences:** on macOS, copies that password managers mark as confidential or
  short-lived follow Settings → Privacy & secrets → Confidential copies (`platform::clipboard_marks`). Elsewhere those marks
  aren't read.
- **Code:** `store.rs` (`detect_sensitive`, `expire`), `history_ui.rs` (`toggle_temporary`,
  `toggle_reveal`), `detail.rs` (`countdown`), `app.rs` (`expire_reveals`).

#### F07 Secrets (`secrets`)

- **Goal:** keep a password, card or token under a name, in the system vault, and paste it
  without it ever entering the history.
- **Steps today:**
  1. From History: More → Save to Secrets… (⌘S), or the Save to Secrets… button on a temporary
     item. The dialog asks for Name and Secret, with Show (`save_clip_to_secrets`,
     `secret_dialog_ui`).
  2. Or in Secrets: New secret (⌘N).
  3. The Secrets screen: Find by name, the list, and the detail (masked value, Paste, Copy
     only, Show ⌘I with auto re-mask, Pin in history, Change value…, Delete with an in-place
     "Delete secret").
  4. In History a secret shows only 🔒 and its name, with Open in Secrets (⌘O) and Remove from
     history ("The secret itself stays saved in Secrets").
  5. Using a secret never adds it to the history. With "also wipe the clipboard" on, the
     clipboard is wiped after the temporary time.
- **Platform differences:** "Stored in" names the vault: your macOS Keychain, Windows Credential
  Manager, or Secret Service. The first use prompts on macOS (Keychain) and may prompt on Linux
  (keyring unlock). Windows doesn't prompt. With no Secret Service on Linux, saving fails with
  an error toast.
- **Code:** `secrets.rs` (`Vault`), `secrets_ui.rs`, `store.rs` (`add_secret_in`,
  `read_secret_in`, …), `app.rs` (`use_secret`, `toggle_secret_shown`).

#### F08 Snippets (`snippets`)

- **Goal:** keep reusable text (and pictures) in folders and paste them by shortcut or from the
  pop-up.
- **Steps today:**
  1. Snippets screen: folders in the sidebar (All snippets, each folder with count and
     shortcut), New folder (⇧⌘N, `new_folder`).
  2. New snippet (⌘N). The editor has Title, Shortcut to paste this snippet, Description (shown
     in the pop-up), Folder, Show as (code language), Format, the text box, and Insert {date} /
     {time} / {clipboard}.
  3. The folder's ··· pop-over has the name, a shortcut to open the folder, "Show in the
     menu-bar menu and the snippets pop-up", Import…, Export… and Delete folder (asks in place).
  4. Use a snippet: ⏎, double-click, ⌘1–9, its own global shortcut, the snippets shortcut
     (⇧⌘B) in the pop-up, or the tray menu.
  5. From History: More → Add to snippets ▸ a folder (⇧⌘S).
- **Platform differences:** "Bring Clipy's settings over…" (Backup & data) only on macOS (Clipy is a Mac app). The
  pop-over's switch reads "menu-bar menu" on macOS and "tray menu" elsewhere.
- **Code:** `snippets_ui.rs` (`snippets_tab`) and `snippets_ui/` (`snippet_editor` in `editor.rs`,
  `folder_popover` and `new_folder` in `folders.rs`), `history_ui.rs` (`add_clip_to_folder`), `app.rs` (`use_snippet_id`).

#### F09 Deleting, undo and clearing history (`delete`)

- **Goal:** remove what shouldn't be there, recover from a mistake, start over.
- **Steps today:**
  1. Delete one item: ⌘⌫, the row's bin, or the detail's bin (`delete_from_list`,
     `delete_clip`). The toast "Deleted · Undo" lasts 5 s (`undo::UNDO_SECS`). ⌘Z undoes it
     ("Restored", or "Couldn't bring it back").
  2. Clear history… (⌥⌘⌫, the tray, the pop-up footer): the dialog offers Cancel, Clear
     everything, or Keep pinned, clear the rest (`request_clear`, `clear_dialog`,
     `clear_history`). "Ask before clearing" is a setting.
  3. Automatic deletion (Settings → History & clearing): clear when ClipCraft quits; clear every hour,
     day or week; remove items older than N days ("Remove old items?"). Lowering the history
     limit asks first ("Lower the history limit?").
  4. Snippets and secrets delete in place, with a question first. Snippets keep Undo. Secrets
     can't be undone.
- **Platform differences:** Clear history keys as in F03.
- **Code:** `app.rs` (`delete_clip`, `undo_delete`, `undo_keys`, `request_clear`,
  `clear_history`), `views.rs` (`clear_dialog`), `undo.rs`, `settings_ui.rs`
  (`lower_or_ask`, `lowering_dialog`).

#### F10 The detail view (`detail`)

- **Goal:** see everything about an item and act on it.
- **Steps today:**
  1. The header has the kind tile, the title and a badge.
  2. The action row has Paste (or Copy), Copy only, Pin, More, and the bin
     (`detail::action_row`, which fits itself to the width with `RowFit`).
  3. The content box. Code is coloured, with a language menu and Format (⇧⌘F; "Formatted",
     "Already tidy", "Couldn't format").
  4. Details: Copied, Last used, Times used, Size, From.
  5. More ▾: Save to Secrets… (⌘S), Make temporary / Keep (⌘T), Add to snippets ▸ (⇧⌘S),
     Show as code ▸ (⌘E).
  6. The panel can be resized (300 up to what leaves the list 320).
- **Platform differences:** none beyond the keys.
- **Code:** `detail.rs` (`history_detail`, `action_row`, `lang_menu`), `history_ui.rs`
  (`toggle_code`, `format_clip`, `set_clip_lang`).

#### F11 Pictures (`pictures`)

- **Goal:** get copied pictures back.
- **Steps today:** a copied picture becomes a history row with its thumbnail in the 24 pt tile
  ("Picture 320 × 200"). The detail panel shows the preview, a name you can change, and its
  dimensions. The Images filter lists them. In the pop-up, picture rows can be taller (Settings
  → Pop-up → Pictures in the list). Settings → Content types → "Save pictures" turns them off. Pictures
  can become picture snippets (they lose the picture across export and import, #120).
- **Platform differences:** none in the app. What counts as a picture on the clipboard is up to
  `arboard`.
- **Code:** `store.rs` (`add_image`, `put_image`, `image`), `views.rs` (`Media`), `detail.rs`.

#### F12 Privacy controls (`privacy`)

- **Goal:** decide what is saved.
- **Steps today:**
  1. Pause saving: the sidebar's "Saving copies" switch, ⌥⌘P, or the tray's Pause saving. While
     paused, a banner says "Paused. New copies aren't saved." with Resume
     (`toggle_saving`).
  2. Ignore next copy: the tray menu (`Store::ignore_next`).
  3. Excluded apps (Settings → Exclusions): ignore listed apps, or all except listed; the app
     picker (`07-09`), "Recent apps".
  4. "Don't save text like this": 6-digit codes, long numbers, words, advanced patterns.
  5. "Last copy: from {app} — saved / not saved (reason)" in the status bar.
- **Platform differences:** The excluded apps and "from {app}" need to know the front app. That
  works on macOS, Windows, and Linux under X11, not under Wayland (the Wayland note is drawn
  on Linux only).
- **Code:** `shell.rs` (`toggle_saving`), `monitor.rs`, `settings_ui.rs` (`exclude`),
  `app_picker.rs`, `platform.rs` (`frontmost_app`, `FrontAppSupport`).

#### F13 Appearance and language (`appearance`)

- **Goal:** make it look right and speak their language.
- **Steps today:** Settings → Appearance: a live preview; Language (Match system / English /
  Português); seven theme cards (System, Light, Dark, Midnight, Sepia, Forest, High contrast:
  six themes plus System); seven accents (Default theme only; the others say "This theme has its
  own accent."); Glow, Glass panels, Background; Density; Interface size; Icons; monospace
  previews; Reduce motion (starts from the system's choice, #42).
- **Platform differences:** System follows the OS's light or dark mode. On X11 the title bar
  follows only if egui hears of the change (slate.md §11).
- **Code:** `settings_ui.rs` (Appearance section, `apply_look_hooks`), `theme.rs`
  (`palette_for`, `apply_style`).

#### F14 Shortcuts and key hints (`shortcuts`)

- **Goal:** learn the keys, and change the global ones.
- **Steps today:** hold ⌘ anywhere to see badges on buttons and the shortcut strip (a setting).
  The status bar's keyboard button keeps the strip open. Settings → Shortcuts records each
  global shortcut (Open history, Snippets, Secrets, Clear history, Open settings) or takes it
  typed ("Type the shortcut"). It also lists every key on every screen and the "Using an item"
  rules. A taken shortcut says "{}: {} is already used by another shortcut".
- **Platform differences:** on Windows and Linux, other input during the hold cancels it, so
  Ctrl+C doesn't flash the badges (`theme::track_hold`, `HoldToShow::update`'s `alone`).
  Global shortcuts under Wayland as in F02.
- **Code:** `keys.rs`, `shortcuts.rs` (`RecorderState`), `theme.rs` (`Hint`, `track_hold`),
  `shell.rs` (shortcut strip).

#### F15 Tray, closing and quitting (`tray`)

- **Goal:** know that ClipCraft keeps running, find it again, and quit for real.
- **Steps today:**
  1. Closing the window with "keep running" on hides it. The first time, "ClipCraft is still
     running" explains where it went, with Quit ClipCraft and Got it (`first_close`,
     `close_hint_ui`).
  2. The menu-bar or tray menu has recent and pinned items, Snippets, Secrets (names only),
     Pause saving, Ignore next copy, Clear history, Open ClipCraft…, Edit snippets…, Manage
     secrets…, Settings…, the update line, and Quit ClipCraft (⌘Q) (`handle_tray`).
  3. Settings → General → Window: keep running when closed, start hidden, hide the Dock icon.
     Start when I log in.
- **Platform differences:** macOS says "menu bar"; Windows and Linux say "tray". The Dock
  setting is macOS only. GNOME needs the AppIndicator extension, and without a tray the close
  message says to press the shortcut instead. ⌘Q in the window quits on macOS. Ctrl+Q quits
  elsewhere.
- **Code:** `window.rs` (`first_close`, `keep_running_when_closed`, `handle_tray`,
  `hide_window`), `tray.rs`, `onboarding.rs` (`close_hint_ui`, `close_hint_text`).

#### F16 Import, export and backups (`import-export`)

- **Goal:** bring things in, take them out, and keep a copy before a reset.
- **Steps today:**
  - Snippets Import… / Export… in the folder pop-over and the empty screen: ClipCraft `.json`
    or Clipy `.xml` (`importer::read_snippets_file`, `merge_folders`, `export_json`).
  - Clipy: the welcome's tick box (macOS), and Settings → Backup & data → "Bring Clipy's settings over…"
    (`read_clipy_prefs`).
  - Settings → Backup & data → Export history… (`export_history`).
  - Restore factory settings → Save a backup first… (`backup_json`).
  - The project rule: Import must read files written before a format change.
- **Platform differences:** native file dialogs (`rfd`). Clipy only on macOS.
- **Code:** `importer.rs`, `snippets_ui/transfer.rs` (`import_snippets`, `export_snippets`),
  `settings_ui.rs` (`export_history`), `onboarding.rs` (`reset_ui`).

#### F17 Pop-up options (`popup-options`)

- **Goal:** make the pop-up fit their habits.
- **Steps today:** Settings → Pop-up: where it appears; highlight matches; show the preview
  panel, search field, app icons, colour swatches and footer; picture size; the snippet
  description delay; "Keys in the pop-up". Settings → General: "Shortcut opens" (pop-up or full
  window) and the search mode.
- **Platform differences:** "under the icon" needs a tray icon.
- **Code:** `settings_ui.rs` (Pop-up section), `popup.rs`.

#### F18 Updates (`updates`)

- **Goal:** know when a newer version is out.
- **Steps today:** a daily check (one GitHub Releases request) if on. A dot on Settings, and
  beside About. About shows the version and notes, with Open the release page and Check for
  updates. The tray shows "Version {} is available…". Settings → About has the
  switch. Installing is manual (#75).
- **Platform differences:** none.
- **Code:** `update.rs`, `about_ui.rs`, `app.rs` (`check_for_updates`).

#### F19 Is everything working? (`health`)

- **Goal:** find out why something doesn't work.
- **Steps today:** Settings → About → "Is everything working?" lists saving, the paste
  permission (with Ask for permission), the tray icon, global shortcuts, the vault, storage and
  the login item. History's banners (paste blocked, shortcuts unavailable, tray couldn't be
  created) each have Fix…, which opens the matching place.
- **Platform differences:** the paste row is macOS only. The tray and shortcut rows can fail on
  Linux (no StatusNotifierItem, Wayland).
- **Code:** `about_ui.rs`, `history_ui.rs` (`history_banner`).

#### F20 Restore factory settings (`reset`)

- **Goal:** go back to defaults, as far as they choose.
- **Steps today:** Settings → Backup & data → Restore factory settings…: three levels, Save a backup
  first…, and for "Everything" type RESET (`reset_ui`, `factory_reset`, `reset_allowed`).
- **Platform differences:** turning off "start at login" can fail. The toast says so.
- **Code:** `onboarding.rs` (`ResetDialog`, `factory_reset`).

#### F21 "Start fresh" for an unreadable history (`start-fresh`)

- **Goal:** keep working when `history.db` is damaged, locked, or from a newer ClipCraft,
  without losing the old file.
- **Steps today:**
  1. At start-up, an error toast says the history couldn't be read (`app::unreadable_note`).
     That session keeps history in memory only.
  2. History shows a Danger banner, "Couldn't read the history." or "From a newer ClipCraft.",
     with Start fresh…. Settings → Backup & data has a "History file" group.
  3. The confirm (Cancel is the default) names the new file. `Store::set_history_aside` renames
     `history.db` (with `-wal` and `-shm`) to `history.db.unreadable-<secs>`, makes a new
     database and writes the session's items into it. Nothing is deleted.
  4. The README's "If your history can't be read" gives the same steps by hand.
- **Platform differences:** the data folder's path (README "Data and configuration").
- **Code:** `history_ui.rs` (`history_banner`), `views.rs` (`ask_set_history_aside`,
  `set_aside_dialog`), `store.rs` (`history_can_be_set_aside`, `set_history_aside`).

#### F22 What gets saved: Settings → Content types (`types`)

- **Goal:** choose which kinds of copies are saved, and how special ones are treated.
- **Steps today** (Settings → Content types; the confidential copies are in Privacy & secrets, `settings_ui.rs`):
  1. "Save text" and "Save pictures" (`save_text`, `save_images`). With either off, those copies
     aren't saved at all.
  2. "Marked confidential": what to do with copies an app marks as confidential, such as a
     password manager's: keep as temporary (default), don't save, or save like anything else
     (`confidential: ConfidentialAction`).
  3. "Don't save what was copied on my other Apple devices" (`ignore_remote`): Universal
     Clipboard copies arrive marked as remote.
  4. The short-lived note: copies marked short-lived (transient) are never saved. That isn't a
     setting.
  5. Code: spot code (`code_auto_detect`, off by default), the default language for "Show as
     code" (`code_default_lang`), the formatter's indent (`code_indent`), and "format
     automatically" (`code_format_on_convert`).
- **Platform differences:**
  - Confidential, short-lived and remote marks are read on macOS only
    (`platform::clipboard_marks`). Elsewhere those rows say so and have no effect.
  - "Other Apple devices" is meaningful only on macOS.
  - Code detection and the formatter work the same everywhere.
- **Code:** `settings_ui.rs` (Types section), `platform.rs` (`clipboard_marks`, `Marks`),
  `monitor.rs` (`decide`), `store.rs` (`add_text_marked`, `ConfidentialAction`), `code.rs`.

#### F23 Order and duplicates (`order`)

- **Goal:** decide which items come first, and what happens when the same thing is copied
  again.
- **Steps today** (Settings → History & clearing):
  1. "Sort history by": last used (default; using an item moves it up), time copied, or most
     used (`sort_by`, `Store::ordered`).
  2. "Copying the same thing": two tick boxes. "Save it again" (`save_duplicates`): off, a
     re-copy is ignored and the item stays where it is. "Replace the previous one"
     (`replace_duplicate`, on): the item moves to the top with its count raised, instead of
     being added twice (`Store::add_text_marked`). slate.md §11 explains why these stayed two
     tick boxes.
  3. The history limit (50 by default, up to 10,000), with "Lower the history limit?" when
     lowering it would delete items.
- **Platform differences:** none.
- **Code:** `settings_ui.rs` (`general`, `lower_or_ask`), `store.rs` (`ordered`, `SortBy`,
  `add_text_marked`, `trim`).

#### F24 The menu-bar / tray menu's options (`menu`)

- **Goal:** make the menu-bar (macOS) or tray menu show what they use.
- **Steps today** (Settings → Menu bar, or Tray menu off the Mac; `Section::Menu`):
  1. Show the icon (`show_tray`), and its style: the ClipCraft icon (monochrome
     on macOS, colour elsewhere, by default), another mark or the bookmark (`tray_icon_style`, `tray_icon_mark`).
  2. Items at the top level (`tray_inline`), items per folder ("11 – 20", `group_size`), and
     item text length (`title_length`).
  3. Number the items (`show_numbers`), start at 0 (`numbers_from_zero`), and number keys as
     shortcuts (`tray_number_shortcuts`).
  4. Show snippet folders (`tray_show_snippets`) and put them above the history
     (`snippets_above_history`).
  5. The Clear history item (`tray_clear_item`) and "Ask before clearing" (`confirm_clear`).
  6. Show icons (`tray_show_icons`), pictures with their width and height (`tray_show_images`,
     `tray_image_w`, `tray_image_h`), and colour swatches (`tray_color_preview`).
- **Platform differences:**
  - The section is titled "Menu bar" on macOS and "Tray menu" elsewhere.
  - The menu is drawn by the system: number shortcuts and pictures work in macOS menus, and
    depend on the desktop on Linux (StatusNotifierItem menus may drop pictures).
  - GNOME needs the AppIndicator extension for any of it.
- **Code:** `settings_ui.rs` (`Section::Menu`), `tray.rs` (`Tray::refresh`).

#### F25 Copied files (`files`)

- **Goal:** know that files copied in a file manager are one History item that holds only
  their paths, and find them again.
- **Steps today** (History; #221):
  1. A Files item: the name (or "3 files") with the folder under it.
  2. Its details: **Reveal**, **Copy path** and **Check files**; Enter puts the files that are
     still there back on the clipboard.
  3. The Files filter in the sidebar.
- **In practice mode:** the practice store has one sample of two made-up paths
  (`practice::sample_files`), added whatever "Files" is set to; Reveal, Copy path and Check
  files open and copy nothing (`use_files`).
- **Code:** `files_ui.rs`, `history_ui.rs` (`Filter::Files`), `store.rs` (`add_files`).

#### F26 AI tools (`ai-tools`)

- **Goal:** understand, before turning it on, what an AI tool gets and what it never gets.
- **Steps today** (Settings → AI tools; `Section::AiTools`, #314):
  1. **Allow AI tools**, off by default.
  2. **Connect an AI tool**: the gallery of apps with their steps (#370).
  3. **What stays private**, with the folders kept away from AI tools.
  4. **Paired tools**: a grant per thing a tool can do (always, never, or for a time), and Remove.
  5. **Activity**: every request of the last 7 days, never an item's text.
- **The tour is Look only:** it never turns AI tools on, pairs a tool, changes a grant or
  clears the log, so there is nothing to put back.
- **Code:** `ai_tools_ui.rs`, `ai_apps_ui.rs`, `ai_bridge.rs`.

#### F27 Backups and storage (`backups`)

- **Goal:** keep a copy of the data, get it back, and see how much room it takes.
- **Steps today** (Settings → Backup & data; `Section::Data`, #217, #328, #234):
  1. **Back up now**, and the backup folder.
  2. **Automatic backups**: how often, how many to keep, what goes in.
  3. **Restore from a backup…**: adds, removes nothing, with a preview.
  4. **Storage** and **Free up space…**.
- **The tour is Look only:** it presses none of them.
- **Code:** `data_ui.rs`, `backup.rs`, `auto_backup.rs`, `storage.rs`.

---

## 3. Tour model

### 3.1 Three ways in

| Entry | When | What the person sees |
|---|---|---|
| **Welcome tour** | Right after the welcome sheet, on a new install | The sheet's last page gets a primary "Show me around" button (§3.2). The tour starts in practice mode |
| **Contextual offer** | The first time a feature's screen or state opens, if its tour hasn't started | A small offer card in the corner of the content: "New here? Take a 1-minute tour of Secrets." with Start tour, Not now, and "Don't offer tours" (§3.6) |
| **The hub** | Any time | Settings → Help → Tours: every tour with its state (Not started, Step 3 of 5, Done, Skipped, New), Start / Resume / Replay (§3.7) |

There are also two shortcuts into the hub: the status bar's Help button (§5.7) and F1 on
Windows and Linux, ⌘? on macOS.

### 3.2 The welcome tour and the existing welcome sheet

The sheet stays as it is (language, shortcut, paste permission, privacy). Only its last page's
footer changes:

```
  [Skip]                                  [Back] [Start using ClipCraft] [Show me around]
                                                   secondary              primary, ⏎
```

- "Show me around" (⏎) closes the sheet as today (`first_run = false`, Clipy only if ticked)
  and starts the `welcome` tour.
- "Start using ClipCraft" closes it without a tour. The welcome tour stays Not started, and
  the hub lists it first.
- Skip / esc are unchanged: no tour, and the welcome tour stays Not started.
- `WelcomeStep::Finish` gains the tour as its Enter action. The test
  `enter_walks_the_pages_and_never_applies_clipy` still holds: Enter never ticks Clipy.
- "Show the welcome again" (About → Handy) opens the sheet as today. Its last page offers the
  tour again.

### 3.3 Steps

A step is one of three kinds:

| Kind | Waits for | Primary button while waiting | After |
|---|---|---|---|
| **Look** | Nothing | Next | |
| **Do** | A real action, detected (§3.5) | Show me | The card changes to a success line, and the primary becomes Next |
| **Real-world** | An action outside ClipCraft's data, such as the paste permission or closing the window | Show me (does the first part for them, such as opening the system prompt) | As Do |

The rules:

- **There is always a way on.** While a step waits, the card shows Show me (primary) and
  "Skip this step" (text button). The fallback rule: Show me does the action for the person
  in practice mode, then points at the result, and the step counts as shown (§3.4). For a step
  whose action can't be done for them (Real-world steps: a system permission, closing the
  window), Show me does the first half it can (opens the prompt, or brings the window back) and
  the card keeps waiting, with Skip this step still there.
- **Success never advances by itself.** The person reads the result and presses Next (or
  Enter). Nothing moves on a timer (§6.5).
- **Back** (text button, from step 2 on) returns to the previous step's waiting state. Its
  setup runs again (§3.4), and what was done stays done.
- **Detection is generous.** Any way of doing the action counts: key, click, menu or the
  pop-up. A step that asks to "pin an item" accepts any pin of any item in practice mode.

### 3.4 The state machine

`src/tours.rs` holds the pure state machine. It has no egui, so the unit tests in §9.2 drive it
directly.

```rust
/// Stable ids: saved in settings.json, so never renamed (§9.4 keeps a list).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TourId { Welcome, Popup, History, Search, Pins, Temporary, Secrets, Snippets,
                  Delete, Detail, Pictures, Privacy, Appearance, Shortcuts, Tray,
                  ImportExport, PopupOptions, Updates, Health, Reset, StartFresh,
                  Types, Order, Menu }

pub struct Tour {
    pub id: TourId,
    pub key: &'static str,          // "welcome", "import-export": the stored id
    pub rev: u32,                   // catalogue revision it appeared or was rewritten in (§8.3)
    pub sandbox: SandboxKind,       // Practice or Real (§4.1); `Sandbox` is practice mode's state (§4.2)
    pub offer_on: Option<Trigger>,  // the contextual offer's trigger, if any (§3.6)
    pub when: fn(&Ctx) -> bool,     // shown at all? (e.g. start-fresh only while stuck)
    pub steps: &'static [Step],
}

pub struct Step {
    pub key: &'static str,          // "press-shortcut": stored for Resume
    pub kind: StepKind,             // Look, Do, RealWorld
    pub anchor: &'static [Anchor],  // first one drawn wins; empty: no spotlight, card centred
    pub place: Side,                // preferred side of the anchor (§5.3)
    pub setup: fn(&mut ShelfApp, &egui::Context),   // bring the UI to this step (idempotent)
    pub wait: Wait,                 // what completes it
    pub show_me: Option<fn(&mut ShelfApp, &egui::Context)>,
    pub copy: fn(&Ctx) -> StepCopy, // title, body, "try" line; per OS and state
}

pub enum Wait { Next, Event(EventMatch), Any(&'static [EventMatch]), Poll(Condition) }
pub enum Condition { CanPaste, Narrow, ClearDialogOpen }   // checked by the app (§3.5)

pub enum Phase { Waiting, Done, Shown }   // Shown: done by Show me

pub struct Run { tour: TourId, step: usize, phase: Phase, done_steps: u64 /* bit set */,
                 target: Option<u64> /* the item this step's setup chose, if any */ }

pub enum Input { Event(TourEvent), Holds(Condition), Next, Back, ShowMe, SkipStep, SkipTour,
                 Leave, StopOffers }

pub enum Effect { None, RunSetup(usize), RunShowMe(usize), Finished(Outcome), Left { step: usize } }
pub enum Outcome { Done, Skipped }
```

`Run::apply(&mut self, tour: &Tour, input: Input) -> Effect` does the transitions:

```
             Event matches wait           Next
  Waiting ───────────────────────▶ Done ───────▶ next step's Waiting (RunSetup)
     │  ShowMe (RunShowMe) ───────▶ Shown ──Next─▶   … last step: Finished(Done)
     │  SkipStep ─────────────────────────────────▶ next step's Waiting
     │  Back ──────────────────────────────────────▶ previous step's Waiting (RunSetup)
     │  Leave (×, Esc) ────────────────────────────▶ Left{step}: saved as InProgress
     └  SkipTour ──────────────────────────────────▶ Finished(Skipped)
  Look steps start in Done (their primary is Next).
  An event that doesn't match the wait is ignored. Events in Done or Shown are ignored.
  StopOffers = SkipTour + Settings.tours.offers = false (§3.6).
```

- A tour counts as Done when its last step's Next is pressed, whether its steps were done,
  shown or skipped. The hub shows a check either way. "Skip this step" on a waiting last step
  also finishes it as Done: there is always a way on.
- Back moves to the previous step in its starting phase (Waiting, or Done for a Look step) and
  returns `RunSetup`. Its bit in `done_steps` stays set: what was done stays done.
- The run has no clock. Only an `Input` changes it, so no step moves on by itself (§6.5).
- A tour counts as Skipped only through "Skip the tour" (or "Don't show tours again").
- Leave (×, or Esc from the card) keeps the step for Resume. The hub shows "Step 3 of 5".

The app side (`ShelfApp`, with a new `tours: ToursUi` field in `tour_ui.rs`, following
ARCHITECTURE "State and screens"):

```rust
pub(crate) struct ToursUi {
    pub(crate) run: Option<Run>,
    pub(crate) sandbox: Option<Sandbox>,     // §4.2: the real store, while practice mode is on
    pub(crate) events: Vec<TourEvent>,       // pushed by observe(), drained each frame
    pub(crate) offer: Option<TourId>,        // the offer card showing
    pub(crate) offered_this_session: bool,   // at most one offer per run of the app (§3.6)
    pub(crate) card_focus: bool,             // F6 moved focus into the card
}
```

Each frame, before the screens draw, `ShelfApp::tour_logic` drains `events` into
`Run::apply`, runs any `Effect`, and polls a `Wait::Poll`. The overlay draws after everything
else (§5.1).

### 3.5 Detecting interactions

Detection uses events. The app's own action functions report what happened. The overlay
doesn't watch pointer clicks. One call, `self.tours.observe(TourEvent::…)`, goes at each
choke point that already exists. Whether a key, a click or a menu did it doesn't matter.

| Event | Emitted in | Notes |
|---|---|---|
| `HotkeyPressed(HotAction)` | `hotkeys::handle_global_hotkeys`, before acting | Also for a folder's shortcut: `FolderHotkey` |
| `PopupOpened(PopupTab)` | `popup::open_popup` | |
| `PopupTabChanged(PopupTab)` | The pop-up's History / Snippets / Symbols switch and ⇥ (the "snippets-tab" step waits for Snippets; Symbols, #428, has no step of its own) | |
| `PopupClosed` | `dismiss_popup`, `restore_full_layout` | |
| `Picked { from: Window \| Popup \| Tray, how: How, kind }` | `ShelfApp::pick` (simulated in practice mode, §4.3) | `kind`: Clip, Snippet, Secret |
| `CopySeen { saved, recopy, reason }` | Practice mode's mirror (§4.4); real tours: the store's `version` changing with a new top item | Never from ClipCraft's own writes |
| `Pinned(id)` / `Unpinned(id)` | `toggle_pin`, Secrets' Pin in history | |
| `SearchTyped { len }` | `search_box` (History) and the pop-up's search, when the text changes | Waits use `len >= 2` |
| `FilterChosen(Filter)` | `NavSel::apply`, the narrow filter button | |
| `TabOpened(Tab)`, `SectionOpened(Section)` | Where `self.tab` / `self.settings.section` change (`NavSel::apply`, `global_keys`, tray) | One helper, `ShelfApp::go_to(Tab)`, replaces the direct assignments so none is missed |
| `Selected(id)` | History's selection change | |
| `Revealed(id)` | `toggle_reveal`, `toggle_secret_shown` | |
| `MadeTemporary(id)` / `Kept(id)` | `toggle_temporary` | |
| `SecretSaved` | The Save to Secrets dialog's success path | |
| `SnippetCreated` / `FolderCreated` | `edit_snippet` / `new_folder` (new ids only) | |
| `PlaceholderInserted` | The Insert {date}/{time}/{clipboard} buttons | |
| `Deleted(kind)` / `Undone` | `delete_clip`, `delete_snippet`, `delete_secret_now` / `undo_delete` | |
| `Cleared { keep_pinned }` | `clear_history` | |
| `ShownAsCode(id)` / `Formatted(id)` | `toggle_code`, `apply_lang_choice` / `format_clip` | |
| `MoreMenuOpened` | `detail::action_row`'s More popup, first frame open | |
| `PictureRenamed(id)` | The picture name field's commit | |
| `SavingToggled(bool)` | `toggle_saving`, the tray's Pause | |
| `ThemeChosen` / `AccentChosen` / `LanguageChosen` | The Appearance section's handlers | |
| `SettingChanged(SettingKey)` | The Types and General rows the `types` and `order` tours point at | `SettingKey` is the same enum as the `SettingsRow` anchor |
| `HintsShown` | `theme::track_hold`, when the badges' alpha first reaches 1 | |
| `StripOpened` | The status bar's keyboard button | |
| `WindowHidden` / `WindowShown(from)` | `hide_window`, `show_full` | `from`: Tray, Hotkey, Other |
| `ShortcutRecorded(RecKey)` | `RecorderState::record_field` returning true | |

`Wait::Poll(Condition)` covers states rather than actions. `tours.rs` doesn't see `ShelfApp`, so
the app checks the waited-for `Condition` once per frame while waiting and feeds
`Input::Holds(c)` when it is true:

- the paste permission: `platform::can_paste()`, checked at most once a second, since it's an
  FFI call;
- "the window is narrow": `self.shell.rail`, for the narrow layout step;
- "Clear history? is open": `self.dialogs.confirm_clear`, so the step can point into the dialog.

A test checks that every `EventMatch` used by a step has at least one emitter (§9.3).

### 3.6 Contextual offers

An offer is a card, not a coach mark. It sits at the bottom right of the content (above the
status bar, 12 pt in), 320 wide, with no spotlight:

```
┌──────────────────────────────────────────┐
│  ⓘ  New here?                          × │
│     Take a 1-minute tour of Secrets.     │
│                                          │
│  Don't offer tours        [Not now] [Start tour] │
└──────────────────────────────────────────┘
```

**Triggers** (`Tour::offer_on`), each the first time it is seen:

- The Snippets, Secrets and Settings → Appearance screens are opened (`TabOpened`,
  `SectionOpened`).
- The first temporary item appears (`temporary`).
- The first picture appears (`pictures`).
- The first copied files appear (`files`), and Settings → AI tools is opened (`ai-tools`).
- The pop-up opens for the first time without the welcome tour done (`popup`).
- The first window close (`tray`). The existing "ClipCraft is still running" dialog gets a
  third, quiet text button, "Show me how it works".
- The history is unreadable (`start-fresh`). The Danger banner gets a "What happened?" text
  link beside Start fresh…, always present while the banner shows. It's not a timed offer.

**Rules:**

- Offers appear only when `Settings.tours.offers` is on, no tour is running, no dialog, menu
  or pop-over is open, the pop-up isn't showing (except for the `popup` offer itself, drawn in
  the full window after the pop-up closes), and the window has focus.
- At most one offer per run of the app (`offered_this_session`). A second trigger in the same
  run waits for the next run.
- **Not now** or × records the offer as ignored (`offers_ignored += 1`). After two ignores that
  tour is never offered again. It stays in the hub.
- **Start tour** starts it. **Don't offer tours** sets `offers = false` (same as the hub's
  switch, §3.7) and closes the card, with an info toast: "Tours are off. Find them in Settings →
  Help."
- The card never takes keyboard focus on its own. F6 reaches it (§6.1). Leaving the screen
  closes it. A card closed without an answer counts as a Not now (Q7, decided in T6's review).
- An offer is never shown for a tour whose `rev` is at or below `start_rev` (§8.3). This is
  how "old ones are not replayed" works for people who already used ClipCraft before tours
  existed.

As built (T6, `tour_offer.rs`; the rules are pure in `tours.rs`, `may_offer` and `offer_now`):

- A tour is offered by naming its trigger in `offer_on`, nothing else. "The first time it is
  seen" is read as "while it hasn't been answered": a trigger holds while its screen or state
  shows (Snippets open, a temporary item in History), and a card that couldn't show then (a
  dialog open, this run's offer used) comes the next time the trigger holds. A card that was
  shown counts against Q7's two whether or not it was answered (see Q7, §11).
- An offer that is waiting for a quiet moment doesn't use up the run's one offer; a card that
  was drawn does, even if the screen is then left.
- The card also waits while any egui modal is open (whatever dialog it is, including "Lower
  the history limit?" / "Remove old items?") and while an error toast shows, so it never
  covers either.
- Several triggers at once: the first tour in the §2.1 rank. The welcome tour's "once more"
  comes before any screen's offer.
- `FirstClose` and a new `Unreadable` trigger aren't cards: they put "Show me how it works"
  in "ClipCraft is still running" (while that tour may be offered) and "What happened?" on the
  Start fresh banner (always, offers on or off, except while practising).
- The card shows a New badge beside "New here?" while its tour is still to be announced
  (`rev > announced_rev`, §8.3), so opening the hub clears it there too. Esc from the card is
  ×.

### 3.7 The hub (Settings → Help)

A new Settings section, `Section::Help`, sits just before About. Its sidebar item has a
question-mark icon (new `Icon::Help`). `⌥⌘↑ ↓` moves through the sections (fourteen since the regrouping of [settings-ia.md](settings-ia.md), under four sidebar headings).

```
Help                                                         (Title)

Tours                                                        (Heading)
  [■ Offer tours when I open something new]                  switch → tours.offers

  START HERE
  ⓘ  Welcome to ClipCraft            1 min · 6 steps    ✓ Done          [Replay]
  ⌘  Open from any app               1 min · 4 steps    Step 2 of 4     [Resume] ···
  ☰  Use an item                     1 min · 4 steps                    [Start]

  EVERYDAY
  🔍 Search and filters               1 min · 4 steps    New            [Start]
  📌 Pin what you reuse               30 s · 3 steps     Skipped        [Start]
  …
  KEEP THINGS SAFE   (temporary, secrets, privacy, ai-tools, delete)
  MAKE IT YOURS      (appearance, shortcuts, popup-options, snippets, order, menu, types)
  MOVING AND MAINTENANCE (import-export, backups, tray, updates, health, reset, start-fresh)

  [Reset tour progress…]   (asks in place: "Mark every tour as not started?" [Cancel] [Reset])

Other help                                                   (Heading)
  Keyboard shortcuts       → Settings → Shortcuts
  Show the welcome again   (moved here; About keeps its button too)
  Release notes            (opens this repository's Releases page: the only kind of page
                           ClipCraft opens, `update::is_release_page`)
```

- Rows use `widgets::list_row` anatomy: the tile is the tour's icon, the title is Body, the
  second line ("1 min · 6 steps") is Caption `text_tertiary`, then a badge and the button.
- Badges (§4.11 kinds): Done = Success badge with a check, Skipped = Neutral, "Step 2 of 4" =
  Accent, New = New, Updated = Neutral ("Updated"). Not started has no badge. State is never
  colour alone: each badge has words.
- The button reads Start, Resume or Replay. ··· (Resume only) offers Start over.
- `start-fresh` is listed only while `history_can_be_set_aside()` is true. `welcome`'s
  duration shows "about 1 minute".
- Opening the hub sets `announced_rev = CATALOGUE_REV` (§8.3), which clears the New dot on the
  Help button.

Groups are Caption Medium section headers (slate.md §4.4). The order inside each group is the
§2.1 rank.

### 3.8 Leaving, skipping, resuming, and "don't show again"

| Control | Where | Effect | Saved as |
|---|---|---|---|
| Skip this step | Card, while waiting | Next step | (no change) |
| × Leave tour | Card header | Closes the card, ends practice mode (§4.2) | `InProgress { step }` |
| Esc | Card focused, or the app would otherwise hide the window (§6.1) | Same as × | `InProgress { step }` |
| ··· → Skip the tour | Card header menu | Ends it | `Skipped` |
| ··· → Don't show tours again | Card header menu | Ends it, `offers = false` | `Skipped` + offers off |
| ··· → Start over | Card header menu | Step 1 | (no change) |
| Resume | Hub row | The saved step's setup, then its waiting state | |
| Done | Last step | Ends it | `Done` |

"Don't show tours again" stops the welcome tour, every contextual offer and every "New"
announcement. The hub still works, and the switch there turns offers back on.

A tour left halfway isn't resumed on its own at the next start. The hub shows its step, and
the Help button shows the dot (§5.7) until it is resumed, finished or skipped. The welcome
tour is the one exception: left unfinished, it is offered once more (as an offer card) at the
next run.

"Once more" means one card, ever (as built in T6): it is decided as a run starts, so it never
comes in the run the tour was left in, and the card counts once it is shown, answered or not
(`TourRecord::offers_shown`). Leaving the screen, quitting, or resuming it and leaving again
never brings it back. The card reads "Finish the welcome tour?", "You left it at step {} of
{}. The rest takes about a minute.", with Resume tour, which resumes at the saved step in
practice mode.

---

## 4. Safety of the person's data

The rule: **a tour can't add, change or delete anything in the person's history, Snippets or
Secrets, can't write the system clipboard, and can't touch the system vault.** Settings tours
may change settings, but only through the normal controls, which the person uses themselves.
The card says so, and the tour offers to put them back (§4.5).

### 4.1 Two kinds of tour

| Tour | `sandbox` | Why |
|---|---|---|
| welcome, popup, history, search, pins, temporary, secrets, snippets, delete, detail, pictures, files | **Practice** | They act on items. Practising on sample items is safe and makes the steps repeatable |
| privacy, appearance, shortcuts, popup-options, tray, updates, health, types, order, menu | **Real** | They change preferences or point at system state. Their Do steps are settings changes or harmless real actions (closing the window, holding ⌘) |
| import-export, backups, reset, start-fresh, ai-tools | **Real, Look only** | Every step is Look. The tour points at the buttons and explains them, never waits for them, and Show me never presses them |

### 4.2 Practice mode: a memory-only store swapped in

Practice mode builds on two things that exist and are tested: a store with no data folder
writes nothing (`Store::empty(None)`: `begin_save` returns None), and a memory-only vault
(`Vault::memory`). `views::demo_store()` already fills such a store with sample items for
`--screenshot` runs and tests.

**Starting practice mode** (`ShelfApp::enter_practice`):

1. Build `tour_store()`, a new memory-only store:
   - `views::demo_store()`'s sample items, each marked as a sample (shown with a "Sample"
     badge, §5.6; the titles are unchanged);
   - sample snippets folders (Replies, Stamps) and two sample secrets in a
     `Vault::memory`;
   - **a clone of the real `Settings`**, so the theme, language, density, shortcuts and search
     mode look the same. Four fields are then forced in the clone, because they act on the
     outside world or delete samples by age: `clear_system_clipboard = false`,
     `clear_clipboard_on_expire = false`, `clear_on_quit = false`, `max_age_days = 0`;
   - `paused`, `ignore_next` read through from the real store (below).
2. **Keep the ids apart.** `tour_store()` renumbers every id in the practice store, rekeying the memory vault and every `Data::Secret` reference with it (clips,
   folders, snippets, secrets, and its `next_id`) once, before the swap. The new ids start at
   `PRACTICE_BASE = 1 << 40` plus the real store's largest id of any kind. Real ids grow by one
   per copy, so they can't reach the practice range during a tour. Mirrored real items get
   fresh practice ids from the practice store's `next_id` (§4.4), and
   `Sandbox::mirrored: HashMap<u64, u64>` maps each practice id to the real id it was copied
   from. A test checks that the two id sets never overlap (§9.3).
3. `self.tours.sandbox = Some(Sandbox { real: std::mem::replace(&mut self.store, Arc::new(Mutex::new(tour_store))), seen: CopyMark::of(&real), mirrored: HashMap::new(), samples, last_expire: 0 })`.
4. `reset_item_state()` (below). Then pick the sample used by the first step.

As built (T3): the sandbox is a field of its own, `ShelfApp::practice: Option<Sandbox>`
(`practice.rs`), not `self.tours.sandbox`, so `ToursUi` holds no store. It also keeps the
tour, its progress, the step's target item, the events it noticed and the `egui::Context`.
`enter_practice` asserts the practice store has no data folder, and `renumber` asserts its
vault is a memory vault.

**`ShelfApp::reset_item_state`** runs on **every** switch, on entering and on leaving. All of
this state holds ids or results from the store that was live:

| State | Reset to |
|---|---|
| `toasts.undo` and the tour's toast `hold` flag | `None` / off. An Undo from before the switch would restore its item into the other store: a sample into the real history, or a real deletion into the practice store, where it would be lost |
| `media.textures` | Cleared (pictures cached by item id). `media.app_icons` is keyed by path and stays |
| `history`: `selected`, `search`, `reveal`, the ids in view, the copy flash, `focus_search` | Defaults |
| `snippets`: `sel_folder`, `sel_snippet`, `all`, `search`, the delete confirmations, an open folder pop-over (`snippets_ui::set_popover_open(ctx, false)`) | Defaults |
| `secrets`: selection, names by id, `search`, `revealed` and `shown_at`, an open dialog, the delete confirmation | Defaults |
| `queries` (compiled searches and their results) | `Queries::default()`, keeping `mode` |
| `dialogs`: `confirm_clear`, set aside, reset | Closed (the welcome and still-running dialogs aren't open while a tour runs) |
| `settings`: the app picker, texts being typed | Closed / cleared |
| `recorder.key` | `None` (ends any shortcut recording) |
| The pop-up, if open | `restore_full_layout` before the swap |

From here every screen draws, and every action writes, the practice store, because they all
go through `self.store`. The background threads hold their own clones of the **real** `Arc`
(`monitor::spawn`, `save::Saver::spawn`, `update::spawn_scheduler`), so they keep working on
the real data as before. Copies made during a tour are still saved for real.

**The places that must keep using the real store.** These are things ClipCraft does to the
world outside the window. Each goes through a new `ShelfApp::real_store(&self) ->
&Arc<Mutex<Store>>` (the sandbox's `real`, or `self.store` outside practice mode):

| Call site | Why |
|---|---|
| `HotkeysState::apply` (every caller) | It registers folder and snippet shortcuts from the store. Applied with the practice store, it would drop the person's own folder shortcuts and register sample ones |
| `handle_tray` (`refresh` and every action) | The native menu must list the real items. A tray action during practice mode first leaves the tour (`Leave`), then acts (§4.6) |
| The UI's save tick in `logic` (`save_in_background`) and `before_quit` | They save the real store. The practice store has nothing to save |
| `toggle_saving`, the tray's Pause, Ignore next copy | Pause is a real privacy control. Pausing during a tour pauses real saving. The practice store mirrors `paused` for drawing |
| `hide_window` (reads `hide_dock_in_tray`), `keep_running_when_closed`, `follow_theme` | Window and Dock behaviour follow the real settings. The clone is the same anyway, since Settings is read-only in practice mode (§4.3) |
| `app::unreadable_note`, `history_can_be_set_aside`, the save-error toast | They are about real files |
| `check_for_updates`, `update_available` | Real state |
| `launch at login`, `factory_reset`, `ask_set_history_aside` | Disabled in practice mode (§4.3) |

`ShelfApp::leave_practice` puts the real `Arc` back
(`self.store = sandbox.real`), runs `reset_item_state()` again, and drops the practice store,
sample secrets and all. It runs on
every way out: Done, Skipped, Leave, quitting, a tray action, and a hidden window shown from
outside the tour (a global shortcut the tour isn't waiting for). It is the first thing
`before_quit` does.

**Expiry in practice mode.** Temporary items expire through `Store::expire`, which only the
watcher thread calls, on the real store (`monitor.rs`). So `tour_logic` calls it on the practice
store itself, at most once a second (`Sandbox::last_expire`):

1. Before the call, if the item the current step points at is temporary, its `expires_at` is
   pushed 60 s ahead, so a step never loses its item (§6.5).
2. `practice.expire(now)` removes the rest, as the watcher would.
3. Right after, `practice.expired_hashes.clear()` and `practice.clipboard_wipes.clear()`. The UI
   thread never acts on them, so no practice item can make the app wipe the system clipboard,
   mirrored real items included. Since the clone has `clear_clipboard_on_expire = false` (step 1
   above), both lists are empty anyway. Clearing them is the guard.

`tour_store()` gives the samples short expiries (the card number 45 s, the password 90 s), so the
`temporary` tour can show an item removing itself (T1, §7.3).

### 4.3 What is blocked or simulated in practice mode

| Action | In practice mode | Where the guard sits |
|---|---|---|
| Paste / Copy / Copy only of any item, snippet or secret | **Simulated.** Nothing is written to the system clipboard and no key is pressed. The row flashes as today, `Picked` is emitted, and a success toast says "Practice: nothing was pasted" (info kind). In the pop-up, it closes and the full window comes back without hiding (`restore_full_layout`, no `hide_window`) | `ShelfApp::pick`, first line: `if self.tours.practising() { return self.practice_pick(ctx, item, how); }` |
| `set_clipboard_text`, the picture writes, `monitor::paste_into_front_app` | `pick` never reaches them (above). Belt and braces: each also returns early, quietly, if practice mode is on. There is no `debug_assert!`, because other callers exist: About → "Copy support details" calls `set_clipboard_text`, and Settings is read-only in practice mode anyway (below). Today pictures are written inline with `cb.set_image` in `use_clip` and `use_snippet_id`. T3 moves both into one new `ShelfApp::set_clipboard_image`, so the guard sits in one place | The three functions |
| Clear history: its clipboard branch | `clear_history` clears the store, then calls `cb.clear()` on the **system clipboard** when `clear_system_clipboard` is on. In practice mode that branch is skipped (`if wipe && !self.tours.practising()`). The clone's `clear_system_clipboard = false` is a second guard | `ShelfApp::clear_history` |
| Clear history (the list part), delete, undo, pin, make temporary, keep, show as code, format, rename a picture, new snippet or folder, edit, save to Secrets, change value, delete a secret | **Real, on the practice store.** This is the point of practice mode: Undo, the Clear dialog and the in-place confirms all work as they will later. Undo can't cross a switch (`reset_item_state`, §4.2) | No guard needed: they act on `self.store` |
| Import…, Export…, Export history…, Save a backup first…, Open the data folder, Import from another app…, Bring Clipy's settings over… | **Disabled**, with the tooltip "Not available while you practise" | A shared `practice::guard(ui, practising, add)` that disables and adds the tooltip |
| Restore factory settings…, Start fresh…, Start when I log in | **Disabled**, same tooltip | Same |
| Settings | **Read-only.** Every section but Help draws inside `ui.add_enabled_ui(false, …)`, under a banner: "You're practising, so settings can't be changed. Leave the tour to change them." Leave tour is the banner's action. This covers every setting with effects outside the store: `show_tray` and `hide_dock_in_tray` (the tray icon and the Dock), shortcut recording (`hotkeys.apply`), "Start when I log in" (`platform::set_launch_at_login`), and About's buttons (Copy support details, Open the data folder, Check for updates). In Help the tour buttons stay enabled, and starting another tour leaves this one first. Help reads and writes `tours` through `real_store()` in practice mode (the states, the offers switch, Reset tour progress), never the practice clone. "Show the welcome again" is disabled with the practice tooltip, since the sheet records shortcuts and can bring Clipy settings over. Practice tours have no settings steps | `settings_tab`, first line |
| Global shortcuts the step waits for (`HotkeyPressed(History)`) | Handled in practice mode. The pop-up opens on the practice store | `handle_global_hotkeys` |
| Any other global shortcut, and the tray | Leaves the tour first (`Leave`, so it can be resumed), then acts on the real store | `handle_global_hotkeys`, `handle_tray` |

A source-scan test (§9.3) keeps the table true. It lists the guarded functions and fails if
one loses its guard, or if a new caller of `set_clipboard_text`, `set_clipboard_image`,
`cb.clear()`, `cb.set_image`, `rfd::FileDialog`,
`platform::set_launch_at_login` or `factory_reset` appears in code that has no guard.

As built (T3, the hardening in #171 and #176, T9):

- The scan (`practice::tests::guarded_calls_stay_guarded`) works per function and counts.
  `GUARDED` lists each function that must check `practising()` before every outside call it
  makes, with the number of such calls; `ALLOWED` lists the functions that may make them
  without a check, each with its count and the reason. Any outside call elsewhere, or a count
  that changed, fails. The calls it looks for (`OUTSIDE`) are wider than the list above:
  egui's own copy output, the paste key, every file write, rename and removal, the browser,
  the keyring and the login item too. ARCHITECTURE.md says how to add one.
- `GUARDED` also has `after_use` (the paste key press), `before_quit`, `reset_ui`,
  `clipy_block`, Settings' `general` (Start when I log in), `privacy` (Export history…) and
  `settings_tab`, `app_picker_ui`, `on_global_hotkey` (each press `handle_global_hotkeys`
  resolves) and `handle_tray`.
- egui's own label selection copies through `PlatformOutput::commands` after `App::ui`, past
  every guard above, so practice mode also installs `CopyGuard`, an egui plugin whose
  `output_hook` drops those copies while practising (#171).
- The guard on disabled controls is `practice::guard(ui, practising, add)`, not
  `widgets::practice_guard`.
- Real tours add a second guard (T9): `ToursUi::acting` is on while a step's setup or Show me
  runs, and factory reset, Start fresh, the snippets import and export, and the update check
  refuse then, so a tour's own code can't press them (§4.1's Look-only tours).

### 4.4 Real copies during practice mode

The person may copy something during a tour, and the welcome tour even asks for it. The
watcher saves that copy to the **real** history, as it always does. That's the product
working, not the tour.

So the practice list looks alive, `tour_logic` watches the real store. Each frame it compares a
small `CopyMark` with the one from the frame before:

```rust
struct CopyMark {
    last_seen: u64,          // Store::last_seen: the hash of the newest clipboard content seen
    copy_at: u64,            // Store::last_copy.at
    top: Option<(u64, u64)>, // the real top clip's (id, created)
}
```

- **A copy was seen** when `last_seen` or `copy_at` changed, except a change of `last_seen` to 0: the watcher sets 0 after wiping an expired secret from the clipboard (`monitor.rs`), which isn't a copy. The watcher sets both for every new
  clipboard content it reads, saved or not: `decide` records `last_copy` before the paused and
  skip checks (`monitor.rs`). ClipCraft's own clipboard writes also set `last_seen`, but none
  happen in practice mode (§4.3). `CopySeen` is emitted with `saved` and a reason.
- **The copy was saved** when `top` changed, by id **or** by `created`. With `replace_duplicate`
  on (the default), copying something already in the history moves that clip to the top with a
  new `created` and the **same id** (`Store::add_text_marked`). That's the copy most people make
  first, and a check on "newest id" would miss it. The check runs in the frame the copy is seen
  and in the next one. The watcher adds the clip under the same lock that records `last_copy`.
- **The copy was not saved.** The reason is the first of these that applies:
  1. the real store is `paused`;
  2. `ignore_next` was used;
  3. `last_copy.saved` is false, and `last_copy.reason` says why: "excluded app", "marked
     short-lived" or "from another device";
  4. otherwise "didn't match your rules": an ignore pattern, sensitive text set to "don't
     record", or "Save text" turned off.

  W2 has copy for each (§7.3).
- **Mirroring.** A saved copy is cloned into the top of the practice store with a **fresh
  practice id** (§4.2), and `mirrored` maps it to the real id. A re-copy whose real id is
  already mirrored moves that practice item to the top instead of adding another. Pictures share
  their `Arc`. Temporary items keep their expiry, and expire through the practice store's own
  `expire` (§4.2), with no clipboard wipe.

Mirrored items carry no "Sample" badge, because they're the person's own. Deleting or pinning
a mirrored item in practice mode affects only the practice copy. The final card of a practice
tour says this once: "Things you copied during the tour are in your history as usual."

### 4.5 Real tours: putting settings back

A Real tour that changes settings (`appearance`, `shortcuts`, `popup-options`, `types`,
`order`, `menu`: as built, the tours with put-back fields in §7.4; `privacy` has none, since
Pause is shown and undone in its step 1) snapshots `Settings` when it starts. Its last step compares the two. If anything changed, the
card lists what changed, at most four lines (for example "Theme: Forest"), and offers:

```
  You changed 2 settings during this tour.
    Theme: Forest
    Accent: Rose
  [Put back what I had]                          [Keep them]  (primary)
```

"Put back what I had" restores only the fields the tour's own steps could touch (a per-tour
list, such as `theme`, `color_theme`, `accent` for `appearance`). It never restores the whole
struct, so a setting the person changed elsewhere in the meantime isn't undone. It also never
restores `max_history`, `clear_on_quit`, `clear_every`, `max_age_days` or anything that already
deleted data. Those go through their own confirm dialogs, and Real tours never ask for them.

As built (T9): the snapshot is `ToursUi::before`, taken in `begin_run` for a tour with
`tour_catalogue::put_back_fields`. Each field is a `tours::SettingField` (its label, its value
as shown, `changed` and `restore`, which copies only its own stored fields). Leaving the tour
any way but its last step drops the snapshot and keeps the changes, and quitting records the
step. Show me never changes a setting. After a put-back the language and the global
shortcuts are applied again if they changed.

### 4.6 Edge cases

| Situation | Behaviour |
|---|---|
| Quit (⌘Q, the tray's Quit, "Quit ClipCraft" in the still-running dialog, or the system logging out) mid-tour | `before_quit` calls `leave_practice` first, records `InProgress`, then saves the **real** store. Test: §9.3 |
| The window is closed mid-tour | `WindowHidden`. Practice mode stays (the window is just hidden). The tray tour uses this. If the window is shown again from the tray or by an unrelated shortcut, the tour leaves first |
| A dialog the step didn't ask for opens (Clear history? from ⌥⌘⌫) | In practice mode it works on the practice store. The card hides while any modal that isn't the step's anchor is open, and comes back after |
| `history.db` is unreadable | Practice tours still work (the practice store has no file). The real session keeps its in-memory history untouched behind the swap |
| The app is in a `--screenshot` run | The store is already sample data. Practice mode builds a second sample store the same way, so check pictures of tours look like the real thing (§9.1) |
| A temporary sample item would expire mid-step | The practice store's `expire` skips the item the step points at (§4.2). A step never depends on a countdown (§6.5) |
| Saving is paused | `CopySeen` still fires, because the watcher records `last_copy` while paused. It comes with `saved: false` and the reason "paused". W2 says so and offers Resume (§7.3) |
| The person deletes a real item, starts a tour within 5 s, and presses ⌘Z | Nothing happens: `reset_item_state` dropped the Undo when practice mode started. That's the cost of never letting an Undo cross stores. The same holds the other way |
| Settings unreadable this session (`Store::unreadable` lists `settings.json`) | Tours work. Progress isn't saved this session, since settings aren't written. The hub says "Tour progress can't be saved right now." |

---

## 5. UI in egui

### 5.1 Layers and draw order

`ShelfApp::ui` draws the overlay last, after `close_hint_ui` (and after `popup_ui` in the
pop-up branch):

```rust
// app.rs ui(), end of both branches
self.tour_overlay(&ctx);   // tour_ui.rs: dim + ring + card, or the offer card
```

| Part | Layer | Sense |
|---|---|---|
| Dim (the area outside the spotlight) | `LayerId::new(Order::Middle, Id::unique("tour-dim"))`, painted only | none: clicks go through to the app |
| Ring | One order above the anchor's own layer. For an anchor in the panels (`Order::Background`): `Order::Middle`, painted on the dim's own `tour-dim` layer, after the dim (two separate painter layers outside the area order are drawn in hash-map order, so a separate ring layer could land under the dim). For an anchor inside a menu, pop-over or dialog (`Order::Foreground`): `Order::Tooltip` | none |
| Card | `egui::Area::new(Id::unique("tour-card")).order(Order::Tooltip)` | its buttons only |
| Offer card | `egui::Area::new(Id::unique("tour-offer")).order(Order::Foreground)` | its buttons only |

**Why the dim is on `Order::Middle`.** A painter layer made with `LayerId::new` is never an
`Area`, so it isn't in egui's area order. `GraphicLayers::drain` draws such layers *after* every
ordered layer of the same `Order` (egui 0.37 `layers.rs`, the "safety net" path at line 267).

- On `Order::Foreground`, the dim would cover menus, pop-overs and `Modal`s, which are
  `Foreground` areas. That would dim the More menu (detail step 2, secrets K1), the folder ···
  pop-over and Clear history? (delete step 3).
- On `Order::Middle`, it sits above the panels (`Background`) and below every menu and dialog,
  which show undimmed.
- One side effect: the shortcut strip is a `Middle` area, so it is drawn dimmed while ⌘ is held
  during a tour. That's acceptable, since it only shows while the key is down.

The ring follows its anchor's layer for the same reason:

- For an anchor in the panels, a menu opened over it covers the ring too, instead of the ring
  floating on top.
- For an anchor inside a menu or dialog, the ring is drawn on `Tooltip`, so it shows above that
  menu. No hole is cut for such an anchor, since the dim doesn't reach the menu.

The coach mark is **non-modal**. Nothing blocks the app. The person can click anywhere,
including the highlighted widget, which is the point of a Do step. The card sits on
`Order::Tooltip`, so it stays above egui `Modal`s. egui lets layers above the top modal
interact (`is_above_modal_layer`), and a test (§9.3) checks that the card's buttons still take
clicks while a modal is open.

### 5.2 Anchors: the registry

Widgets register themselves as anchors the same way they register shortcut badges today
(`theme::Hint`). A trait goes on `Response`:

```rust
// tour_ui.rs
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Anchor {
    // shell
    SidebarTab(Tab), SidebarFilter(Filter), SidebarSection(Section), SavingSwitch,
    StatusHotkey, StatusKeysButton, StatusHelpButton, NarrowFilterButton,
    // history
    HistorySearch, HistoryList, HistoryRow(u64), RowPin(u64), RowBin(u64),
    DetailPaste, DetailCopyOnly, DetailPin, DetailMore, DetailBin, DetailContent,
    DetailMeta, DetailCountdown, DetailReveal, DetailKeep, DetailSaveToSecrets,
    DetailLangMenu, DetailFormat, PictureName, Banner,
    // pop-up
    PopupSearch, PopupList, PopupRow(usize), PopupTabs, PopupPreviewToggle, PopupFooter,
    // snippets, secrets
    SnippetsNewFolder, SnippetsNew, SnippetEditorText, SnippetInsert, SnippetShortcut,
    FolderMenu, SecretsNew, SecretsList, SecretValue, SecretShow, SecretStoredIn,
    // settings
    SettingsRow(SettingKey), ThemeGrid, AccentRow, LanguageSegment, ShortcutField(HotAction),
    // dialogs
    ClearDialogKeepPinned, ClearDialogEverything, UndoToast,
}

pub trait TourAnchor { fn tour_anchor(self, a: Anchor) -> Self; }

impl TourAnchor for egui::Response {
    fn tour_anchor(self, a: Anchor) -> Self {
        register(&self.ctx, a, Hit { id: self.id, rect: self.rect,
                                     visible: self.interact_rect, layer: self.layer_id });
        if wants_reveal(&self.ctx, a) {          // the current step points here
            self.scroll_to_me(Some(egui::Align::Center));
        }
        self
    }
}
```

- `register` writes into a per-frame map in `ctx.data` (`Id::unique("tour-anchors")`,
  cleared when `ctx.cumulative_pass_nr()` changes), like `badges-placed` in `theme.rs`. When
  no tour or offer is active, `register` returns at once (one `ctx.data` read), so the cost is
  nil.
- `visible` is `interact_rect` (the rect cut by the clip), as `Hint::hint` uses. An anchor
  with an empty `visible` counts as not drawn.
- **Anchoring is by enum, not by egui's auto `Id`.** Most Slate widgets get ids from their
  place in the layout, which change when the layout changes. The enum is stable and
  compile-checked. The registry still keeps the widget's `Id`, for AccessKit (§6.2) and for
  focusing the anchor (§6.1).
- Rows anchor by item id (`HistoryRow(u64)`). The step picks the id in its `setup` (a sample in
  practice mode) and stores it in `ToursUi`. A step's `anchor` list then reads
  `Anchor::HistoryRow(TARGET)`, which `tour_ui` resolves.
- **Fallbacks.** `Step::anchor` is a list. The first one drawn this frame wins, for example
  `[SidebarFilter(Pinned), NarrowFilterButton]`. If none is drawn for two frames in a row, the
  card is placed centred in the content with no ring and no caret. Its text still makes sense,
  because the copy never says "the button on the left". A debug log line names the step.
- **Scroll into view.** A row out of view in the virtual list is never laid out, so it can't
  register. Each step whose anchor is a row sets `self.shell.scroll_to_sel = true` and selects
  the row in `setup`. History already scrolls the selection into view
  (`every_item_the_arrows_reach_is_drawn`).

### 5.3 Placement

`fn place(anchor: Option<Rect>, card: Vec2, bounds: Rect, prefer: Side) -> Placement` is pure
and unit-tested (§9.2):

- `bounds` is the window's content rect, inset 8, minus any open modal's rect (a modal that is
  the step's anchor container excepted).
- Card width: `tok::POPOVER_W` (320), or `bounds.width()` if narrower (280 minimum). Height is
  measured on the previous frame. On a step's first frame the card is drawn at alpha 0 to
  measure it, so it doesn't jump.
- Try `prefer`, then the opposite side, then the two others. A side fits when the card fits in
  `bounds` with a 12 pt gap from the anchor (the caret's 6 pt plus 6). On the cross axis the
  card centres on the anchor, clamped into `bounds`, and the caret follows the anchor's centre,
  clamped 16 pt from the card's corners.
- **Docked** when no side fits: the card spans `bounds` (at most 360 wide, centred), docked to
  the bottom of the window, or to the top when the anchor's centre is in the bottom half. It has
  no caret. The ring alone shows the anchor.
- **Compact** when docked and the card would still cover the anchor (a very short window):
  only the header, the title and the buttons show. The body goes behind a "More" disclosure.
- The card never covers its anchor's `visible` rect. That's the property test.
- **Default sides by region:** sidebar anchors prefer Right. List anchors (search, rows)
  prefer Right (onto the detail panel). Detail-panel anchors prefer Left (onto the list).
  Status-bar anchors prefer Above. Dialog anchors prefer Below the dialog.

**The pop-up.** The pop-up is the same window, turned into 380 × 480 (or 720 × 480 with the
preview).

- With the preview, list anchors place the card Right, over the detail panel, which the step
  doesn't need. Detail anchors place it Left.
- Without the preview (380 wide), every placement docks: to the bottom of the list, over the
  footer, or to the top when the anchor is in the bottom half. Width is 380 − 16.
- The pop-up closes when it loses focus. The card never takes focus by itself in the pop-up,
  and F6 moves into it without leaving the window, so this never fires because of the tour.

**Small windows.** The smallest window is 760 × 480 at Normal size (`window::MIN_SIZE`), larger
at bigger interface sizes. Below 860 pt the sidebar is a rail: sidebar anchors fall back to the
rail item (`SidebarTab`) or the narrow pop-up buttons (`NarrowFilterButton`), and placement is
Right of the 52 pt rail. Tests render every step at 760 × 480, 1100 × 680 and the pop-up, at
interface sizes 1.0 and 1.3 (§9.4).

### 5.4 Look (Slate tokens)

**The card:**

| Part | Token |
|---|---|
| Frame | fill `raised`, 1 pt `border_subtle`, radius `R_DIALOG` (12), `ELEV_POPOVER`, padding 16 |
| Width | `POPOVER_W` 320 (280 minimum) |
| Header row | Progress text "2 of 6" in `Caption` Medium `text_tertiary`, the progress dots (the welcome sheet's `page_dots`, moved to `widgets::page_dots`), then ··· and × as 32 × 32 ghost icon buttons |
| Title | `Heading` (15/20 Semi Bold) `text_primary` |
| Body | `Body` (13/18) `text_secondary`, at most 3 short sentences, wraps at the card width |
| "Try it" line | `Body` Medium `text_primary`, with keycaps (`widgets::keycap`, chords 2 apart) for the person's own shortcut |
| Success line | `widgets::status(ui, StatusKind::Success, …)`: check icon + `Label` `text_primary` |
| Sample note | `Caption` `text_tertiary`, "Practice mode · sample items" on the first step of a practice tour |
| Buttons | One row, gap 8, top padding 4: left "Skip this step" / "Back" as `text_button`; right Show me (`Kind::Primary` while waiting) or Next / Done (`Kind::Primary` after). `CONTROL_H` 32 |
| Caret | A 12 × 6 triangle in `raised` with a 1 pt `border_subtle` edge, on the side facing the anchor |

**The ring and the dim:**

| Part | Spec |
|---|---|
| Ring | 3 pt `accent_fill`, `StrokeKind::Outside`, at 4 pt outside the anchor's rect, radius `control_radius() + 4`. The keyboard focus ring sits at +0…+2 (slate.md §4.18), so the two never overlap, and `focus/ring` keeps meaning keyboard focus only (critique C1) |
| Dim | A new derived colour, `theme::tour_dim(pal)`: the theme's `scrim` colour at the largest alpha, at most half of `scrim`'s, that keeps `text_tertiary` at ≥ 4.5 on dimmed `window`, `sidebar` and `surface`. It is computed once per palette (in 1/255 steps) and tested (§6.4). High contrast: alpha 0 (no dim, as High contrast draws no glow or grid) |
| Hole | Only for anchors in the panels (`Order::Background`). The ring's rect. The dim is painted as four rects around the hole's box plus four corner pieces (a `PathShape` per corner, the square minus the quarter circle), so the hole has the ring's rounded corners |
| Look steps only | Dim on. Do steps keep the dim too: the hole leaves the widget clear, and the rest stays readable and clickable by design |

**Motion** (slate.md §2.4):

- The card enters with a fade and a 4 pt move toward the anchor (`MOTION_BASE`, 0.14 s, the
  enter easing), and leaves with a fade (`MOTION_FAST`).
- The ring and hole move between anchors at `MOTION_BASE`.
- At the start of a Do step the ring pulses twice (alpha 1 → 0.55 → 1, 0.6 s each), then stays
  still.
- With Reduce motion: no move, no pulse. The card and ring fade at `MOTION_FAST` (the opacity
  exception), and the hole jumps.

**Six themes and seven accents.** Every colour above comes from `Pal` through `palette_for`, so
all 36 palettes work with no special cases, except High contrast's zero dim. Glow, glass and
the grid don't apply to the card: it is `raised`, as dialogs are.

### 5.5 Sketches

Wide window, practice mode, a Do step waiting (`pins`, step 2). The card is Right of a row,
over the detail panel. `░` is the dim.

```
┌ ClipCraft — Practice ──────────────────────────────────────────────────────────────┐
│░░░░░░░░░░░░░░░░░│ ⓘ You're practising with sample items. Nothing here changes      │
│░ History        │   your real history.                               Leave tour    │
│░  All        18 │░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│
│░  Text       14 │░ Search history          ⌘F ░░░│░ Text ░░░░░░░░░░░░░░░░░░░░░░░░░│
│░  Pinned      2 │░ Pinned ░░░░░░░░░░░░░░░░░░░░░░░│ ┌────────────────────────────────┐
│░ Snippets     6 │░ 1 🔒 GitHub token ••••  10 min ░◀│ 2 of 3                  ···  × │
│░ Secrets      3 │░ Recent ░░░░░░░░░░░░░░░░░░░░░░░│ │ Pin it                         │
│░ Settings       │╔═══════════════════════════════╗│ │ Pinned items stay at the top,  │
│░                │║ 4 ☰ Meeting notes: mo… 📌  32 s║│ │ and Clear history can keep     │
│░                │╚═══════════════════════════════╝│ │ them.                          │
│░                │░ 5 {} import json…  py   2 min ░│ │ Try it: press ⌘ P, or click 📌 │
│░                │░ 6 🔗 https://example…   1 min ░│ │                                │
│░ Saving copies ●│░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│ │ Skip this step       [Show me] │
│                 │                                 │ └────────────────────────────────┘
├─────────────────┴────────────────────────────────────────────────────────────────────┤
│ Practice mode — sample items only                 Open from any app ⇧ ⌘ V   [?] [⌨]  │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

The same step after the person presses ⌘P:

```
                                                  ┌────────────────────────────────┐
                                                ◀ │ 2 of 3                  ···  × │
                                                  │ Pin it                         │
                                                  │ ✓ Pinned. It moved to the top. │
                                                  │                                │
                                                  │ Back                    [Next] │
                                                  └────────────────────────────────┘
```

The pop-up without the preview (380 × 480): the card docks to the bottom over the footer
(`welcome`, step 4).

```
┌────────────────────────────────────┐
│ [Search history        ] [◷|</>][▭]│
│ ╔════════════════════════════════╗ │
│ ║ 1 🔒 GitHub token ••••   10 min║ │
│ ╚════════════════════════════════╝ │
│ ░2 ☰ Order #48213 — tr…     1 d ░ │
│ ░3 ☰ Meeting notes: mo…    32 s ░ │
│ ┌────────────────────────────────┐ │
│ │ 4 of 6                    ··· ×│ │
│ │ Pick one                       │ │
│ │ Use ↑ ↓ and press ⏎, or click. │ │
│ │ Nothing is pasted while you    │ │
│ │ practise.                      │ │
│ │ Skip this step       [Show me] │ │
│ └────────────────────────────────┘ │
└────────────────────────────────────┘
```

Narrow window (760 × 480, rail), `search` step 3 pointing at the narrow filter button, card
Below:

```
┌──┬──────────────────────────────────┬──────────────────────────┐
│◷ │ [Search history     ] ╔════════╗ │ Text                     │
│</>│                      ║ All 18 ▾║ │ [Paste] [Copy only] …    │
│🔒│ Pinned               ╚════════╝ │                          │
│⚙ │ 1 🔒 GitHub token  ┌────────────▲───────────────┐          │
│  │ 2 ☰ Order #482…    │ 3 of 4                ··· ×│          │
│  │ Recent             │ Show one kind              │          │
│  │ 3 🔒 Bank card     │ Choose Pinned to see only  │          │
│  │ 4 ☰ Meeting no…    │ the items you pinned.      │          │
│  │                    │ Skip this step   [Show me] │          │
│● │                    └────────────────────────────┘          │
├──┴─────────────────────────────────────────────────────────────┤
│ Practice mode — sample items only          ⇧ ⌘ V    [?] [⌨]    │
└────────────────────────────────────────────────────────────────┘
```

The welcome sheet's last page with the new footer:

```
┌──────────────────────────────────────────────────┐
│ Private by default                               │
│ Passwords and card numbers you copy are spotted, │
│ hidden, and removed after 60 s. ClipCraft checks │
│ for updates once a day…                          │
│ ▸ Bring my Clipy settings over                   │
│                      ○ ○ ▬                       │
│ [Skip]        [Back] [Start using ClipCraft]     │
│                                [Show me around]  │
└──────────────────────────────────────────────────┘
```

When the four buttons don't fit on one row (Portuguese: "Começar a usar o ClipCraft" +
"Mostre como funciona"), the footer takes two rows on purpose (#446): the two main actions
share the whole top row, half the width each, and Skip and Back sit below them at the left.

```
│ [ Começar a usar o ClipCraft ] [ Mostre como funciona ] │
│ [Pular] [Voltar]                                        │
```

The settings put-back card (§4.5) and the offer card (§3.6) are sketched in those sections.

### 5.6 Practice mode on screen

The person must never mistake samples for their own data:

- The window title reads "ClipCraft — Practice" (`ViewportCommand::Title`). It goes back on
  leave.
- An Info banner sits at the top of the content on every screen (`widgets::banner`,
  `BannerKind::Info`, accent bar): "You're practising with sample items. Nothing here changes
  your real history." with the Leave tour action. It takes the banner slot, so it shows before
  the paused or paste-blocked banners. Those are real states, and they still show below it.
- The status bar's left text reads "Practice mode — sample items only" in place of "Last
  copy…".
- Each sample row has a Neutral "Sample" badge in the badge slot (`widgets::badge`) and is
  read as "…, sample" by screen readers. Items mirrored from real copies (§4.4) don't have it.
  The sample ids are kept in the sandbox (`Sandbox::samples`, a `HashSet<u64>`), not on
  `Clip`, so the item type and its storage don't change.
- In the pop-up, the footer's left text reads "Practice · sample items".

### 5.7 The Help button

A 32 × 32 ghost icon button (`Icon::Help`, "?") in the status bar, left of the keyboard button.
Its tooltip is "Help and tours (F1)" (macOS: "(⌘?)"). Click, F1 or ⌘? opens Settings → Help.

It shows the 6 pt `accent_fill` dot (slate.md §4.11) when there is something to see: a New
tour not announced yet, or a tour left halfway. One dot at a time still holds: the update dot
is on Settings, this one is on Help. In the rail (narrow) it stays, since the status bar keeps
its buttons. With `tab_icons` off it still shows, as it's an icon button.

---

## 6. Accessibility

### 6.1 Keyboard

Everything works without a pointer:

| Key | When | Does |
|---|---|---|
| F6 (macOS also ⌥⌘T) | A tour or offer is showing | Moves keyboard focus into the card (to its primary button), or back to the widget that had it before (kept in `ToursUi`). F6 is the usual "next pane" key. ⌥⌘T is free (⌘T is temporary, and `global_keys` uses ⌥⌘ only with arrows, digits, P and ⌫), and MacBooks need fn for F6 |
| Tab / ⇧Tab | Focus in the card | Moves through the card's buttons. It wraps inside the card (intercepted like `sidebar_arrows`), so Tab never jumps somewhere surprising |
| Enter / Space | A card button focused | Presses it. With nothing in the card focused, Enter belongs to the app (a list's Enter uses the item, as today) |
| Esc | Focus in the card | Leaves the tour (×), keeping progress |
| Esc | Focus in the app, empty search, no menu, pop-over or dialog open | Leaves the tour **instead of** hiding the window. In `history_keys` and the Secrets and Snippets list keys, the "hide" branch checks `self.tours.active()` first. Esc that clears a search or closes a menu keeps its job. In the pop-up, Esc closes the pop-up as today, and a step waiting on the pop-up goes back to waiting |
| F1 (macOS ⌘?) | Anywhere in the window | Opens Settings → Help |

- On a tour's start, and after Next, Back or Show me pressed from the card, focus goes to the
  card's primary button. When the person completes a Do step with their own key or click,
  focus stays where they are, and the live region announces it (§6.2), so they can carry on.
- Every Do step names a keyboard way in its "Try it" line, such as "press ⌘ P, or click 📌".
  Show me is always reachable by keyboard.
- The card's buttons have `.hint` badges like any button (Show me ⏎ when focused, esc on ×).

### 6.2 Screen readers (AccessKit)

- The card is a group node with `Role::Dialog` (non-modal; no modal flag) named after the tour:
  "Tour: Pin what you reuse, step 2 of 3". Its title and body are plain labels inside it.
- The body label is a polite live region:
  `ctx.accesskit_node_builder(id, |n| n.set_live(accesskit::Live::Polite))`. A screen reader
  reads a new step, or "Done. Pinned. It moved to the top. Press F6 to go to the tour.", without
  moving focus. The success copy always ends with the F6 hint for screen-reader users. It goes
  in the AccessKit label only, not the visible text.
- The ring is decorative and has no node. The anchor's own node gets a description that points
  to the card (`push_described_by(card_body_id)`, if egui 0.37's builder exposes AccessKit's
  relation; otherwise the anchor's label gains ", tour step"), so landing on the highlighted
  widget says why.
- Keycaps in the copy are read as words: `shortcuts::spoken(hotkey)` gives "Shift Command V" /
  "Control Shift V", and is the label of the "Try it" line's keycap group.
- Progress dots are one node, labelled "Step 2 of 6", as `page_dots` does today ("Page {} of
  {}").
- Sample rows read "…, sample" (§5.6). Rows still never read a secret or hidden value
  (`history_rows_are_named_and_never_read_a_value` stays).
- The offer card is a group "Tour offer: Secrets", with named buttons, and doesn't take focus.

### 6.3 Reduce motion

As in §5.4: no slide, no pulse, no ring travel, only `MOTION_FAST` fades. The setting is the
existing `reduce_motion` (`theme::reduce_motion`). Its default already follows the system
(#42).

### 6.4 Contrast

The card uses only token pairs slate.md §7.3 already checks (text on `raised`, the buttons,
badges, keycaps, status lines). New checks join `theme::tests::contrast`, across all 36 palettes:

1. **Ring:** `accent_fill` against `window`, `sidebar`, `surface`, `raised`, `selected` and
   `hover`, each undimmed and dimmed (`over(tour_dim(pal), bg)`), at ≥ 3.0. The anchor is
   undimmed. The test also covers the dim case, since the ring's outer edge meets the dim.
2. **Dim keeps text readable:** `text_primary`, `text_secondary` and `text_tertiary` on
   `over(tour_dim(pal), window | sidebar | surface | selected)` at ≥ 4.5 (`text_tertiary` on
   dimmed `selected` at 5.0, as slate.md §7.3 sets for `selected`). The dim is built to pass
   this, and the test proves it.
3. **The Sample badge** is the Neutral badge pair, already tested.
4. **High contrast:** `tour_dim` alpha is 0.

### 6.5 No time pressure

- Nothing in a tour has a timeout. No step advances on its own, and a success waits for Next.
- Toasts that a step mentions ("Deleted · Undo", 5 s) are real app behaviour. The `delete`
  tour never asks the person to beat them: its Undo step accepts ⌘Z at any time while the step
  is shown. In practice mode, the Undo toast's 5 s is lengthened to stay up while that step
  waits (`ToastState` gets a `hold` flag the tour sets).
- Temporary sample items expire in practice mode as they would for real (§4.2), but never the
  one a step points at (§4.6). The 10 s auto-hide
  after Show is real behaviour. The `temporary` step about it is a Look step.
- Leaving and resuming is always possible, and the hub keeps the step.

### 6.6 Language

Every visible string goes through `t`, `tf` or a translating helper and needs a Portuguese
entry (§7.1). The card's width is fixed, and its text wraps, so Portuguese only makes it
taller. The tests in §9.4 render every step in Portuguese at 760 × 480 and at interface size
1.3, and check the card stays inside the window and off its anchor.

---

## 7. Copy

### 7.1 Rules and the i18n mechanics

- Plain words, short sentences, at most three per body. Second person, present tense. No
  jargon: no "clipboard manager", "toggle", "modal", "global hotkey" (say "shortcut"), or
  "sandbox" (say "practice").
- Name controls by their visible label, in sentence case ("Copy only", "Save to Secrets…").
- Never hard-code a key the person can change. `{hotkey}` is replaced by keycaps for their
  `hotkey_history`, `{snippets_hotkey}` for `hotkey_snippets`. Fixed keys are written in
  `theme::sc` form, so they show ⌘ on the Mac and Ctrl elsewhere.
- Where macOS and the others differ in words ("menu bar" / "tray", "Keychain" / "Credential
  Manager" / "Secret Service"), use `theme::per_os` or the existing vault-name helper. Never
  "menu bar or tray" (slate.md §11, P8).
- "Secrets" and "Snippets" stay in English in Portuguese (`i18n_check::KEEP`, #23).

**How the strings are found.** `i18n_check` only sees literals passed straight to translating
calls ("Text built elsewhere (a `const` list…) is not seen"). So the catalogue writes each
step's copy through a new translating helper:

```rust
copy: |c| StepCopy::new(
    t("Pin it"),
    t("Pinned items stay at the top, and Clear history can keep them."),
    try_line(c, "Try it: press {} P, or click the pin.", &[&c.cmd]),   // tf-style
).success(t("Pinned. It moved to the top.")),
```

`StepCopy::new` and `success` take already-translated `&str`. `try_line` is added to
`i18n_check::TRANSLATING` (it formats like `tf`). Every literal then has a `PT` entry, and
`every_portuguese_entry_is_used` keeps the table clean when copy changes.

### 7.2 Shared chrome

| Id | English | Portuguese (draft) |
|---|---|---|
| card.progress | {} of {} | {} de {} |
| card.progress.spoken | Step {} of {} | Passo {} de {} |
| card.show_me | Show me | Mostre para mim |
| card.next | Next | Avançar (existing entry) |
| card.back | Back | Voltar (existing entry) |
| card.done | Done | Concluir |
| card.skip_step | Skip this step | Pular este passo |
| card.leave | Leave tour | Sair do tour |
| card.menu.skip_tour | Skip the tour | Pular o tour |
| card.menu.never | Don't show tours again | Não mostrar mais tours |
| card.menu.restart | Start over | Recomeçar |
| card.practice_note | Practice mode · sample items | Modo de prática · itens de exemplo |
| card.f6 (spoken only) | Press F6 to go to the tour. | Pressione F6 para ir ao tour. |
| banner.practice | You're practising with sample items. Nothing here changes your real history. | Você está praticando com itens de exemplo. Nada aqui muda o seu histórico de verdade. |
| status.practice | Practice mode — sample items only | Modo de prática — só itens de exemplo |
| popup.practice | Practice · sample items | Prática · itens de exemplo |
| title.practice | ClipCraft — Practice | ClipCraft — Prática |
| badge.sample | Sample | Exemplo |
| toast.practice_pick | Practice: nothing was pasted | Prática: nada foi colado |
| tooltip.blocked | Not available while you practise | Indisponível enquanto você pratica |
| settings.practice | You're practising, so settings can't be changed. Leave the tour to change them. | Você está praticando, então as configurações não podem ser mudadas. Saia do tour para mudá-las. |
| w2.not_saved | ClipCraft saw that copy but didn't save it, because {}. | O ClipCraft viu essa cópia, mas não a salvou, porque {}. |
| w2.reasons | it came from an app you excluded / the app marked it as short-lived / it came from another device / Ignore next copy was on / it matched one of your rules | veio de um app que você excluiu / o app marcou como passageira / veio de outro dispositivo / "Ignorar a próxima cópia" estava ligado / bateu com uma das suas regras |
| w2.recopied | Got it. It was already in your history, so it moved to the top. | Pronto. Já estava no seu histórico, então foi para o topo. |
| end.copies_kept | Things you copied during the tour are in your history as usual. | O que você copiou durante o tour está no seu histórico, como sempre. |
| offer.title | New here? | Primeira vez aqui? |
| offer.body | Take a 1-minute tour of {}. | Faça um tour de 1 minuto por {}. |
| offer.start | Start tour | Começar o tour |
| offer.later | Not now | Agora não |
| offer.stop | Don't offer tours | Não oferecer tours |
| toast.tours_off | Tours are off. Find them in Settings → Help. | Tours desligados. Eles estão em Configurações → Ajuda. |
| welcome.tour_button | Show me around | Mostre como funciona |
| help.button_tip (mac / other) | Help and tours (⌘?) / Help and tours (F1) | Ajuda e tours (⌘?) / Ajuda e tours (F1) |
| hub.section | Help | Ajuda |
| hub.tours | Tours | Tours |
| hub.offers | Offer tours when I open something new | Oferecer tours quando eu abrir algo novo |
| hub.start / resume / replay | Start / Resume / Replay | Começar / Retomar / Rever |
| hub.done / skipped / new / updated | Done / Skipped / New / Updated | Concluído / Pulado / Novo / Atualizado |
| hub.reset | Reset tour progress… | Zerar o progresso dos tours… |
| hub.reset_q | Mark every tour as not started? | Marcar todos os tours como não iniciados? |
| hub.unsaved | Tour progress can't be saved right now. | O progresso dos tours não pode ser salvo agora. |
| hub.groups | Start here / Everyday / Keep things safe / Make it yours / Moving and maintenance | Comece aqui / No dia a dia / Para ficar seguro / Do seu jeito / Mudanças e manutenção |
| putback.title | You changed {} settings during this tour. | Você mudou {} configurações durante este tour. (`tn` for 1) |
| putback.undo / keep | Put back what I had / Keep them | Voltar ao que eu tinha / Manter |

### 7.3 The top tours, step by step

The tables give the English copy for every step of the eight highest-ranked tours. W1 is
`welcome` step 1. "Try" is the try-it line, and "OK" is the success line. Kind is L (Look), D
(Do) or R (Real-world). Anchors are §5.2's names.

#### `welcome`: Welcome to ClipCraft (practice, 6 steps, about 1 minute)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| W1 | L · `HistoryList` | This is your history | Everything you copy shows up here, newest first. For this tour you'll practise with sample items. | |
| W2 | D · `HistoryList` · `CopySeen` | Copy something | Switch to any app and copy a few words, as you always do. Then come back. | Try: copy some text in another app. OK: Got it. Your copy is at the top. |
| W3 | D · `StatusHotkey` · `HotkeyPressed(History)` or `PopupOpened` | Open it from anywhere | This shortcut opens ClipCraft from any app. It works here too. | Try: press {hotkey}. OK: That's the pop-up. It opens wherever you are. |
| W4 | D · `PopupList` (or `HistoryList` in full-window mode) · `Picked` | Pick one | Use ↑ ↓ and press ⏎, or click an item. Nothing is pasted while you practise. | OK (paste allowed): Done. Outside the tour, ClipCraft pastes it into the app you were in. OK (macOS, not allowed): Done. Outside the tour it's copied, and you press ⌘V. To let ClipCraft paste, allow it in Accessibility. |
| W5 | D · `RowPin(sample)`, `DetailPin` · `Pinned` | Keep what you reuse | Pin an item to keep it at the top. | Try: press {⌘} P, or click the pin. OK: Pinned. It stays at the top. |
| W6 | L · `StatusHelpButton` | Help is always here | Every part of ClipCraft has a short tour like this one. Find them here, or press F1 (⌘?). | Buttons: Done (primary), See all tours (secondary, opens the hub) |

Platform and state variants:

- W2 when saving is paused (`CopySeen { saved: false }`, reason paused): body "Saving is
  paused, so that copy wasn't saved." Try: "Resume saving, then copy some text again." The
  Resume button is inline, the anchor is `SavingSwitch`, and the step keeps waiting.
- W2 when a copy is seen but not saved for another reason: "ClipCraft saw that copy but didn't
  save it, because {reason}." The reason is in plain words: "it came from an app you excluded",
  "the app marked it as short-lived", "it came from another device", "Ignore next copy was on",
  or "it matched one of your rules". Try: "Copy something else." The step keeps waiting, and
  Show me still works.
- W2 when the copy was already in the history: the existing item moves to the top, and the
  success line reads "Got it. It was already in your history, so it moved to the top."
- W2 on Linux under Wayland: same text. Copies are still seen (the watcher polls the
  clipboard).
- W3 when global shortcuts are unavailable (`hotkeys.global.is_none()` or `hotkeys.error`):
  body "Shortcuts can't be set up in this session, so use the window instead." Try: "Click Show
  me to open the pop-up." Show me calls `open_popup`.
- W3 with no shortcut set (`hotkey_history` empty): body "You haven't set a shortcut yet. Set
  one in Settings → Shortcuts." It becomes a Look step.
- W4 in full-window mode (`OpenMode::Window`): anchor `HistoryList`, same copy.

Portuguese draft:

| # | Título | Texto | Tente / OK |
|---|---|---|---|
| W1 | Este é o seu histórico | Tudo o que você copia aparece aqui, do mais novo para o mais antigo. Neste tour você vai praticar com itens de exemplo. | |
| W2 | Copie alguma coisa | Vá para qualquer app e copie algumas palavras, como sempre. Depois volte aqui. | Tente: copie um texto em outro app. OK: Pronto. Sua cópia está no topo. |
| W3 | Abra de qualquer lugar | Este atalho abre o ClipCraft em qualquer app. Aqui também funciona. | Tente: pressione {hotkey}. OK: Esse é o pop-up. Ele abre onde você estiver. |
| W4 | Escolha um item | Use ↑ ↓ e pressione ⏎, ou clique num item. Nada é colado enquanto você pratica. | OK: Pronto. Fora do tour, o ClipCraft cola no app em que você estava. OK (macOS, sem permissão): Pronto. Fora do tour ele é copiado e você pressiona ⌘V. Para o ClipCraft colar, permita em Acessibilidade. |
| W5 | Guarde o que você reutiliza | Fixe um item para mantê-lo no topo. | Tente: pressione {⌘} P ou clique no alfinete. OK: Fixado. Ele fica no topo. |
| W6 | A ajuda está sempre aqui | Cada parte do ClipCraft tem um tour curto como este. Encontre todos aqui, ou pressione F1 (⌘?). | Concluir · Ver todos os tours |

#### `popup`: Open from any app (practice, 4 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| P1 | D · `StatusHotkey` · `PopupOpened(History)` | Open the pop-up | Press the shortcut in any app. The pop-up opens where your pointer is. | Try: press {hotkey}. OK: Here it is. Press the shortcut again to move to the next item. |
| P2 | D · `PopupSearch` · `SearchTyped{len≥2}` | Type to find | Just start typing. You don't need to click the search field. | Try: type "meet". OK: Only matching items are left. |
| P3 | D · `PopupTabs` · `PopupTabChanged(Snippets)` | Snippets are one key away | Press ⇥ to switch between History and Snippets. | Try: press ⇥. OK: These are your Snippets. Press ⇥ to go back. |
| P4 | D · `PopupList` · `Picked{how: CopyOnly}` or `Picked` | Paste, or just copy | ⏎ pastes into the app you were in. {⌘}⏎ only copies it, so you can paste it yourself. | Try: press {⌘} ⏎. OK: Copied only (practice: nothing was copied). |

Variants: P1 as W3 when shortcuts are unavailable. In full-window mode, P1's body is "Your
shortcut opens the full window. You can change that in Settings → General." and the tour
skips P2 and P3 (`when` per step).

#### `history`: Use an item (practice, 4 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| H1 | D · `HistoryList` · `Selected` | Choose an item | Click an item, or move with ↑ ↓. Its details show on the right. | OK: That's the detail panel. |
| H2 | D · `DetailPaste` · `Picked{how: Use}` | Use it | Press ⏎, double-click, or click Paste. ClipCraft steps aside and pastes it into the app you were in. | OK: Done (practice: nothing was pasted). |
| H3 | D · `HistoryRow(3rd)` · `Picked` via ⌘1–9 | Quick numbers | The first nine items have numbers. {⌘} 1 to 9 uses one straight away. | Try: press {⌘} 3. OK: Item 3, used. |
| H4 | L · `StatusKeysButton` | Every key, on screen | Hold {⌘} on any screen to see the keys for its buttons. | |

#### `search`: Search and filters (practice, 4 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| S1 | D · `HistorySearch` · `SearchTyped{len≥2}` | Search | Type a few letters. The list keeps only what matches. | Try: press {⌘} F and type "order". OK: Found it. |
| S2 | L · `HistorySearch` | Letters in order work too | Smart search also finds "meeting" when you type "mtng". You can change how search works in Settings → General. | |
| S3 | D · `SidebarFilter(Pinned)`, `NarrowFilterButton` · `FilterChosen(_)` | Show one kind | Choose Pinned, Images or another kind to see only those items. | OK: Now you only see one kind. Choose All to see everything. |
| S4 | D · `HistorySearch` · search cleared | Clear it | Press Esc, or click ✕, to see everything again. | OK: Back to the whole list. |

#### `pins`: Pin what you reuse (practice, 3 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| N1 | D · `HistoryRow(sample)` · `Selected(sample)` | Pick something you reuse | Choose the meeting notes. | OK: Selected. |
| N2 | D · `DetailPin`, `RowPin(sample)` · `Pinned` | Pin it | Pinned items stay at the top, and Clear history can keep them. | Try: press {⌘} P, or click the pin. OK: Pinned. It moved to the top. |
| N3 | D · `SidebarFilter(Pinned)`, `NarrowFilterButton` · `FilterChosen(Pinned)` | All your pins | The Pinned list shows only pinned items. Press {⌘} P again to unpin. | OK: These are your pinned items. |

#### `temporary`: Passwords that clean up after themselves (practice, 4 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| T1 | L · `HistoryRow(sample card)` | Spotted and hidden | When you copy a card number, password or key, ClipCraft hides it and removes it after {} s. It's never saved to disk. Watch the sample password below: it removes itself in a moment. | |
| T2 | D · `DetailReveal` · `Revealed` | Peek at it | Show reveals it for a few seconds. | Try: press {⌘} I, or click Show. OK: It hides again by itself. |
| T3 | D · `DetailKeep` · `Kept` | Keep it after all | If it isn't secret, Keep makes it a normal item. | Try: press {⌘} T, or click Keep. OK: Kept. It won't remove itself now. |
| T4 | L · `SidebarSection(Privacy)` (Settings rail item) | You decide | Choose the time, what counts as sensitive, and whether ClipCraft tells you, in Settings → Privacy & secrets. | |

T1's `{}` is the person's `sensitive_ttl_secs`. If `sensitive_action` is Ignore or Keep, T1's
body follows `onboarding::privacy_line`'s wording for that action.

#### `secrets`: Keep secrets in your system's vault (practice, 5 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| K1 | D · `DetailSaveToSecrets`, `DetailMore` · `SecretSaved` | Save it under a name | Save to Secrets moves an item into your {vault}. Give it a name you'll recognise. | Try: press {⌘} S, then Save. OK: Saved. History now shows only its name. |
| K2 | D · `SidebarTab(Secrets)` · `TabOpened(Secrets)` | Your secrets | All your secrets are listed here, by name. | OK: Here they are. |
| K3 | D · `SecretShow` · `Revealed` | See it only when you ask | The value stays hidden until you press Show. It hides again by itself. | Try: press {⌘} I. OK: Shown for a moment. |
| K4 | D · `DetailPaste` (Secrets detail) · `Picked{kind: Secret}` | Paste it safely | A pasted secret never enters your history. | OK: Done (practice: nothing was pasted). |
| K5 | L · `SecretStoredIn` | One more thing | The first time you save or use a real secret, {os_prompt} | |

`{vault}`: "macOS Keychain" / "Windows Credential Manager" / "Secret Service" (the existing
"Stored in" helper). `{os_prompt}`:

- macOS: "macOS asks if ClipCraft may use your keychain. Choose Always Allow."
- Linux: "your system may ask you to unlock your keyring."
- Windows: "nothing else is needed." (K5 then reads "Your secrets are kept in Windows
  Credential Manager.")

Practice mode uses a memory vault, so the tour itself never triggers the prompt.

#### `snippets`: Snippets for text you type again and again (practice, 5 steps)

| # | Kind / anchor / wait | Title | Body | Try / OK |
|---|---|---|---|---|
| G1 | D · `SnippetsNewFolder` · `FolderCreated` | Make a folder | Folders keep snippets in order, and can hold sub-folders. Each folder can have its own shortcut, and its options can keep it away from AI tools. | Try: press ⇧ {⌘} N. OK: New folder made. |
| G2 | D · `SnippetsNew` · `SnippetCreated` | Add a snippet | Give it a title and type the text you reuse. | Try: press {⌘} N. OK: Saved. |
| G3 | D · `SnippetInsert` · `PlaceholderInserted` | Fill in the date for you | Insert {date}, {time} or {clipboard}. They're filled in each time you paste. | OK: It's filled in when you paste. |
| G4 | L · `SnippetShortcut` | Paste it by shortcut | Record a shortcut here to paste this snippet from any app. | |
| G5 | D · `StatusHotkey` · `PopupOpened(Snippets)` or `HotkeyPressed(Snippets)` | Snippets from anywhere | {snippets_hotkey} opens the pop-up on your Snippets. | Try: press {snippets_hotkey}. OK: Your snippets, ready to paste. |

G3's `{date}` etc. are literal braces in the text, not placeholders. The copy uses `{{date}}`
in the format string. G5 falls back like W3.

### 7.4 The other tours: steps and copy

| Tour | Kind | Steps (title — body; wait) |
|---|---|---|
| `delete` (practice, 4) | P | 1 Delete one — "Press {⌘} ⌫, or click the bin." (`Deleted`) · 2 Changed your mind? — "Press {⌘} Z to bring it back." (`Undone`; the toast is held, §6.5) · 3 Clear everything — "Clear history removes many items at once. You can keep pinned ones." (`Cleared`; anchor `ClearDialogKeepPinned` once the dialog is open; Show me opens the dialog) · 4 Clear on a schedule — "Settings → History & clearing can clear history when you quit, or every day or week." (L) |
| `detail` (practice, 5; rev 3) | P | 1 Everything about it — "See when you copied it, how often you used it, and where it came from. A link, a color, a date or a number also shows its parts, each with its own Copy." (L, `DetailMeta`) · 2 More actions — "More has Save to Secrets, Make temporary, Add to snippets, Show as code and more." (`MoreMenuOpened`) · 3 Paste it another way — "More also has Paste as, which changes a text on its way out. An item that kept its formatting can be pasted with it or as plain text." (L, `DetailMore`; added in revision 3) · 4 Show code as code — "Code gets colours and a Format button." (`ShownAsCode`, selects a code sample) · 5 Tidy it up — "Format lines it up neatly." (`Formatted`) |
| `pictures` (practice, 3) | P | 1 Pictures too — "Copied pictures show up with a preview. Where your system can read text, Copy text copies the words in a picture." (L, a picture row) · 2 Name it — "Give a picture a name to find it later." (`PictureRenamed`) · 3 Only pictures — "Choose Images to see just pictures." (`FilterChosen(Images)`) |
| `files` (practice, 3; rev 3) | P | 1 Files too — "Files you copy in your file manager show up as one item. ClipCraft keeps where they are, never what is in them." (L, the sample's row) · 2 Find them again — "Reveal shows them in your file manager, Copy path copies where they are, and Check files says which are still there." (L, `DetailFiles`) · 3 Only files — "Choose Files to see just the files you copied." (`FilterChosen(Files)`) |
| `privacy` (real, 5) | R | 1 Pause saving — "Turn this off and ClipCraft stops saving copies until you turn it on again." (`SavingToggled`, anchor `SavingSwitch`. OK: "Paused." Next step's setup offers Resume) · 2 Skip just one — "The {menu} menu has Ignore next copy, for one private copy." (L) · 3 Never from these apps — "List apps whose copies ClipCraft should ignore." (L, Settings → Exclusions) · 4 Rules for text — "A text rule says what happens to a text that matches it: never saved, hidden like a password, or kept from AI tools. Pick rules from the list or write your own." (L, Settings → Privacy & secrets → Text rules) · 5 Sharing your screen? — "Hide ClipCraft from screen sharing and recordings in Settings → Privacy & secrets." (L, Settings → Privacy & secrets → Screen sharing; the Linux copy adds "Not available on Linux."). Put-back list: none (Pause is shown and undone in step 1) |
| `ai-tools` (real, look, 5; rev 3) | L | 1 Off until you turn it on — "An AI tool, such as a chat assistant or a code editor, gets nothing from ClipCraft until you turn this on, pair the tool and choose what it may do." (`SettingsRow(AllowAiTools)`) · 2 Connect a tool — "Pick your AI app to see how to add ClipCraft to it. The first time it connects, it waits here for your answer." · 3 What no tool gets — "Secrets, hidden and temporary items, and text that looks like a password are never handed out. Text rules and a snippet folder's options can keep more away." · 4 You choose what each one may do — "Each paired tool has its own list: read snippets, save them, read your history, and more. Each one is Always, Never or for a while, and Remove ends its access at once." · 5 See what they asked for — "Every request is listed here: which tool, when, and how many items. Never the text of an item." Offered the first time Settings → AI tools opens. No Show me, nothing to put back |
| `appearance` (real, 4) | R | 1 Pick a theme — "Seven looks, including High contrast. The preview changes as you choose." (`ThemeChosen`) · 2 Pick an accent — "The accent colours buttons and selection. Some themes bring their own." (`AccentChosen`; skipped when the theme has its own accent) · 3 Your language — "English, Português, or match your system." (L) · 4 Bigger or calmer — "Interface size makes everything larger. Reduce motion keeps things still." (L). Put-back: theme, color_theme, accent, language, ui_scale, density, reduce_motion |
| `shortcuts` (real, 3) | R | 1 Hold to see keys — "Hold {⌘} on any screen. Every button shows its key." (`HintsShown`) · 2 Keep them on screen — "This button keeps the list of keys open." (`StripOpened`) · 3 Change any shortcut — "Click a shortcut, then press the keys you want." (L, `ShortcutField(History)`. Recording is allowed but not required). Put-back: the five `hotkey_*` |
| `popup-options` (real, 3) | R | 1 Where it opens — "At the pointer, under the {menu} icon, in the middle, or where you left it." (L) · 2 What it shows — "Turn the preview, search field, icons and footer on or off." (L) · 3 Pop-up or window — "Your shortcut can open the full window instead, in Settings → General." (L). Put-back: the `popup_*` fields and `open_mode` |
| `tray` (real, 3) | R | 1 Close it, it keeps going — "Close this window. ClipCraft keeps saving in the {menu}." (`WindowHidden`) · 2 Bring it back — "Click the ClipCraft icon in the {menu}, or press {hotkey}." (`WindowShown`; when the window shows, the card is waiting with OK "Welcome back.") · 3 Quit for real — "Choose Quit ClipCraft in the {menu} menu, or press {⌘} Q in this window." (L, never waits). No tray icon: step 2 says "press {hotkey}" only |
| `import-export` (real, look, 5; rev 3) | L | 1 Coming from another app? — "Import from another app… reads a file from another clipboard manager, shows what it will add, and replaces nothing." (`SettingsRow(ImportFromApp)`; added in revision 3) · 2 Bring snippets in — "Import a ClipCraft or Clipy snippets file from a folder's ··· menu." · 3 Take them with you — "Export saves your snippets to a file." · 4 Your history, as a file — "Settings → Backup & data → Export history saves it as a file." · 5 A copy before a reset — "Restore factory settings offers Save a backup first." |
| `backups` (real, look, 4; rev 3) | L | 1 A copy you keep — "Back up now saves your settings, your snippets and the text of your history to a file. The values of your secrets are never in it." · 2 Or let ClipCraft do it — "Automatic backups save one every day, week or month, and keep as many as you choose." · 3 Bring a backup back — "Restoring adds what a backup holds to what you have and removes nothing. You see what will happen first." · 4 How much room it takes — "Storage shows what your history, pictures and snippets take on this computer. Free up space… shows what would go before anything is removed." The tour presses none of them |
| `updates` (real, 2) | L | 1 New versions — "ClipCraft checks once a day and shows a dot here when there's one." (`SidebarSection(About)`) · 2 Your choice — "Turn the check off in Settings → About." |
| `health` (real, 3) | L | 1 Is everything working? — "This list checks saving, pasting, the {menu} icon, shortcuts, the vault and more." · 2 Fix it — "Each problem has a button that takes you to the fix." · 3 Copy support details — "Paste these in a bug report. They have no personal data." |
| `reset` (real, look, 3) | L | 1 Start over, a little or a lot — "Choose to reset settings only, or more." · 2 Keep a copy first — "Save a backup first lets you bring things back later." · 3 Everything means everything — "To erase everything, you type RESET. It can't be undone." The tour never opens the dialog |
| `start-fresh` (real, look, 4) | L | 1 Your history couldn't be read — "The file is damaged, locked, or from a newer ClipCraft. ClipCraft didn't change it." (`Banner`) · 2 What still works — "Everything works, but new copies are kept only until you quit." · 3 Start fresh — "Start fresh renames the old file and starts a new history with what you copied today. Nothing is deleted." (anchor: the banner's Start fresh…, never pressed by the tour) · 4 Getting it back — "To go back, rename the old file. The README explains how." |

| `types` (real, 3) | R | 1 What's saved — "Choose whether text, pictures and copied files are saved." (L, `SettingsRow(SaveText)`) · 2 Copies marked private — "Password managers mark some copies as confidential. Choose what ClipCraft does with them." (L; macOS only, other systems skip it) · 3 Spot code — "Turn this on, and text that looks like code gets colours and a Format button." (`SettingChanged(CodeAutoDetect)`, optional: Next also goes on). Put-back: `save_text`, `save_images`, `confidential`, `ignore_remote`, the four `code_*` fields |
| `order` (real, 2) | R | 1 What comes first — "Sort by last used, time copied, or most used." (`SettingChanged(SortBy)`, optional) · 2 Copying the same thing — "Copy something twice, and ClipCraft moves it to the top instead of saving it twice." (L). Put-back: `sort_by`, `save_duplicates`, `replace_duplicate`. The history limit is pointed at, never changed by the tour, because lowering it deletes items |
| `menu` (real, 3) | R | 1 The icon — "Show or hide the {menu} icon, and pick its look." (L) · 2 How much it shows — "Choose how many items show at the top, and how many per folder." (L) · 3 Snippets in the menu — "Show your snippet folders, above or below the history." (L). Turning the icon off isn't a step: without the icon, closing the window leaves no way back except the shortcut. Put-back: the `tray_*` fields, `group_size`, `title_length`, `show_numbers`, `numbers_from_zero`, `snippets_above_history` |

`{menu}` is "menu bar" on macOS and "tray" elsewhere (`theme::per_os`). The Portuguese for
§7.4 is written with the code (issue T9), following §7.1 and the existing table's
vocabulary: "fixar", "colar", "apenas copiar", "pop-up", "bandeja", "barra de menus".

---

## 8. State and persistence

### 8.1 Where it lives

Tour progress goes in `settings.json` as one new field of `Settings` (`store.rs`), so it is
saved by the existing JSON path, the "never write an unreadable file" rule, and the backup
(`backup_json` includes settings).

```rust
// store.rs, in Settings
/// Tours (docs/specs/tours.md §8). Read leniently, part by part: a part this build can't read
/// keeps its default (or, for one record, its raw value) and never fails the settings file.
#[serde(deserialize_with = "crate::tours::lenient_state")]
pub tours: crate::tours::ToursState,
```

```rust
// tours.rs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToursState {
    /// Welcome, contextual and "new" offers. The hub always works. Default: true.
    /// A bad value is read as true, not as `bool`'s default (`lenient_offers`).
    #[serde(deserialize_with = "lenient_offers")]
    pub offers: bool,
    /// The catalogue revision this install started at: Some(0) for a new install (every tour
    /// is new to them), Some(CATALOGUE_REV) for an install that existed before tours. None
    /// until `Store::load_from` sets it once.
    #[serde(deserialize_with = "lenient")]
    pub start_rev: Option<u32>,
    /// The highest revision whose new tours were already announced (the Help dot, §5.7).
    #[serde(deserialize_with = "lenient")]
    pub announced_rev: u32,
    /// Per tour, by its stable key ("welcome", "import-export", …). Each record is read on its
    /// own (`Slot`), so one record this build can't read never costs the others.
    #[serde(deserialize_with = "lenient")]
    pub records: std::collections::BTreeMap<String, Slot>,
}

/// One record as read: understood, or kept exactly as written and written back unchanged
/// (a record from a later build, such as a `state` this build doesn't know). The UI treats a
/// `Raw` record as NotStarted for display, but never overwrites it unless the person starts,
/// skips or finishes that tour here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]   // written untagged; read by its own Deserialize: Known only for an object
pub enum Slot {
    Known(TourRecord),
    Raw(serde_json::Value),
}

/// `deserialize_with` for each field: the field's value, or its default when it can't be read
/// (through `serde_json::Value`, so the error stays inside this field).
fn lenient<'de, D, T>(d: D) -> Result<T, D::Error>
where D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned + Default {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TourRecord {
    pub progress: Progress,
    /// The tour's `rev` when this record was last written (to show "Updated").
    pub rev: u32,
    /// When it last changed (seconds since 1970).
    pub at: u64,
    /// Contextual offers dismissed with Not now or × (§3.6). Two means no more offers.
    pub offers_ignored: u8,
    /// Contextual offers shown, answered or not (T6). The welcome tour is offered once more
    /// only while this is 0 (§3.8). Not written while 0.
    pub offers_shown: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Progress {
    #[default]
    NotStarted,
    /// Resume at this step key; an unknown key (the step was removed) resumes at step 1.
    InProgress { step: String },
    Done,
    Skipped,
}
```

In `settings.json`:

```json
"tours": {
  "offers": true,
  "start_rev": 0,
  "announced_rev": 1,
  "records": {
    "welcome": { "progress": { "state": "done" }, "rev": 1, "at": 1795552620, "offers_ignored": 0 },
    "popup":   { "progress": { "state": "in-progress", "step": "type-to-find" }, "rev": 1, "at": 1795552700, "offers_ignored": 0 },
    "secrets": { "progress": { "state": "not-started" }, "rev": 1, "at": 1795553000, "offers_ignored": 1 }
  }
}
```

**Loading must never break** (the project rule: no backward-compatibility shims until public,
but a settings change must not stop loading):

- The field is new and `Settings` is `#[serde(default)]`, so older files load with the default
  (`offers: true`, `start_rev: None`, nothing recorded).
- **Leniency is per part, not for the whole field.** If the whole `tours` field were read with
  one lenient call, a single record with a `state` from a later build would reset every record,
  and the next save would write that loss back. Instead it is read in layers:
  - **Each record:** `Slot` has its own `Deserialize`, so a record that isn't an object, or
    doesn't read as a `TourRecord`, is kept as `Slot::Raw(Value)` and saved again exactly as
    written. (A derived untagged read would also read a struct from a JSON array, field by
    field.) A record that does read keeps only the fields this build knows. The other
    records load normally.
  - **Each other field** (`offers`, `start_rev`, `announced_rev`, and `records` as a whole
    when it isn't even an object) uses `lenient`, so a bad value costs only that field.
    `offers` uses `lenient_offers`, so a bad value falls back to on, the field's default.
  - **The whole field:** `lenient_state` remains the outer net, for a `tours` that isn't an
    object at all (a string, a number, an array). It gives `ToursState::default()` for that
    field only, never `None` for the whole file.

  The precedent is `theme::lenient_color_theme`, for the same reason: a failed `Settings` parse
  would set `settings.json` aside as unreadable.
- `records` is keyed by string, so a record for a tour this build doesn't know is kept as
  written and ignored by the UI.
- No migration code and no `settings_rev` bump: there is nothing to convert.
- Tests (§9.2):
  - a 0.6.2 `settings.json` loads with default tours;
  - a file whose `tours` is a string, or a number, loads with every other setting intact;
  - a file with three records, one of them `{"progress": {"state": "from-the-future"}}`, loads
    the other two as `Known`, and after a save the third is in the file byte for byte (as JSON
    value).

**When it's written:** the record changes on start, leave, skip, done, and on offer ignores.
Each change calls `Store::touch()` on the **real** store (`real_store()`), never the practice
store, so progress survives leaving practice mode.

**Restore factory settings:**

- The "Settings" and "Settings and the history" levels keep `tours` (it is help progress, not a
  preference).
- "Everything" resets it, and then sets `start_rev = Some(0)` so tours are offered as on a new
  install.

The owner decided this on 2026-11-27 (§11, Q8).

### 8.2 Setting `start_rev` once

In `Store::load_from`, after settings are read:

```rust
if s.settings.tours.start_rev.is_none() {
    s.settings.tours.start_rev = Some(if s.first_run { 0 } else { crate::tours::CATALOGUE_REV });
    s.touch();
}
```

A new install (no `settings.json`) starts at 0, so every tour is new to them. An install that
existed before this feature starts at the current revision, so nothing old is offered as new.
They can still start any tour from the hub.

### 8.3 Upgrades: new tours, and old ones not replayed

- `tours::CATALOGUE_REV: u32` starts at 1. It is bumped when a release adds a tour or rewrites
  one, and that tour's `rev` is set to the new value. Plain copy fixes don't bump it.
- **A tour is New** for this person when `tour.rev > start_rev` and its record is
  `NotStarted`.
- **A tour is announced** (the Help dot, plus at most one "New" offer card for it on the screen
  it belongs to) when `tour.rev > announced_rev` and offers are on. Opening the hub sets
  `announced_rev = CATALOGUE_REV`.
- **Old tours are never replayed:**
  - A `Done` or `Skipped` record is never offered again, even if the tour was later rewritten
    (`tour.rev > record.rev`). The hub then shows an "Updated" badge beside Done, and Replay.
  - An `InProgress` record whose step no longer exists resumes at step 1.
- **The welcome tour** is offered only on a new install. A rewritten welcome is never pushed
  to existing users. It shows as Updated in the hub.
- **Removing a tour:** its key goes on the `RETIRED` list in `tours.rs` (§9.4). Its record stays
  in the file and is ignored. A key is never reused for a different tour.

As built (T7): the welcome tour shipped alone in 0.6.5 at revision 1, so the batch A tours
(`popup`, `history`, `search`, `pins`, `temporary`) are revision 2 and `CATALOGUE_REV` is 2.
Q12 still holds for people who used ClipCraft before tours: `PRE_TOURS_REV = 2` in `tours.rs`
marks every tour up to revision 2 as one that existed for them, and its offer card goes to new
installs only (`start_rev: 0`). So:

- a new install (`start_rev: 0`) sees all five as New and gets the `popup` and `temporary`
  offers;
- an install from before tours that ran 0.6.5 (`start_rev: 1`, the owner's own) sees them as
  New, with the Help dot once, and gets no offer card;
- an install from before tours that skips 0.6.5 starts at 2: nothing is New and nothing is
  offered.

A tour above `PRE_TOURS_REV` is offered to everyone, as in the example below. As built, T8 and
T9 ship in the same release as T7, so every tour but `welcome` is revision 2, and both
`CATALOGUE_REV` and `PRE_TOURS_REV` are 2 (pinned by the batch revision tests in
`tour_catalogue/tests/`).

**Revision 3 (0.15.0).** `CATALOGUE_REV` is 3 and `PRE_TOURS_REV` stays 2. Three tours are new
(`files`, `ai-tools`, `backups`), and two got a step and are revision 3 too: `import-export`
("Coming from another app?") and `detail` ("Paste it another way"). Everyone who had tours
sees these five as New or, when they had finished one, Updated, with the Help dot once; the
`files` and `ai-tools` cards go to everyone the first time their trigger holds, as the example
below describes. The other wording changes of that release (text rules, the temporary notice,
Copy text, copied files) are plain copy fixes and bump nothing. Pinned by
`revision_3_is_new_for_everyone_and_offered_by_its_triggers`.

Example (written before revision 3 existed): 0.8 adds a "Sync" tour with `rev: 3`, and `CATALOGUE_REV` becomes 3.
`PRE_TOURS_REV` stays 2.

- A person who installed at 0.7 (`start_rev: 0`) sees the Help dot once, and the Sync offer
  the first time they open Sync.
- A person who upgraded into tours at 0.6.5 or 0.7 (`start_rev: 1` or `2`) gets the same for
  Sync, and nothing for the 0.7 tours.
- A new 0.8 install (`start_rev: 0`) gets everything as new, including Sync.

---

## 9. Testing

Everything below runs in `cargo test --locked` with no window. Data stays in temporary folders
and the vault in memory, as every test does today.

### 9.1 Screenshot hooks

New hooks, read through `hooks::var` only (so the `hooks.rs` source scan passes), and listed in
`docs/dev/testing.md` (the same test fails on an unlisted variable):

| Variable | Effect |
|---|---|
| `CLIPCRAFT_OPEN_TOUR=<tour>[:<step>]` | Starts the tour (practice mode if it is a practice tour), runs every step's `setup` up to `<step>` (1-based number or step key; default 1), and shows that step waiting |
| `CLIPCRAFT_TOUR_PHASE=waiting\|done\|shown` | Shows the step in that phase (default `waiting`): `done` draws the success line, as if the event had come |
| `CLIPCRAFT_OPEN_TOUR=hub` | Opens Settings → Help |
| `CLIPCRAFT_OPEN_TOUR=offer:<tour>` | Shows that tour's offer card on its screen |
| `CLIPCRAFT_OPEN_TOUR=putback:<tour>` | Shows the last step with the settings put-back card, with two sample changes |
| `CLIPCRAFT_TOURS=<key>=done,<key>=skipped,<key>=<n>,<key>=new` | Seeds the hub's states (`<n>`: in progress at step n) |

`setup` functions are idempotent: they set the state a step needs (tab, selection, pop-up
open, filter) rather than replaying earlier actions. That way any step renders on its own, in a
`--screenshot` run as in a test. The pop-up steps use `open_popup` as `CLIPCRAFT_OPEN_POPUP`
does.

```bash
CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=light CLIPCRAFT_SIZE=1100x680 \
  CLIPCRAFT_OPEN_TOUR=pins:2 CLIPCRAFT_TOUR_PHASE=done \
  target/debug/clipcraft --screenshot "$TMPDIR/tour-pins-2-done.png"

CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_LANG=pt CLIPCRAFT_SIZE=760x480 \
  CLIPCRAFT_OPEN_TOUR=welcome:4 target/debug/clipcraft --screenshot "$TMPDIR/tour-welcome-4-pt.png"
```

`examples/` gets a small script-free helper (or a `docs/dev/testing.md` loop) that renders every
step of every tour in Light and Dark. The audit issue (T11) runs it in all six themes.

As built (T10): no `examples/` helper; docs/dev/testing.md has the loop, the table of every tour's
step keys, and the per-state notes. `offer:` covers the in-app offers too ("Show me how it
works" for `tray`, "What happened?" for `start-fresh`); for a tour with no offer of its own it
shows whatever offer the screen makes anyway. `putback:` takes only the six settings tours.
`start-fresh` opens only with `CLIPCRAFT_HISTORY=unreadable` or `newer`. The window size is
`CLIPCRAFT_SIZE` (there is no `CLIPCRAFT_WINDOW_SIZE`).

### 9.2 Unit tests: the state machine and placement (`tours.rs`)

The state machine is pure, so these tests need no egui:

- `look_steps_start_done_and_next_advances`
- `do_step_waits_for_its_event_and_ignores_others`: a `Pinned` doesn't complete a
  `SearchTyped` wait, and an event in `Done` changes nothing.
- `show_me_marks_shown_and_counts_as_finished_for_the_tour`
- `skip_step_moves_on_without_done`
- `back_reruns_setup_of_the_previous_step`
- `leave_saves_the_step_key_and_resume_starts_there`
- `resume_with_an_unknown_step_key_starts_at_one`
- `skip_tour_records_skipped`, `dont_show_again_records_skipped_and_turns_offers_off`
- `the_last_next_records_done_whatever_was_shown_or_skipped`
- `no_step_advances_without_input`: the run has no clock, so 10,000 frames of no input, or of
  events and conditions the step doesn't wait for, change nothing
  (the "no time pressure" guarantee, §6.5).
- **Offers:**
  - `offers_follow_the_rules`: off when `offers` is false, when the tour started, after two
    ignores, a second time in one session, while a dialog is open, and for `rev <= start_rev`.
- **Persistence:**
  - `start_rev_is_zero_for_new_installs_and_current_for_existing`: two `Store::load_from` temp
    folders, one empty and one with a 0.6.2 `settings.json`.
  - `new_and_announced_follow_the_revisions`: the 0.8 example in §8.3, as a table.
  - `a_tours_value_that_is_not_an_object_loads_as_default_and_keeps_every_other_setting`.
  - `one_unreadable_record_keeps_the_others_and_is_written_back_unchanged`.
  - `a_bad_offers_value_keeps_the_records`.
  - `a_0_6_2_settings_file_loads_with_default_tours`.
  - `records_for_unknown_tours_survive_a_save`.
- **Placement** (`place`):
  - `card_never_covers_its_anchor`: a property-style loop over a grid of anchor rects, card
    sizes and bounds (including 380 × 480 and 760 × 480).
  - `card_stays_inside_bounds`
  - `preferred_side_wins_when_it_fits`
  - `docks_opposite_the_anchor_when_no_side_fits`
  - `compact_when_docked_would_cover`
- **Dim:**
  - `tour_dim_keeps_tertiary_text_at_aa` (36 palettes), and the contrast checks in §6.4,
    added to `theme::tests::contrast`.

### 9.3 Tests of detection and data safety (headless `ShelfApp`)

These use `app::tests::test_app` and `theme::tests::a11y_check::context()`, like
`history_tab_order_is_reading_order`:

- **Every emitter fires.** For each `TourEvent`, a test does the action the real way (a
  synthetic key press or click through `RawInput`, or the action function the button calls)
  and asserts the event reached `ToursUi::events`:
  - ⌘P and the row pin give `Pinned`;
  - ⌘⌫ then ⌘Z give `Deleted`, `Undone`;
  - typing "or" in the search gives `SearchTyped{len: 2}`;
  - a simulated global shortcut id pushed into `HotkeysState::pending` gives `HotkeyPressed`
    and `PopupOpened`.
- `every_wait_has_an_emitter`: a source scan collects every `EventMatch` the catalogue uses
  and asserts a matching `observe(TourEvent::…)` call exists in non-test code.
- `every_step_can_be_completed`: for every Do step of every practice tour, start the tour at
  that step, perform the action, and assert `Phase::Done`. Then the same with Show me, asserting
  `Phase::Shown`. This is the "the tour still works" end-to-end check.
- **Data safety:**
  - `practice_mode_leaves_real_data_byte_for_byte`: a real `Store::load_from(tempdir)` with
    history, snippets and secrets (memory vault). Snapshot the files' bytes and the in-memory
    store. Run every practice tour start to end twice, once doing each step and once with Show
    me, including Clear everything, delete, new folder and Save to Secrets. Leave, and save the
    real store. Assert the files and the real store are unchanged. Separately, add a real copy
    mid-tour: it is in the real history afterwards, as expected.
  - `undo_never_crosses_the_swap`: delete a sample, leave the tour, press ⌘Z: the real store is
    unchanged and no toast says "Restored". Then delete a real item, start a tour, press ⌘Z:
    the practice store is unchanged and, after leaving, the real deletion stands.
  - `practice_ids_never_meet_real_ids`: a real store with ids 1…50, a practice store built from
    it, and three mirrored copies (one a re-copy with `replace_duplicate` on): the practice
    store's ids and the real ids are disjoint, the re-copy moves the existing practice item
    instead of adding one, and `mirrored` maps each to the right real id.
  - `every_switch_resets_item_state`: with a selection, a reveal, a search, an open Clear
    dialog, an Undo and a cached picture set before each switch, all are reset after
    `enter_practice` and after `leave_practice` (the table in §4.2).
  - `practice_items_expire_without_touching_the_clipboard`: a temporary sample with a short
    expiry is gone after `tour_logic` runs past it; the item the step points at stays; the
    practice store's `expired_hashes` and `clipboard_wipes` are empty after each call; the
    clipboard counter (below) stays 0.
  - `copy_seen_follows_last_copy`: drive the real store as the watcher does (`decide` then
    `add_text_marked`): a new text gives `CopySeen { saved: true }` and a mirror; a re-copy of an
    existing text (same id, new `created`) also gives `saved: true`; a copy while paused, from an
    excluded app, or matching an ignore pattern gives `saved: false` with the matching reason.
  - `settings_are_read_only_in_practice`: in practice mode, clicking the "Show the icon" switch
    and a shortcut field changes nothing in either store, and `hotkeys.apply` isn't called.
  - `practice_mode_never_writes_the_clipboard`: `ClipboardState` gets a test counter of
    writes and clears (`set_text`, `set_image` and `clear` all count). In practice mode it stays
    at 0 after every pick, and after Clear history with `clear_system_clipboard` on in the real
    settings. Outside practice mode it counts.
  - `quitting_mid_tour_saves_the_real_store`: start `delete`, delete a sample, call
    `before_quit`. The real `history.db` is unchanged, and `tours.records["delete"]` is
    `in-progress`.
  - `hotkeys_and_tray_use_the_real_store`: in practice mode, `HotkeysState::apply` registers
    the real folders' shortcuts (checked through the `wanted` list it builds, factored out to be
    testable).
  - `guarded_calls_stay_guarded`: a source scan, like `hooks.rs`'s. Each function in a
    `GUARDED` list (`pick`, `set_clipboard_text`, `set_clipboard_image` (new in T3, §4.3),
    `clear_history`'s clipboard branch, `factory_reset`,
    `ask_set_history_aside`, `import_snippets`, `export_snippets`, `export_history`, and the
    launch-at-login handler) must contain `practising()`. Any new `rfd::FileDialog::new()` or
    `set_clipboard_text(` call site outside them fails until it is guarded or listed.
- **The overlay:**
  - `card_buttons_work_over_a_modal`: open Clear history?, show a step, click Next; it
    advances.
  - `esc_leaves_the_tour_instead_of_hiding`: empty search with a tour running; Esc leaves the
    tour and the window isn't hidden.
  - `f6_moves_focus_into_the_card_and_back`
  - `card_is_named_and_live`: the AccessKit tree has the Dialog node "Tour: …, step n of m",
    named buttons, and the polite live region.
  - `sample_rows_say_sample`, and `history_rows_are_named_and_never_read_a_value` still pass in
    practice mode.

### 9.4 Keeping tours in sync with the UI

The UI will change. These tests make a broken tour fail CI instead of failing a user:

1. **`every_step_anchor_is_drawn`** (the main guard). For every tour, every step, at
   1100 × 680, 760 × 480 (rail) and, for pop-up steps, the pop-up with and without the preview,
   in English and Portuguese, at interface sizes 1.0 and 1.3:
   - start the tour at that step (`setup`) and run 3 frames;
   - at least one of the step's anchors is in the registry with a positive `visible` rect
     inside the window;
   - the card's rect is inside the window and doesn't intersect the anchor.

   A failure names the tour, step, size, language and the anchors tried. Steps with no anchor
   are listed in an `UNANCHORED` constant, so leaving one out is a decision, not an accident.
2. **`every_anchor_is_registered_somewhere`**: a source scan. Every `Anchor` variant appears in
   at least one `.tour_anchor(Anchor::Variant…)` call in non-test code, and in at least one
   step. A widget removed with its anchor call then fails here, and the step that used it fails
   test 1.
3. **`tour_keys_are_stable`**: the list of tour keys and step keys is pinned in the test. A
   rename fails with "renaming a key loses saved progress: add the old key to RETIRED and pick a
   new one, or keep the key." Adding a tour means adding its keys here, plus bumping
   `CATALOGUE_REV` (the test checks that the highest `rev` equals `CATALOGUE_REV`).
4. **Strings:** `i18n_check` covers the copy through `t` and `try_line` (§7.1), so a string
   without Portuguese, or a Portuguese entry left behind, fails as today.
5. **`every_flow_has_a_tour`**: the catalogue's `TourId::ALL` equals the §2 list. A new flow
   added to this spec without a tour, or a tour without a flow, fails. The list lives in the
   test, with a link to this section.
6. **Check pictures in review:** a PR that changes a screen with anchored widgets renders the
   affected steps before and after with `CLIPCRAFT_OPEN_TOUR` (CONTRIBUTING's UI-change rule
   already asks for before-and-after pictures).

---

## 10. Rollout: proposed issues

These items are now GitHub issues in the milestone "0.7 In-app tours", all labelled `backlog`:

- T1 → #153
- T2 → #154
- T3 → #155
- T4 → #156
- T5 → #157
- T6 → #158
- T7 → #159
- T8 → #160
- T9 → #161
- T10 → #162
- T11 → #163

Each fits the repo's conventions: English titles, the `onboarding`, `ux`, `a11y`, `i18n`,
`tests` labels, and an `effort:` label. Each issue's PR follows the agent brief: the build,
test and Windows check, before-and-after pictures, no new warnings. The scope and acceptance
below are what each issue copies.

**T1. Tours engine: catalogue types, state machine and settings schema** (`effort:M`,
`onboarding`, `tests`) → #153

- Scope:
  - `src/tours.rs` with `TourId`, `Tour`, `Step`, `Wait`, `Run::apply`, `ToursState`,
    `TourRecord`, `Progress`, `lenient_state`, `CATALOGUE_REV = 1`;
  - the `Settings.tours` field, and `start_rev` set in `Store::load_from`;
  - no UI.
- Acceptance:
  - every §9.2 state-machine and persistence test passes;
  - a 0.6.2 settings file and a "future" tours value both load with every other setting
    intact;
  - ARCHITECTURE's module map lists `tours.rs`.

**T2. Anchor registry, coach-mark overlay and placement** (`effort:L`, `ux`, `a11y`, `visual`) → #154

- Scope:
  - `src/tour_ui.rs` with `Anchor`, `TourAnchor` on `Response`, the per-frame registry, `place`,
    the dim, ring and card (§5.1–5.4), `tour_dim` in `theme.rs`;
  - `widgets::page_dots` moved from `onboarding.rs`;
  - `ToursUi` on `ShelfApp`, `tour_logic` and `tour_overlay` in `ui()`;
  - the keyboard model (§6.1) and AccessKit (§6.2);
  - the `CLIPCRAFT_OPEN_TOUR` / `CLIPCRAFT_TOUR_PHASE` hooks in `screenshot.rs` and
    `docs/dev/testing.md`;
  - one internal demo tour, test only, to exercise it.
- Acceptance:
  - the placement and contrast tests pass for all 36 palettes;
  - `card_buttons_work_over_a_modal`, `esc_leaves_the_tour_instead_of_hiding`,
    `f6_moves_focus_into_the_card_and_back` and `card_is_named_and_live` pass;
  - check pictures of `delete` step 3 (a ring inside Clear history?) and `detail` step 2 (the
    More menu open over a dimmed window) show the dialog and the menu undimmed;
  - check pictures in Light, Dark and High contrast at 1100 × 680, 760 × 480 and the pop-up,
    with Reduce motion on and off, are reviewed;
  - no cost when no tour runs (`register` returns early).

**T3. Practice mode: the memory-only store and its guards** (`effort:L`, `data-loss`,
`privacy`, `tests`) → #155

- Scope:
  - `enter_practice`, `leave_practice`, `real_store()`, and the real-store call sites (§4.2);
  - the guards and simulated pick (§4.3), the mirror of real copies (§4.4);
  - the banner, title, status text and Sample badge (§5.6);
  - `before_quit` leaving practice mode first.
- Acceptance:
  - every §9.3 data-safety test passes, including the byte-for-byte one and
    `guarded_calls_stay_guarded`;
  - a manual check on macOS with a throwaway `CLIPCRAFT_DATA_DIR`, written up in the PR: the
    tray menu lists real items during a tour, and folder shortcuts still work.

**T4. Welcome tour, and the welcome sheet's "Show me around"** (`effort:M`, `onboarding`) → #156

- Scope:
  - the `welcome` tour (§7.3) with its emitters (`CopySeen`, `HotkeyPressed`, `PopupOpened`,
    `Picked`, `Pinned`) and variants (paused, no shortcuts, full-window mode, macOS without
    paste permission);
  - the sheet's last-page footer (§3.2);
  - the "offered once more if unfinished" rule.
- Acceptance:
  - `every_step_anchor_is_drawn` and `every_step_can_be_completed` pass for `welcome`;
  - the existing welcome tests still pass (Enter never applies Clipy);
  - check pictures of each step in English and Portuguese;
  - a manual run on macOS with a fresh `CLIPCRAFT_DATA_DIR`, written up in the PR.

**T5. Help hub, status-bar Help button and F1 / ⌘?** (`effort:M`, `ux`, `keyboard`) → #157

- Scope:
  - `Section::Help` (§3.7) with the tour list, states, the offers switch, Reset tour progress
    and Other help;
  - "Show the welcome again" also here;
  - the status-bar Help button with its dot (§5.7);
  - the F1 / ⌘? key, added to `keys.rs` so it appears in the strip and in Settings →
    Shortcuts;
  - the `CLIPCRAFT_OPEN_TOUR=hub` and `CLIPCRAFT_TOURS` hooks.
- Acceptance:
  - the hub renders every state (pictures);
  - the tab order and screen-reader names test for the section passes;
  - `⌥⌘↑ ↓` walks 11 sections;
  - the narrow layout has no overlap (`narrow_screens_have_no_overlap` covers Help).

**T6. Contextual offers and the New / Updated logic** (`effort:M`, `onboarding`) → #158

- Scope:
  - the offer card and its triggers (§3.6), including "Show me how it works" in "ClipCraft is
    still running" and "What happened?" on the Start fresh banner;
  - `announced_rev`, the New and Updated badges (§8.3);
  - the `offer:` hook.
- Acceptance:
  - `offers_follow_the_rules` and `new_and_announced_follow_the_revisions` pass;
  - pictures of an offer on Snippets, Secrets and Appearance.

**T7. Tours batch A: popup, history, search, pins, temporary** (`effort:M`) → #159

- Scope: the five tours with full copy (§7.3), their anchors and emitters.
- Acceptance:
  - §9.4 tests 1–3 pass for them;
  - `every_step_can_be_completed` passes;
  - Portuguese entries are present;
  - pictures of each step.

**T8. Tours batch B: secrets, snippets, delete, detail, pictures** (`effort:L`) → #160

- Scope: as T7, plus the held Undo toast (§6.5) and the per-OS vault copy.
- Acceptance: as T7, plus the byte-for-byte safety test covers Save to Secrets, new folder and
  Clear everything.

**T9. Tours batch C: privacy, appearance, shortcuts, popup-options, tray, types, order, menu,
import-export,
updates, health, reset, start-fresh** (`effort:M`) → #161

- Scope:
  - the Real tours, the settings snapshot and put-back card (§4.5);
  - `start-fresh` shown only while stuck;
  - the Portuguese for §7.4.
- Acceptance:
  - put-back restores only each tour's own fields (unit test);
  - `start-fresh` renders with `CLIPCRAFT_HISTORY=unreadable` and is absent otherwise;
  - §9.4 passes for all tours, and `every_flow_has_a_tour` passes.

**T10. Docs: README, ARCHITECTURE, testing.md, CHANGELOG** (`effort:S`, `documentation`) → #162

- Scope:
  - README "Usage" gets a "Help and tours" paragraph;
  - ARCHITECTURE gets the two modules, `ToursUi` in "State and screens", and practice mode in
    "The secrets boundary" and "Threads and locking" (the swap; background threads keep the real
    `Arc`);
  - testing.md gets the hooks;
  - CHANGELOG gets an entry.
- Acceptance: the `hooks.rs` docs test passes, and the links resolve.

**T11. Audit: every step in six themes, both languages, three sizes** (`effort:M`, `visual`,
`a11y`) → #163

- Scope:
  - render every step with the hooks in all six themes, two accents, English and Portuguese, at
    1100 × 680, 760 × 480 and the pop-up;
  - review them, fix what's off, and list any remaining gaps at the end of this spec, in an
    "As built" section like slate.md §11.
- Acceptance: the review table is in the PR, and the "As built" section is added.

Order: T1 → T2 and T3 (in parallel) → T4 → T5 → T6 → T7 → T8 → T9 → T10 → T11. T4 can ship to
users only once T5 exists, since the welcome tour's last step points at the Help button.

---

## 11. Decisions

These began as open questions. The owner went through all twelve on 2026-11-27 and chose the
default this spec proposed for each one, so every answer below is final and the rest of the
spec follows it.

1. **Q1. Should the welcome tour start by itself?** **Decided (owner, 2026-11-27): no. The
   sheet's last page gets a primary "Show me around" button. "Start using ClipCraft" and Skip
   start no tour.**
2. **Q2. Practice mode simulates paste instead of writing the clipboard.** Real pasting would be
   more convincing, but it replaces what the person has on their clipboard, and the watcher
   would then save the sample to the real history. **Decided (owner, 2026-11-27): simulate,
   with the "nothing was pasted" toast.**
3. **Q3. Mirror real copies into practice mode?** It makes the welcome tour's copy step work,
   and shows the person's own text next to samples. **Decided (owner, 2026-11-27): yes,
   unbadged, discarded on leave (the real history keeps them as usual).**
4. **Q4. Where does the hub live?** **Decided (owner, 2026-11-27): a new Settings section,
   "Help" (before About), plus a status-bar Help button.** The rejected alternative was a fifth
   sidebar tab.
5. **Q5. Keys.** **Decided (owner, 2026-11-27): F1 everywhere and ⌘? on macOS for help; F6
   (plus ⌥⌘T on macOS) to move into the card.** ⌥⌘T stays.
6. **Q6. A "Tours…" item in the tray menu?** **Decided (owner, 2026-11-27): no.** The menu is
   already long, and the window has two ways in.
7. **Q7. Offer frequency.** **Decided (owner, 2026-11-27): at most one contextual offer per run
   of the app, and none for a tour after two Not nows.** As built (T6 review, owner's
   decision): a card that was shown and closed without an answer (its screen left, the app
   quit) counts the same as a Not now, so a tour shown twice without being started is never
   offered again, whether or not the person pressed anything (`TourRecord::offers_shown`).
   Start tour and Don't offer tours work as before.
8. **Q8. Does Restore factory settings reset tour progress?** **Decided (owner, 2026-11-27):
   "Settings" keeps it; "Everything" resets it and treats the install as new
   (`start_rev = 0`).**
9. **Q9. The dim.** **Decided (owner, 2026-11-27): a light, non-blocking dim, computed per
   theme so dimmed text still meets AA, and none in High contrast.** The rejected alternative
   was no dim at all (ring and card only).
10. **Q10. Settings tours may change real settings.** **Decided (owner, 2026-11-27): yes, with
    the put-back card at the end (§4.5).** The rejected alternative was to make them Look only.
11. **Q11. No analytics, so no data on which tours help.** **Decided (owner, 2026-11-27):
    accept that, in keeping with the privacy promise.** The hub's local Done and Skipped states
    are the only record, and they never leave the machine.
12. **Q12. Existing installs and the welcome tour.** People who used ClipCraft before tours
    existed (the owner's own install) get no offers for existing tours (`start_rev =
    CATALOGUE_REV`). **Decided (owner, 2026-11-27): yes, as specified. They find everything in
    the hub, with the Help dot shown once.**

## 12. As built: where the app differs from this spec

This section was written at T11 (#163), the audit of every step after T1 to T10 had merged.
Where it and sections 1 to 11 disagree, this section says what the app does.

**How the audit was done**

- **In the tests** (`every_<tour>_step_anchor_is_drawn`, one per tour, §9.4): every step of the
  24 tours, in English and Portuguese, at 1100 × 680 and 760 × 480, and in the pop-up with and
  without its preview (720 × 480, 380 × 480). Interface size 1.0 in all three phases
  (waiting, done, after Show me), 1.3 waiting. Each case checks that the card is inside the
  window and no wider than it was placed (so no text or button runs past its edge), that it
  covers neither its anchor (except docked and compact) nor a toast, that the anchor is in
  the window, that the ring with its stroke is whole, and that no "none of its anchors on
  screen" warning was printed. About 1,400 cases.
- **Contrast** is the two §6.4 tests in `theme::tests::contrast` over all 36 palettes (the
  dim keeps text at AA, the ring stands out at 3:1 dimmed and not); the card's own text and
  buttons are token pairs that `token_pairs_reach_aa_in_every_theme_and_accent` checks on
  `raised`. They needed no change.
- **By eye**, with the hooks: every step once in Dark, English, 1100 × 680; every step in
  Portuguese at 760 × 480; the pop-up's steps at 380 × 480 in both languages; six steps in
  each of the six themes (Light and Dark also with the Rose accent); and four steps beside an
  error toast at both sizes.

**What changed**

- **The ring stays inside the window.** Around an anchor at the window's edge (the status
  bar's Help, keyboard and shortcut buttons) the ring runs along the edge instead of losing
  1 to 3 points of its stroke off it.
- **The card is as wide as it was placed.** Its 1-point border was outside the width the
  content was laid out in, so every card was 2 points wider than its placement.
- **A "Try it" line's keycaps go to the next line** when they don't fit after the words, as
  in Portuguese "… ou pressione ⌥ ⌘ 3". A nested row doesn't wrap by itself, so the keys ran
  up to 34 points past the card's edge.
- **A step waits up to half a second for its anchor** (§5.2 said two frames). A Settings row
  lower on the page scrolls into view, and a list row is drawn only once the list has
  scrolled to it, which takes longer than two frames. The step's anchors now ask to be
  scrolled to on its first frame (not its second), and in its first half second the card waits
  for them, with no dim and no warning. After that the two-frame rule and the centred fallback
  apply as before, and the warning names only a step whose anchor really is missing.
- **The card keeps off the toasts.** When it would cover an error toast or "Deleted · Undo"
  (after Show me of `delete` step 3, for example), it is placed again above the toast. A
  toast the step points at is its anchor, kept clear as anchors are.
- **F1 (⌘? on a Mac) works in the pop-up.** §6.1 says "anywhere in the window", and the
  pop-up is the same window. Help is a screen of the full window, so F1 there turns the
  pop-up back into the window on Settings → Help, as ⌘, does for Settings. The pop-up's
  keys list shows it.

**Since then**

- **AI tools wait while a practice tour runs (0.13.0).** The window shows sample data with its
  own Undo, so nothing an AI tool asks for may reach the real data or the real clipboard out
  of sight: its snippet writes, imports, history deletions and clipboard tools are answered
  `busy` until the tour ends, and a question waiting when a tour starts counts as a no
  (`ConfirmQueue::held`, set on the real store in `practice.rs`; [dev/mcp.md](../dev/mcp.md)).
  Reads are not held.

**Gaps left**

- After Show me, four steps lose their anchor: `welcome` 3 and `popup` 1 open the pop-up (the
  status bar's shortcut is in the window behind it), `snippets` 5 opens the pop-up on
  Snippets, and `temporary` 3's Keep button goes once the item is kept. The card shows
  centred with the success line and Next (§5.2's fallback), and the warning line names the
  step. The tests list them (`GONE_ONCE_SHOWN`).
- The card can cover the practice banner's "Leave tour" (`search` steps 1 and 2 at
  1100 × 680, `temporary` 4 in Portuguese at 760 × 480). The banner is in the panels, not a
  toast, and the card's × does the same.
- In the 380-wide pop-up a docked card is compact and covers the list's first rows; the ring
  shows the list (§5.3).
- The pictures were taken on macOS only, so the Windows and Linux words (Ctrl for ⌘, "tray"
  for "menu bar") were checked by the tests, not by eye. Interface size 1.3 was checked in the
  tests only.
