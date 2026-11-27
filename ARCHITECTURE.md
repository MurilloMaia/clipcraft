# Architecture

This page is a map of ClipCraft for new contributors: what lives where, how a copy travels
from the clipboard to the screen and to disk, and where to start for common changes. It
describes the shape of the code, not every detail; the module comments (`//!` at the top of
each file) go deeper. If something here no longer matches the code, the code wins, and a fix
to this page is welcome.

ClipCraft is one binary crate (Rust 2024, MSRV 1.95) built on
[eframe/egui](https://github.com/emilk/egui) 0.37. There is no web view, no server and no
async runtime: one UI thread, a few plain background threads, and one shared `Store`.

## Bird's-eye view

```
          system clipboard                   global shortcuts, tray menu
                 │                                       │
                 ▼                                       ▼
  ┌──────────────────────────┐   Arc<Mutex<Store>>   ┌──────────────────────────────┐
  │ monitor.rs               │ ─────────────────────▶│ app.rs: ShelfApp (UI thread)  │
  │ "clipboard-watch" thread │      writes, then     │ frame loop, screens, pop-up   │
  │ polls every 500 ms       │   ctx.request_repaint │ reads the store every frame   │
  └──────────────────────────┘                       └──────────────────────────────┘
                 │                                       │
                 └── Store::save_in_background() ────────┘
                       (a snapshot, under the lock)
                                     │
                                     ▼
                     save.rs: "store-save" thread
                     writes with the store unlocked
                                     │
          ┌──────────────────────────┼───────────────────────────┐
          ▼                          ▼                           ▼
   history.db (SQLite, db.rs)   *.json, images/*.png      OS secure store (secrets.rs)
                                                          values of named secrets only
```

## Module map

All modules sit directly under `src/` (see `main.rs` for the list; `i18n_check.rs` is a test
module of `i18n`). There are no subfolders on purpose: the source scans in `hooks.rs` and
`i18n_check.rs` read `src/*.rs`, so a module in a subfolder would escape them.

**Start-up and the frame loop**

| Module | What it does |
| --- | --- |
| `main.rs` | Reads `--screenshot <file.png>` and `--hidden`, opens the screenshot-hook gate for `--screenshot` runs, builds the window and starts `ShelfApp`. |
| `hooks.rs` | The `CLIPCRAFT_*` screenshot hooks: `hooks::var` / `hooks::is_set` return nothing unless the run is a `--screenshot` run, and a test scans `src/` so no hook bypasses them (#129). |
| `app.rs` | `ShelfApp`, the `eframe::App`: the store and one state struct per screen (see "State and screens"), `ShelfApp::new`, the frame loop (`logic` and `ui`), and the glue several screens share: using an item (`pick`), deleting with "Undo", clearing the history, the keys that work on every screen, saving on quit. |
| `screenshot.rs` | `--screenshot` runs: the sample store, the `CLIPCRAFT_*` hooks that pick the screen, state, selection and dialog (read through `hooks.rs`), the demo toasts, and taking the picture (`CheckRun`). |
| `window.rs` | The window and the tray (`WindowState`): the smallest window size, hiding the window, "keep running" when it is closed, the title bar following the theme, the tray icon and its menu. |
| `hotkeys.rs` | Global shortcuts (`HotkeysState`): registering them from Settings, dropping them while a box records one, and acting on a press. |
| `shell.rs` | The app shell: sidebar (or the icon rail below 860 points), status bar, shortcut strip (`ShellState`). |
| `views.rs` | The undo toast, the Clear and set-aside dialogs (`Dialogs`), the picture cache (`Media`), the demo data used by `--screenshot` and tests, small drawing helpers. |

**Data**

| Module | What it does |
| --- | --- |
| `store.rs` | The data model (`Store`, `Clip`, `Folder`, `Settings`), adding and expiring items, the sensitive-text detector (`detect_sensitive`), loading (`Store::load_from`), taking a save's snapshot (`Store::begin_save`) and its result (`Store::finish_save`), and the vault calls made with the store unlocked (`read_secret_in`, `add_secret_in`, …). |
| `save.rs` | Writing a save with the store unlocked: the snapshot (`SaveJob`), the files on disk behind their own lock (`Disk`), the `store-save` thread (`Saver`) and `save_now` for the final save. |
| `sync.rs` | `LockExt::lock_or_recover`, the one way every `Mutex` is locked: it survives a thread that panicked while holding it. |
| `db.rs` | `HistoryDb`: the history in SQLite (`history.db`, WAL), one row per item, writing only rows that changed. |
| `secrets.rs` | `Vault`: secret values in the macOS Keychain, Windows Credential Manager or Linux Secret Service (via `keyring`), and the keyed fingerprints that recognise a secret copied again. |
| `undo.rs` | Keeps deleted items and snippets in memory for a few seconds so "Undo" can put them back exactly. |
| `importer.rs` | Clipy import (settings and exported snippets) and backups. |
| `search.rs` | Search modes (exact, fuzzy, pattern, mixed), match ranges for highlighting, and the searches in use (`Queries`). |
| `code.rs` | Language detection, syntax colours and the formatter for items shown as code. |
| `tours.rs` | In-app tours (docs/specs/tours.md), with no egui: the catalogue's types (`TourId`, `Tour`, `Step`, `Wait`, the `TourEvent`s a step waits for), the state machine (`Run::apply`), and tour progress in `settings.json` (`ToursState`, read leniently record by record; `CATALOGUE_REV`). A `Step` names its anchors, words, setup and Show me; nothing here draws. Practice mode and the tours themselves come later in the rollout. |
| `tour_ui.rs` | Tours on screen: the anchor registry (`Anchor`, `.tour_anchor(…)` on a widget, a per-frame map that costs one read when no tour runs), the card's placement (`place`, pure), the dim, the ring and the coach-mark card, its keys (F6, Tab, Esc) and AccessKit names, and `ToursUi`, the app's tour state. It also has the overlay's own demo tour (`CLIPCRAFT_OPEN_TOUR=demo`). |
| `tour_catalogue.rs` | The tours themselves: each tour's steps, anchors, waits, setup and Show me, and its words per system and state (docs/specs/tours.md §7). So far the welcome tour, which the welcome sheet's "Show me around" starts. |
| `tour_offer.rs` | Contextual tour offers (docs/specs/tours.md §3.6): which triggers hold each frame (a screen or section open, a temporary item or picture shown, the pop-up used), the offer card at the bottom right of the content and its answers, "Show me how it works" in "ClipCraft is still running", "What happened?" on the Start fresh banner, and the welcome tour offered once more. A tour is offered by naming its `offer_on` trigger; the rules are pure, in `tours.rs` (`may_offer`, `offer_now`). Answers go to the real store. |
| `help_ui.rs` | Settings → Help, the tours hub (docs/specs/tours.md §3.7): every tour by group with its state and Start / Resume / Replay, "Offer tours", "Reset tour progress…" and Other help; the status bar's Help dot; the `CLIPCRAFT_TOURS` hook. It reads and writes tour progress in the real store (`real_store()`), so it works in practice mode. |

**Screens**

| Module | What it does |
| --- | --- |
| `history_ui.rs` | The History screen (`HistoryState`): filters, the list (laid out only where it is in view), rows, search box, banners, empty states, its keys, and what its rows and detail panel do to an item. |
| `detail.rs` | The detail panel shared by History and the pop-up. |
| `popup.rs` | The quick pop-up (`PopupState`): the same window turned into a small borderless list. |
| `snippets_ui.rs`, `secrets_ui.rs` | The Snippets and Secrets screens and their dialogs (`SnippetsState`, `SecretsState`). |
| `settings_ui.rs`, `about_ui.rs` | The ten Settings sections (`SettingsState`); About includes the update check UI. |
| `onboarding.rs` | The welcome sheet, "ClipCraft is still running", and "Restore factory settings". |
| `app_picker.rs` | "Choose apps" for the Exclude list (scans installed apps on a short-lived thread). |
| `toast.rs` | Success, info and error messages at the bottom of the window, and the "Undo" after a deletion (`ToastState`). |

**Look and feel**

| Module | What it does |
| --- | --- |
| `theme.rs` | The Slate design tokens, six colour themes and six accents (`Pal`, `palette_for`), egui style (`apply_style`), motion, contrast helpers and the headless accessibility test helpers (`a11y_check`). |
| `widgets.rs` | One function per Slate component (buttons, chips, rows, inputs, switches, segmented controls...), plus the components gallery. |
| `icons.rs`, `app_icon.rs`, `fonts.rs` | Painter-drawn line icons, the window and tray icon (PNGs rendered from `assets/icons/*.svg`; `icon_render.rs` makes them, tests only), and the bundled Inter font (monospace stays egui's own). |
| `keys.rs`, `shortcuts.rs` | The list of keyboard shortcuts (strip and Settings page) and the list keys (`ListKeys`, `step`); the one place that records a new shortcut (`RecorderState`). |

**Languages**

| Module | What it does |
| --- | --- |
| `i18n.rs` | `t("…")`, `tf`, `tn`: English source text, swapped for the current language. |
| `i18n_pt.rs` | The Portuguese (Brazil) table. |
| `i18n_check.rs` | Test-only: scans the UI source so every visible English literal has a Portuguese entry, and every entry is still used. |

**Operating system**

| Module | What it does |
| --- | --- |
| `platform.rs` | Per-system calls: show and hide the window so focus returns to the previous app, which app is in front, clipboard marks (transient, confidential, remote), paste permission, launch at login, cursor and screen geometry. `#[cfg]` blocks for macOS, Windows and Linux. |
| `x11_front.rs` | Linux only: the active window from `_NET_ACTIVE_WINDOW`. |
| `tray.rs` | Menu-bar / system-tray icon and its menu. |
| `monitor.rs` | The clipboard watcher thread, and pressing the system paste shortcut after the window steps aside. |
| `update.rs` | The "is there a newer ClipCraft?" check. |

## The main data flow

1. **Watch.** `monitor::spawn` starts the `clipboard-watch` thread. Every 500 ms it reads the
   clipboard with `arboard` and hashes the content (`store::hash_text` / `hash_image`). If the
   hash differs from `Store::last_seen`, it is a new copy. Whatever is on the clipboard at
   start-up counts as already seen.
2. **Decide.** The watcher reads the clipboard's marks (`platform::clipboard_marks`) with the
   store unlocked, then, under the store lock, checks whether to skip the copy: saving paused,
   an excluded app in front (`platform::frontmost_app`), or a copy marked transient or from
   another device. It also records "Last copy" for the status bar.
3. **Add.** `Store::add_text_marked` applies the text rules (ignore patterns, a copy of a saved
   secret shows only its name, duplicates follow the duplicate settings) and runs `detect_sensitive`. Card
   numbers, passwords and API keys become temporary items with an expiry time.
   `Store::add_image` keeps the picture in memory, and the next save writes `images/<id>.png`.
   Either call marks the store dirty (`touch`), and the watcher calls `ctx.request_repaint()`.
4. **Expire.** Each loop also runs `Store::expire`, removes temporary items whose time is up,
   and then, with the store unlocked, clears the system clipboard if it still holds an expired
   secret. This runs on the watcher thread so it works while the window is hidden.
5. **Draw.** `ShelfApp` locks the store when it draws a screen and reads it directly. Each screen
   draws from its own module, with its state in its own struct (see "State and screens").
6. **Save.** The UI thread asks for a save every 2 seconds when the store is dirty, and the
   watcher on each pass, because a hidden window doesn't draw frames. Neither writes: see
   "Saving" below. `before_quit` saves on exit, and returns once it is written. A save syncs
   history rows to `history.db`, writes pictures, and writes the JSON files that changed. See
   "Errors" for a save that fails.

Pasting goes the other way. The UI writes the chosen item to the clipboard and sets
`Store::last_seen` to its hash (`ShelfApp::set_clipboard_text`), so the watcher doesn't
record it as a new copy. Then it hides the window if set to (`platform::hide`) and, if allowed, `monitor::paste_into_front_app` presses ⌘V / Ctrl+V 350 ms later.

## Threads and locking

| Thread | Started by | Touches the store |
| --- | --- | --- |
| UI (main) | eframe | Every frame, and for every user action. |
| `clipboard-watch` | `monitor::spawn` | Every 500 ms. |
| `store-save` | `save::Saver::spawn` | After writing a save, to record how it went. |
| `update-schedule`, `update-check` | `update::spawn_scheduler`, `update::check_now` | Before and after each check. |
| short-lived helpers | `paste_into_front_app`, `open_app_picker` | Never (the app picker shares its own `Arc<Mutex<Option<_>>>`). |

Global shortcut and tray events arrive on callbacks that only push an id into a small
`Arc<Mutex<Vec<_>>>` (`HotkeysState::pending`, `WindowState::pending_tray`) and request a
repaint. The UI thread handles them in its next frame.

The `Store` is shared as `Arc<Mutex<Store>>` (`std::sync::Mutex`). Locks are short and
scoped, and slow work happens with the store unlocked (#126):

- **Poisoning.** Every lock goes through `sync::LockExt::lock_or_recover` (never
  `.lock().unwrap()`; `clippy::unwrap_used` is on outside tests). If a thread panics while
  holding a lock, the next lock takes the data it left, clears the poison flag and logs it
  once, so the window, the watcher and the final save on quit carry on. The watcher also
  catches a panic in one pass and goes on with the next, and the save thread counts a panic
  while writing as a failed save (`SaveFailure::Panicked`) and tries again.
- **Disk.** No save writes under the store lock: see "Saving" below. Pictures are written
  and deleted by the save too, not when they are copied.
- **Keychain.** The vault (`secrets::Vault`) is cheap to clone. The app reads, writes and
  deletes secret values through `store::read_secret_in`, `use_secret_in`, `add_secret_in`,
  `change_secret_value_in` and `delete_secret_in`: under the lock they take what they need
  (the id, a copy of the vault), let go, ask the vault (which may wait on a password prompt),
  then lock again to record the result.
- **Clipboard.** The watcher reads and clears the system clipboard and reads its marks with the
  store unlocked; the UI writes the clipboard first and then locks to set `last_seen`.
- **Exports.** "Export history…", the snippets export and the backup build the file under the
  lock and write it after.

Still done with the store locked, on purpose: loading a picture that isn't in memory yet
(`Store::image`, the first time a thumbnail is drawn), and two rare actions the person starts
and waits for: "Set the old history aside…" (it holds the disk lock too, so no save runs
while files move) and a factory reset's new fingerprint key.

**Lock order.** A thread may hold several locks only in this order, and never takes an
earlier one while holding a later one:

1. the store (`Arc<Mutex<Store>>`);
2. the disk (`save::Disk`, inside the store as `Store::disk`);
3. the save thread's slot (`Saver`), and the memory-only vault's map (tests and check
   pictures).

The save thread holds the disk lock while writing and takes the store lock only after
letting it go. `update::finish` takes the store lock and the update-state lock one after
the other, never nested. The other locks (the pending shortcut and tray ids, the update state, the app picker, the
shortcut recorder, the X11 connection, the time-zone cache) are leaves like those in 3: one
may be taken while the store is locked, but nothing else is locked while one is held.

### Saving

A save has three steps (`save.rs`):

1. **Snapshot**, under the store lock: `Store::begin_save` clones what goes to disk (the
   history without its temporary items, the snippets, settings and secret names, the pictures
   still to write or delete, a fingerprint key still to write) and numbers it. For 10,000
   items this takes well under a millisecond; the store counts as saved (`dirty` is false)
   from here, and a change meanwhile marks it dirty again.
2. **Write**, with the store unlocked: `SaveJob::run` takes the disk lock and writes:
   pictures, then `history.db`, then each JSON file whose content changed since its last
   successful write (a hash per file), then the key.
3. **Result**, under the store lock: `Store::finish_save` records failures (`save_error`,
   `dirty` again, the retry time) and which pictures are on disk now.

`Store::save_in_background` (the UI tick and the watcher) takes the snapshot and hands it
to the `store-save` thread, which keeps only the newest one waiting. `save::save_now` runs all
three steps on the calling thread: `before_quit` uses it, so the final save is on disk
before the app exits, after any save the thread is writing. If its snapshot is skipped
because a newer one had the disk first, it takes a fresh one and writes again, since that
newer write may have failed: it returns Ok only when its own write worked. `Store::save`
does the same steps once, with the store already borrowed (tests).

**Order.** Save numbers only grow, and the disk remembers the newest one it wrote. A job that
isn't newer is skipped (`superseded`): a newer snapshot has everything an older one had, so a
newer state is never overwritten by an older one, whichever thread runs it. A factory reset
skips every save taken before it (`Store::drop_pending_saves`), and so does "Set the old
history aside…", so no older snapshot lands in the new `history.db`. A result older than one
already recorded still says which pictures and key are on disk, but not whether saving works,
so an old failure can't show the error toast after a newer save worked. The save thread
survives a panic while writing and while recording a result.

## State and screens

`ShelfApp` (`app.rs`) owns the store and one plain struct per screen or concern: 20 fields,
where it had 78 before #125. Each struct is defined in the module that draws it, has `Default`
for its starting values (but `CheckRun`, which `ShelfApp::new` fills from the hooks), and keeps
only what that screen remembers between frames; the data itself stays in the `Store`.

| Field | Struct (module) | Holds |
| --- | --- | --- |
| `store`, `tab`, `screenshot`, `last_save`, `updates` | (`app.rs`) | The shared store, the screen shown, the check-picture path (every screen asks whether this is a `--screenshot` run), the save tick, the update check. |
| `history` | `HistoryState` (`history_ui.rs`) | Search text, filter, selection, the ids in view, hidden items shown for now, the copy flash. |
| `snippets` | `SnippetsState` (`snippets_ui.rs`) | Folder and snippet chosen, "all folders", search text, the delete confirmations. |
| `secrets` | `SecretsState` (`secrets_ui.rs`) | Selection, names by id, search text, the value shown and since when, the open dialog. |
| `settings` | `SettingsState` (`settings_ui.rs`) | The section shown, texts being typed, the app picker, About's disk size. |
| `popup` | `PopupState` (`popup.rs`) | The pop-up while open, the window's place before it, the folder to open on. |
| `toasts` | `ToastState` (`toast.rs`) | The message showing, the "Undo" offered, the start-up and save-error notes said once. |
| `dialogs` | `Dialogs` (`views.rs`) | Clear history, set aside, welcome, factory reset, "still running". |
| `shell` | `ShellState` (`shell.rs`) | The sidebar's width and form, the shortcut strip, where toasts centre, "scroll the selection into view". |
| `media` | `Media` (`views.rs`) | Pictures and app icons handed to egui. |
| `queries` | `Queries` (`search.rs`) | The search mode and the compiled searches. |
| `clipboard` | `ClipboardState` (`app.rs`) | The system clipboard and the paste permission. |
| `hotkeys` | `HotkeysState` (`hotkeys.rs`) | The system's shortcut manager, what is registered, presses not handled yet. |
| `recorder` | `RecorderState` (`shortcuts.rs`) | Which shortcut box is recording, what it caught. |
| `window` | `WindowState` (`window.rs`) | The tray icon, quitting, the minimum size and theme last sent. |
| `shot` | `CheckRun` (`screenshot.rs`) | A `--screenshot` run's frame count and the hooks it keeps applying. |

The pattern is plain egui with Rust's field borrows, no framework:

- **A method that needs one state is on that state.** `HistoryState::search_box(ui, width)`,
  `ToastState::error(ctx, msg, detail)`, `HotkeysState::apply(store)`,
  `Media::texture(ctx, store, id)`, `RecorderState::record_field(...)`. It is called as
  `self.toasts.error(...)`; it can't touch another screen's state, and it can be tested with
  that struct alone. What it needs besides its state (the store, `egui::Context`) is passed in:
  since struct fields are separate places, `self.media.texture(ctx, &self.store, id)` borrows
  `media` mutably and `store` shared at once.
- **A screen's draw function is `impl ShelfApp` in the screen's module** (`history_tab`,
  `snippets_tab`, `secrets_tab`, `settings_tab`, `popup_ui`, ...). Drawing a screen reads the
  store and its own state, and also shows toasts, uses the clipboard and calls `pick`, which
  uses an item the same way on every screen. Handing those over as one context struct would
  repeat `ShelfApp` under another name, so these functions keep `&mut ShelfApp` and name the
  state they touch on each line (`self.history.selected`, `self.toasts`), which is what a
  reviewer greps for.
- **`app.rs` keeps the glue:** starting up, the frame loop, and what several screens do the
  same way (using an item, deleting with "Undo", clearing the history, masking shown values,
  the keys that work on every screen, saving on quit).
- **New state goes into its screen's struct** (with its starting value in `Default`), not onto
  `ShelfApp`.

## Persistence and the data files

The data folder is `Store::default_dir()`: `CLIPCRAFT_DATA_DIR` if set, otherwise
`ClipCraft` in the system data directory (`dirs::data_dir`). The README lists the
[files and folders](README.md#data-and-configuration).

- **`history.db`.** The history in SQLite (`rusqlite` with bundled SQLite, WAL journal). Each
  item is a row with a `rank` for its place in the list. `HistoryDb::sync` remembers a hash of
  each row as last written, so a new copy writes one row instead of the whole history. An older
  `history.json` is moved into an empty database once and kept as `history.json.migrated`.
  A `history.db` that is there but can't be opened (no permission, not a database, locked), or
  can't be read to the end (`HistoryDb::load` fails on any bad row: an SQLite error, a value of
  the wrong type, JSON that isn't an item, a row keyed by another id than its item's), is
  listed in `Store::unreadable` like the JSON files below. No database is opened (`Store::has_history_db` is false): the
  session keeps its history in memory, nothing is written to the file, and no `history.json`
  is written in its place (a save never writes one). The file isn't renamed either, so
  it is used again as soon as it reads, with nothing lost (#135). A `history.db` that isn't
  there is made new. The next id is always above every stored id, and above every picture in
  `images/` (named by id), so a new item can't take a stored row's id or write over a picture
  of a history that couldn't be read.
- **Never changing a file that fails to open.** `HistoryDb::open` first looks at a file that is
  there with a read-only connection (`SQLITE_OPEN_READ_ONLY`): one that can't be read, or that
  a newer ClipCraft saved, is refused before any connection could write. If a non-empty `-wal`
  was left beside it (a crash), the read-write connection is set to
  `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` until the history has been read to the end (`load`) or is
  written (`sync`): by default SQLite folds the log into the file as the last connection
  closes, which would change a file that then fails to load. Tests check both files byte for
  byte, and one fails if the read-only look is removed (a read-write connection deletes an
  empty `-wal` as it closes) (#137). SQLite's `-shm` index holds no data and is rebuilt by any open.
- **The way out: "Start fresh…" (#137).** While `history.db` is unreadable or newer
  (`Store::history_can_be_set_aside`, and never otherwise), History shows a Danger banner
  with "Start fresh…" and Settings → Advanced a "History file" group. Both open a confirm
  (Cancel is the default) that names the new file. `Store::set_history_aside` drops any
  connection, renames `history.db` with its `-wal` and `-shm` to
  `history.db.unreadable-<secs>` (with the same endings; refused if any of those names is
  taken, and the renames done are undone if one fails, so a log never stays beside a new
  database), makes a new database and writes the session's items into it. Nothing is deleted.
  The README's "If your history can't be read" gives the same steps by hand.
- **Schema versions (`db::MIGRATIONS`).** The schema version is SQLite's `PRAGMA user_version`
  (in the file header, so it can be read before any table exists, and set inside the same
  transaction as a schema change). `MIGRATIONS` is an ordered list of `(version, fn)`:
  1 creates the tables (`clips` with `rank`, its index, `meta`), 2 rehashes the rows (#127).
  `HistoryDb::open` runs each step above the file's version once, in order, all in one
  transaction that also sets `user_version`. That transaction commits only once every row
  then reads as `load` reads it (`read_rows`: decodes as `Clip`, key equals the item's id). So
  a failed step, or rows that wouldn't load after the steps, roll everything back and leave
  the file as it was (the open then fails, and the file is treated as unreadable). A test
  opens a 0.6.0 file with a row step 2 accepts but `load` rejects, with and without a leftover
  `-wal`, and checks both files and `user_version` stay the same (#137). The WAL journal mode
  is set only after that, as it can't change inside a transaction (a test opens a file in
  SQLite's rollback-journal mode with a failing step and checks it is left byte for byte, and
  another that the versions are exactly 1..=N). A step reads rows as they were when it
  shipped, never through today's types: step 2 decodes them as `frozen_v2::Row` (the fields
  0.6.0 required), rewrites only `hash` and keeps every other field as written, so a later
  change to `Clip` can't break upgrading a 0.6.0 database (a test pins 0.6.0 rows). A 0.6.x file has
  `user_version` 0: it counts as version 2 if `meta.hash_scheme` is 2 (written after #134),
  else 1, and gets only the missing steps. A file with a version above the last migration was
  saved by a newer ClipCraft: `OpenError::Newer`, never migrated down nor written; the session
  keeps history in memory and the start-up toast says so (`Store::newer_history`). **To add a
  migration:** write `fn(&Transaction) -> rusqlite::Result<()>`, append it to `MIGRATIONS`
  with the next number (never edit or renumber a step that shipped), read rows through a type
  frozen inside the step (not `Clip`), and add its database to the tests in `db.rs` (built
  with raw SQL at the version before). There are no down migrations.
- **Saved hashes (#127).** Each item's `Clip.hash` (used to find a copy already in the history)
  is saved with it. It uses a fixed algorithm, `store::HASH_SCHEME` 2: SipHash-1-3 with zero
  keys from the `siphasher` crate, over a byte layout spelled out in `store.rs`. This is the
  algorithm 0.6.0's `DefaultHasher` used, so the values 0.6.0 saved stay the same; but
  `DefaultHasher` may change in a later Rust release, and this crate won't. In the database
  this is schema version 2 (migration `rehash_rows`); `history.json` has a `hash_scheme`
  field. Either way, an older scheme gets the hash of every text and secret item made again,
  and the rows that changed rewritten. A picture keeps its saved hash,
  since its pixels aren't loaded. The table layout itself didn't change. Tests pin the hash
  values, and load a data folder written in the 0.6.0 format.
- **`snippets.json`, `settings.json`, `secrets.json`.** Pretty JSON, written to a `.tmp` file
  and then renamed over the old one. A file that is present but can't be parsed is kept aside
  as `<name>.unreadable-<time>`, so it isn't replaced by defaults on the next save. A file that
  is present but can't be read at all (no permission, an I/O error: anything but NotFound) is
  listed in `Store::unreadable`. That session uses the defaults in its place and a save
  never writes it. An error toast says so once, on the first frame drawn
  (`app::unreadable_note`, worded then, in the window's language). For these files it says
  changes aren't saved until ClipCraft restarts (only permissions or the disk make them
  unreadable); for `history.db`, which a restart doesn't fix, it points to "Start fresh…". While `secrets.json` is unreadable, no secret can be added,
  because a new id could be one the vault already uses.
- **`Settings`.** Fields use `#[serde(default)]`, so older files still load and older builds can
  read newer files. Tests in `store.rs` and `settings_ui.rs` load settings files from earlier
  versions. A field whose value a later version may change shape reads leniently
  (`theme::lenient_color_theme`, `tours::lenient_state`), so one value this build can't read
  costs only that field, never the whole file. In `tours`, a single tour's record this build
  can't read is kept as written and saved back unchanged.
- **Never written:** temporary (sensitive) items, and secret values.

## Errors

Fallible functions return a typed error, one `thiserror` enum per area, never a `String`:
`store::SecretError` (with `secrets::VaultError` inside for the OS store),
`store::SetAsideError`, `store::SaveError` (a list of `store::SaveFailure`),
`db::OpenError`, `importer::ImportError`, `code::FormatError`,
`platform::LaunchAtLoginError` and `tray::TrayError`. Plain I/O and JSON writes return
`std::io::Result`. No `anyhow`. Each error's `Display` is the system's or the parser's own
words. The UI never shows it alone: the toast's first line is a plain, translated sentence
chosen where the call is made, and `e.to_string()` goes on the second line (`toast_error`'s
`detail`). The UI decides by variant, never by matching text.

**A write that fails is never dropped (#128).**

- **A save** (see "Saving"). A failure in one write doesn't stop the others: pictures still
  to be written, `history.db`, the JSON files that changed, and a fingerprint key still to be
  written. `save::write_atomic` writes to `<name>.tmp`, calls `sync_all`, then renames over
  the file, so a power cut leaves the old file or the new one. A JSON file that failed is
  written again by the next save, changed or not.
  `HistoryDb::sync` updates what it knows to be on disk only after the commit, so a failed
  sync is written again in full by the next one.
- **On failure** the store stays `dirty`, `Store::save_error` keeps the system's words, and
  `Store::save_due` waits `SAVE_RETRY_SECS` before the next try (the UI tick and the watcher
  both use it). `ShelfApp::note_save_error` shows one error toast per run of failures
  ("Couldn't save your changes. ClipCraft will keep trying."). A save that works clears it.
- **Pictures** go through `Store::put_image`, whether copied, made into a snippet, restored by
  Undo or imported: kept in memory, and written by the next save. A picture whose file can't
  be written stays in memory and in `image_ops`, and the save after tries again. A deleted
  picture's file is removed by the next save the same way.
- **The fingerprint key.** If a new key can't be written (`secrets::KeyOrigin::Unsaved`), it
  works like `SessionOnly`: no fingerprint made with it is saved. The next save tries again
  (`secrets::save_fingerprint_key`), but never over a key file that holds a key by then or
  can't be read. A file that already holds exactly this key counts as written (an older save
  wrote it, and its result may be recorded after a newer one's).
- **Exports.** "Export history…", the snippets export and the backup show an error toast when
  the file can't be written. "Restore factory settings" says when the vault won't delete a
  secret, or "start at login" can't be turned off.
- The don't-write rules still hold: a file in `Store::unreadable` is never written, whether
  on the first try or a retry.

## The secrets boundary

A named secret is split in two:

- **The value** goes only to the OS secure store, through `secrets::Vault::System` (the
  `keyring` crate, service name `ClipCraft`, one entry per secret id). It is read only when you
  copy or reveal that secret.
- **The metadata** (`SecretMeta`: id, name, dates, use count and a fingerprint) is stored in
  `secrets.json`. The fingerprint is a hash keyed with the random `fingerprint.key`, created
  with owner-only permissions, so the history can recognise a copy of a secret and show 🔒 and
  its name. Opening the app never touches the Keychain.
- **The fingerprint (#127)** is HMAC-SHA256 (the `hmac` and `sha2` crates) keyed with the 128
  bits of `fingerprint.key`, cut to 128 bits and stored as `fp_mac: "v2:<hex>"`. The `v2:`
  prefix records the scheme. A new key comes from the system's random source (`getrandom`),
  and only when there is no key file or it doesn't hold a key. An existing key is kept, in the
  same file format, so 0.6.0 can still read it. A key file that is there but can't be read is
  never replaced: that session uses a key of its own (`secrets::KeyOrigin::SessionOnly`),
  keeps the saved fingerprints, saves none made with that key, and lists `fingerprint.key` in
  `Store::unreadable` for the start-up toast. A new key that can't be written is handled the
  same way until a later save writes it (`KeyOrigin::Unsaved`, see "Errors"). 0.6.0 stored a `DefaultHasher` fingerprint in `fp`. That can't be
  made again without the value, which lives only in the vault. So `fp` stays, and still
  matches through `secrets::legacy_fingerprint` (the same bytes, hashed with `siphasher`),
  until the value is at hand. That happens when the secret is used or revealed
  (`Store::read_secret`) or when a plain copy matches it. Then `fp_mac` is stored and `fp` is
  dropped.

`Vault::Memory` keeps values in memory instead. `--screenshot` runs and tests use it, so they
never read or write the real Keychain. Copying a secret (`ShelfApp::use_secret`) never adds it
to the history, and, when "clear the clipboard" is on, schedules a wipe
(`Store::clipboard_wipes`) that the watcher carries out after the temporary time.

## The update check

`update.rs` (#74). If Settings → Privacy & secrets → "Check for updates automatically" is on, `update-schedule` wakes up regularly after
a start-up delay and checks once a day (`update::due`). "Check for updates" in About or the tray
starts one check right away. A check is one HTTPS GET with `ureq` (native TLS on macOS and
Windows, rustls on Linux) to this repository's GitHub Releases API. It has a 10 s timeout and
sends no personal data. The User-Agent is only the app name, version and system. A 404 means
"nothing published yet". Other failures show only after a check you asked for, and never as a
pop-up. Only this repository's release pages can be opened (`update::is_release_page`).
`--screenshot` runs never check; `CLIPCRAFT_UPDATE=…` fakes each state instead. Downloading and
installing is planned in #75.

## Languages (i18n)

The source text is English. Any visible string goes through `t("…")` (or `tf` with arguments,
`tn` for counts), which looks it up in `i18n_pt::PT` for Portuguese and falls back to English.
The app's own widgets call `t` for you. "Match system" reads the OS language with
`sys-locale`. The current language is a global atomic; in tests it is thread-local, so parallel
tests don't affect each other. `i18n_check.rs` fails the build's tests if a visible English
literal has no Portuguese entry, or if an entry is no longer used. Details:
[CONTRIBUTING.md](CONTRIBUTING.md#translations-every-visible-string-needs-portuguese).

## Theme and design system

The interface is the "Slate" design. [docs/specs/slate.md](docs/specs/slate.md) is the
implementation spec: tokens, components, and the settings migration. The frames and contrast
tables are in [docs/wireframes/](docs/wireframes/README.md).

- `theme.rs` holds the tokens. Screens get colours by role from `Pal` (`window`,
  `text_primary`, `accent_fill`, …) and never hard-code them. `palette_for` builds the palette
  for the chosen theme and accent; `apply_style` sets egui's own style.
- `docs/wireframes/tools/tokens.py` is the source of the colour values. The test
  `rust_tokens_equal_tokens_py` keeps `theme.rs` equal to it.
- `widgets.rs` has one function per component. `CLIPCRAFT_GALLERY=1` draws every component in
  every state.

## Testing strategy

`cargo test --locked` runs everything. There are no dev-dependencies and no `tests/` folder:
tests are `#[cfg(test)]` modules next to the code. (`examples/` holds two developer tools,
not tests.)

- **Unit tests** for the store (adding, expiring, duplicates, loading broken or old files,
  migration to SQLite), search, the sensitive-text detector, shortcuts, the update logic and
  more. Every test that touches disk uses its own temporary folder (`Store::load_from(dir)`)
  and never the real data folder or Keychain.
- **Headless egui tests.** `theme::a11y_check::context()` creates an `egui::Context` with
  AccessKit on. Tests run frames of a single widget or of the whole `ShelfApp` (the `test_app`
  helper in `app.rs`, on the demo data) without a window or GPU, then check the AccessKit tree.
  They cover screen-reader names, tab order, the focus ring, rows that never read a value
  aloud, and no overlap on narrow windows, at every interface size and in both languages.
- **Contrast and parity tests.** Every text and control colour pair meets WCAG AA in all six
  themes (`theme::contrast_tests`, `widgets::component_colours_reach_contrast`). The Rust
  tokens match `tokens.py`. Every visible string has a translation (`i18n_check`). Settings
  files from older versions still load.
- **Screenshot hooks.** `--screenshot <file.png>` draws any screen, dialog or state from demo
  data into a PNG and exits. It never takes focus, never touches real data and never starts
  the watcher, shortcuts or update check. The `CLIPCRAFT_*` variables that choose the screen
  are listed in [docs/testing.md](docs/testing.md). Use it to compare a UI change before and
  after. Every hook is read through `hooks::var` / `hooks::is_set` (`hooks.rs`), which return
  nothing unless `main` opened the gate for a `--screenshot` run. Outside such a run the hooks
  do nothing (#129). The test
  `hooks::tests::every_clipcraft_variable_is_an_option_or_behind_the_screenshot_gate` scans
  `src/`. It fails on any direct read of a `CLIPCRAFT_*` variable that isn't a real option
  (`hooks::OPTIONS`, only `CLIPCRAFT_DATA_DIR`). It also fails on any variable not listed in
  docs/testing.md.
- **CI** ([.github/workflows/ci.yml](.github/workflows/ci.yml)) runs rustfmt, clippy with
  `-D warnings`, build and tests on macOS, Windows and Linux, `cargo deny`, and an MSRV
  check. A real-X11 test runs under Xvfb. The packaging workflow starts each installer once
  with `--screenshot`.

## Where to start

| You want to… | Look at |
| --- | --- |
| Add a setting | The `Settings` struct in `store.rs` (with `#[serde(default)]`), its row in the matching section of `settings_ui.rs`, a Portuguese entry in `i18n_pt.rs`, and a load test for older files. |
| Change what gets saved from the clipboard | `monitor.rs` (when) and `Store::add_text_marked` / `add_image` in `store.rs` (what). |
| Change sensitive-text detection | `store::detect_sensitive` and its tests. |
| Change how something looks | The token in `theme.rs` (and `tokens.py`), or the component in `widgets.rs`. Then render before and after with `--screenshot`. |
| Add or change visible text | Write it in English inside `t("…")` or an app widget, and add the Portuguese to `i18n_pt.rs`. `cargo test` tells you what's missing. |
| Work on a screen | Its module (`history_ui.rs`, `snippets_ui.rs`, `secrets_ui.rs`, `settings_ui.rs`, `popup.rs`, `detail.rs`) and its state struct there; shared chrome is in `shell.rs`. See "State and screens". |
| Fix something on one OS | The `#[cfg(target_os = …)]` blocks in `platform.rs`, `shortcuts.rs` or `tray.rs`. Type-check Windows from macOS as described in [CONTRIBUTING.md](CONTRIBUTING.md#the-checks). |
| Add a screenshot hook | `screenshot.rs` (read it with `crate::hooks::var` or `is_set`, which work only in `--screenshot` runs), and document it in [docs/testing.md](docs/testing.md). |
| Touch the history database | `db.rs`, keeping `HistoryDb::sync` writing only changed rows, plus a test with a temporary folder. |
| Change packaging or releases | [docs/packaging.md](docs/packaging.md), `scripts/`, and `.github/workflows/package.yml` / `release.yml`. |
