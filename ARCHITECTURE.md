# Architecture

This page is a map of ClipCraft for new contributors: what lives where, how a copy travels
from the clipboard to the screen and to disk, and where to start for common changes. It
describes the shape of the code, not every detail; the module comments (`//!` at the top of
each file) go deeper. If something here no longer matches the code, the code wins, and a fix
to this page is welcome.

ClipCraft is a Cargo workspace (Rust 2024, MSRV 1.100) with two binaries: the app, built on
[eframe/egui](https://github.com/emilk/egui) 0.38, and `clipcraft-cli`, a small command line
that talks to the running app. The app has no web view, no network server and no async runtime:
one UI thread, a few plain background threads, and one shared `Store`. (`clipcraft-cli mcp`
alone uses `tokio`, for the MCP library.)

## Workspace layout

The root `Cargo.toml` is a virtual workspace (`members = ["apps/*", "crates/*"]`): it holds the
shared version, edition, `rust-version` and licence (`[workspace.package]`), the lint set
(`[workspace.lints]`, which every member inherits with `[lints] workspace = true`) and the
release profile. `cargo build`, `cargo test` and `cargo clippy` from the root cover every member.

| Member | What it is |
| --- | --- |
| `apps/clipcraft` | The binary `clipcraft` and everything that needs egui, eframe, the platform or the tray: every module in the map below, `examples/` and the installer settings (`[package.metadata.packager]`). |
| `apps/clipcraft-cli` | The binary `clipcraft-cli` (#233): `pause`, `resume`, `skip-next`, `status`, `show`, `clear --keep-pinned` and `copy --temporary` for scripts, sent to the running app over its control channel. `clipcraft-cli mcp` (#315 to #319) is an MCP server over stdio (`rmcp`, revision 2026-07-28 only; `mcp/`: `server`, `tools` with `history`, `clipboard` and `files` for the 20 tools, `link`, `clients` for the token file, `roots` for every path rule) that holds no policy and asks the app for everything; it is the only code that opens a path a tool names. A library (`args`, `connect`, `run`, `guard`, `mcp`) and a thin `main`. No egui, eframe or keyring; tokio only here, for `rmcp`. |
| `crates/clipcraft-bridge` | The protocol between the app and `clipcraft-cli`: the messages (`protocol`: versioned JSON, `v`, `id`, `client`, `method`, `params`), the newline framing with its size limit (`frame`), where the socket or pipe is named (`endpoint`), the one authorization point every request passes (`auth`: `Authorizer`, `Caller`, `Scope`, `LocalUser`), the server side of a connection (`serve`: `Executor`, `serve_connection`) and the caller's side (`client`). No socket, no file: the app and the CLI bring the stream. The MCP types (`ai`: `Credentials`, the pairing handshake, the snippet requests and answers; `history`, `write`, `clipboard` and `files`: the parameters, limits and answers of the other tools) are plain data, and `protocol::Scope` names the seven scopes; the app's `Authorizer` (`ai_bridge.rs`) is where grants plug in. A request has one deadline (`REQUEST_BUDGET`). |
| `crates/clipcraft-color` | Which texts are one colour, and the same colour as HEX, RGB or HSL (`color`). |
| `crates/clipcraft-text` | Links (`link`: parse, clean tracking parameters, Markdown), the text transforms (`transform`) and the smart details of common text (`smart`: dates, numbers, email addresses, file paths, JSON minify), and the matcher and catalogue of the text rules (`rules`: the text rules and their three actions, Don't save, Sensitive and AI only, #360, #367). |
| `crates/clipcraft-model` | The data model's plain types and their serde: `Clip`, `ClipData`, `Sensitive`, `AppRef`, `Snippet`, `Folder`, `Lang`, `Settings` (every preference, its defaults and `Settings::from_file`, the reader of `settings.json`) with what it is made of (the choices it stores: `SortBy`, `SearchMode`, `ClearEvery`, …; the appearance choices in `theme`: `ColorTheme`, `Accent`, `Backdrop`, `Density`; the tours' progress in `tours`: `ToursState`, `TourId`, read leniently record by record; the update notice in `update`: `Release`; the AI tools' switch, paired clients, grants and pairing queue in `ai_tools`, with the form of an activity entry), `Origin` (who made a snippet, for the ones an AI tool saved), the date forms and the local time zone (`dates`: `ymd`, `hm`, the month names, `local_zone`, `local_time`, `parse_local_time`, `shown_date_at`) and the content hashes saved in `history.db` (`hash`: `HASH_SCHEME`, `hash_text`, `hash_image`, `rehash_clips`). What the data files contain is written from these, so a change here is a file-format change. |
| `crates/clipcraft-snippets` | The snippet folders as a tree (`folder_tree`, #229): folders inside folders, the "No folder" holder, `repair` (run on every load and import) and the moves, with the tests that no move loses or duplicates a snippet; the files they are kept in (`files`, #273: one JSON file per folder, the file names, the plan, saving, loading and the move from `snippets.json`, behind the `Host` trait); the placeholders of a snippet's text (`placeholders`, #225); and what a new install starts with (`starter_folders`) and the `SnippetProblem` About reports after the move to files. |
| `crates/clipcraft-import` | The reading side of the importers (`snippets_file`: ClipCraft's export, the snippets of a backup and Clipy's XML; `backup`: `parse_backup`; `sources`: Clipy, Maccy, text, CSV and JSON as `ImportSource`s; `clipy`: Clipy's preferences; `imported`: what an import reports), as plain functions of the file's text with limits and no panic. The one thing they do on the disk that has a rule of its own, the private folder Maccy's database is copied into, is asked through `sources::Host`. Adding the result to the store is the app's. |
| `crates/clipcraft-update` | The checks that decide what an update downloads and installs, as plain functions with no window, no network and no system call: `release` (`decide` reads GitHub's `releases/latest` answer into an `Outcome`, `is_newer`, the link allowlists `is_release_page` and `is_release_download`), `assets` (`pick_asset`, `pick_sums`, `pick_sig` and `installable`: the one table of installer names per `Kind` and `Arch`), `sums` (`parse_sums`, `expected_sum`), `signature` (`verify_sums` and `SIGNING_KEYS`, the minisign keys built in) and `net` (`allowed_url` and `Net`: HTTPS to GitHub's hosts only). The asset names, `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig` are the contract with every installed copy. Reading the network, the download, the install swap and the codesign check are the app's (`update.rs`, `update_install.rs`), which re-export what they use. Its fuzz targets (`release_json`, `sha256sums`, `minisig`) are in `crates/clipcraft-update/fuzz`. |
| `crates/clipcraft-search` | The search modes (exact, fuzzy, pattern, mixed), the match ranges for highlighting, `Query` and the searches in use (`Queries`). |
| `crates/clipcraft-keymap` | The keymap (#366, docs/specs/shortcuts.md): the registry of every shortcut with its defaults on each system and where it works, chords and how they are shown, the clash and refusal rules, the advice about keys other apps use, remapping with undo and what is written back to `settings.json` (`keymap`). The app's side is `keymap.rs`; the page is `settings_ui/keymap_page.rs`. |
| `crates/clipcraft-selection` | Picking several rows of a list and joining them (`selection`). |
| `crates/clipcraft-i18n` | The translations: `t`, `tc`, `tf`, `tn`, `Language` and the language list, with `locales/*.yml` and the translator docs in `i18n/`. |

The crates are plain text, list and translation logic. None depends on egui, eframe or the
system: where a value needs a window (a `Color32`), the app converts it. A crate that shows text
calls `clipcraft_i18n::t(…)` itself; the app's `i18n.rs` re-exports it, so `crate::i18n::t` keeps working. A module moves into `crates/` only when it compiles without those;
the others stay in the app until what they use is moved too. The plain types of the data model
are in `clipcraft-model`, and `store.rs` re-exports them (`store::Clip`, `store::Folder`, …), so
call sites did not change. `Settings` is in `clipcraft-model` too, with the appearance choices,
the tours' progress and the update notice it holds (`store::Settings`, `theme::ColorTheme`,
`tours::ToursState` and `update::Release` are re-exports); what needs the window or the system stays
in the app and reaches them through small seams: `theme::AccentColors` turns `Accent::rgb` into egui
colours, `tours::Tour` implements `TourMeta` (what `ToursState` asks of a tour), and
`store::first_install_settings` asks the system for Reduce motion and hands it to
`Settings::first_install`. `Store` (the files, the save thread, the vault and the platform calls) is
still in the app, in `store.rs` and the private modules under `store/` (below), with the clock (`now_secs`, which a `--screenshot` run pins, and so `shown_date`) and `read_or_set_aside` (settings and secrets use it too; the snippet files reach it through `files::Host`). The rest of what `Store` used from its file is moved: the hashes and the time zone helpers (`clipcraft-model`), `starter_folders` and `SnippetProblem` (`clipcraft-snippets`); `store.rs` re-exports them.
`folder_tree`, `placeholders` and `search` are in `clipcraft-snippets` and `clipcraft-search`; the app re-imports
them in `main.rs` (`use clipcraft_snippets::{folder_tree, placeholders}`, `use clipcraft_search as search`), so
`crate::folder_tree::…`, `crate::placeholders::…` and `crate::search::…` did not change. A crate's public API is only what the app uses.
`importer`, `sources` and `backup` are cut the same way: reading is in `clipcraft-import` and the modules
re-export it (`importer::parse_snippets`, `sources::SOURCES`, `backup::parse_backup`, `store::ImportText`); what needs the
`Store`, the vault or the shortcut rule stays: `merge_folders` and `turn_on_shortcuts` (`hotkeys::check_shortcut`), the export
and `backup_json` (the pictures of the store), `transfer` (`preview`, `apply`), writing and restoring a backup, and
`sources::AppHost`, which answers `Host` with `private::dir`. A trait for the store would have made the fuzz targets that
merge into one fuzz a test double instead of the real `Store`, so those two stay in the app's fuzz crate.
`snippet_files` is cut in two: the format and its rules are `clipcraft_snippets::files`, which
reaches the app through the `Host` trait (private folders and files, `save::write_atomic`, `read_or_set_aside`, the content hash and
the clock); `snippet_files.rs` in the app is that trait's implementation (`AppFiles`) and the four calls the rest of the app makes.

Outside the workspace, each with its own `[workspace]` and `Cargo.lock`: `fuzz/` (its library is
`apps/clipcraft/src/main.rs`, plus path dependencies on the crates), the fuzz crate of a crate
(`crates/clipcraft-bridge/fuzz/`, `-color/fuzz`, `-text/fuzz`, `-model/fuzz`, `-import/fuzz` and `-update/fuzz`: a target sits next to the code
it fuzzes; the root `Cargo.toml` lists `crates/*/fuzz` under `exclude`), `apps/clipcraft-cli/fuzz/` (the arguments of the MCP tools) and `apps/clipcraft/keyring-compat/`. Shared files stay at the repository root: `assets/`, `packaging/`, `scripts/`, `docs/`. The
translation files are in `crates/clipcraft-i18n/` (`locales/`, and `i18n/` for the template, glossary
and credits); the app's tests reach them as `../../crates/clipcraft-i18n/…`.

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

The modules of the app sit directly under `apps/clipcraft/src/` (see `main.rs` for the list;
`i18n_check.rs` is a test module of `i18n`). That is on purpose: the source
scans in `hooks.rs` and `i18n_check.rs` read `apps/clipcraft/src/*.rs` (and `i18n_check.rs` and
the glyph test in `fonts.rs` also `crates/*/src/*.rs`), so a module in a subfolder escapes
them. There is one subfolder with code, `ai_bridge/` (`history.rs`, `writes.rs`, `clipboard.rs`,
`files.rs` and their tests): it draws nothing, shows no text of its own and reads no
`CLIPCRAFT_*` variable, and it must stay that way while those scans do not read it. The other
subfolders hold only tests. `color`, `link`, `selection` and `transform` are not in this map: they are the crates above.

**Start-up and the frame loop**

| Module | What it does |
| --- | --- |
| `main.rs` | Reads `--screenshot <file.png>` and `--hidden`, opens the screenshot-hook gate for `--screenshot` runs, builds the window and starts `ShelfApp`. |
| `hooks.rs` | The `CLIPCRAFT_*` screenshot hooks: `hooks::var` / `hooks::is_set` return nothing unless the run is a `--screenshot` run, and a test scans `apps/clipcraft/src/` so no hook bypasses them (#129). |
| `app.rs` | `ShelfApp`, the `eframe::App`: the store and one state struct per screen (see "State and screens"), `ShelfApp::new`, the frame loop (`logic` and `ui`), and the glue several screens share: using an item (`pick`), deleting with "Undo", clearing the history, the keys that work on every screen, saving on quit. |
| `screenshot.rs` | `--screenshot` runs: the sample store, the `CLIPCRAFT_*` hooks that pick the screen, state, selection and dialog (read through `hooks.rs`), the demo toasts, and taking the picture (`CheckRun`). |
| `window.rs` | The window and the tray (`WindowState`): the smallest window size, hiding the window, "keep running" when it is closed, the title bar following the theme, the tray icon and its menu. |
| `control.rs` | The control channel of `clipcraft-cli` (#233), the app's half: the user-only socket (Unix) or named pipe (Windows, `platform::pipe`), the `control` server thread and a short-lived thread per connection, the `Executor` that does the store commands on the connection's thread and hands `show`, `clear` and `copy` to the UI thread (`Link`, `ShelfApp::handle_control`, answered once a frame), and `authorizer` (`ai_bridge::AppAuthorizer`: the local user's control commands, and a paired AI tool's MCP commands under its grants; with `ai_bridge::Logged` it writes the activity log). Never started in a `--screenshot` run. |
| `ai_bridge.rs` | The app's half of MCP (#315): the authorizer (token hash, constant-time compare, `AiTools::decide`, refused calls logged), pairing (`ai_pair`, the claim code, the token made at approval), the snippet and status answers (`snippets_list`, `snippet_get`, `snippet_render`, cleaned previews, `{clipboard}` only with `history:read`), and `Logged`, which writes one activity row per call. Never reaches the vault; the history is read only in `ai_bridge/history.rs`. |
| `ai_bridge/history.rs` | What an AI tool may read of the history (#317): `history_search`, `history_get` and the recent items, all through `shared_text`, the one rule for what may leave (not hidden, temporary, excluded, ignored, a saved secret, detector-flagged, a picture, files or over 256 KiB), with the search's time budget. |
| `ai_bridge/writes.rs`, `ai_confirm_ui.rs` | What an AI tool may write (#316): `snippet_create`, `snippets_create` (#380), `snippet_update`, `snippet_from_history` (`prepare` checks a request and says whether the person must be asked, `apply` writes through the `Store`), the folders a tool names, `origin` on the snippets it makes, the queue of questions (`ConfirmQueue`, answered in `ai_confirm_ui.rs`: Deny focused, a timeout is a no), and `AiChange`, which Undo takes back (`undo::Deleted::Ai`). Reads the history only through `Store::shareable_text`. |
| `ai_bridge/files.rs` (and `clipcraft-cli`'s `mcp/files.rs`, `mcp/roots.rs`) | The file and tidy-up tools (#319): `snippets_export`, `snippets_import` (plan, question, safety backup, `AiChange::Imported`), `cleanup_plan` (read-only) and `history_delete` (`take_clips`, the window offers Undo). The app never sees a path: the CLI checks it against the roots and reads or writes the file. |
| `ai_bridge/clipboard.rs`, `ai_clipboard.rs` | The clipboard tools (#318): `clipboard_copy`, `queue_load`, `history_pin` and `secret_open`. The first file has the checks and the store's part; the second is the window's half (the clipboard, the paste queue, the toast). Nothing in them presses a key, and a test follows every call to prove it. |
| `ai_activity.rs` | The AI tools' activity log, `ai_activity.jsonl` in the data folder: one row per call, a 7-day clean-up, "Clear activity". |
| `cli.rs`, `guard.rs` | The app's command line (`--screenshot`, `--hidden`, `--headless`, `--version`, read as `OsString`), and the data guard: a debug build refuses the real data folder (#288). |
| `splash.rs`, `startup.rs` | The splash screen (#294, docs/specs/splash/README.md) and what it needs to know about the start: the time since the process began, and whether this is the relaunch after an update. |
| `headless.rs` | `--headless` (tests only): serves the same channel with no window, watcher or system vault, over a store loaded from `CLIPCRAFT_DATA_DIR`, until a `shutdown` request or a timeout. |
| `hotkeys.rs` | Global shortcuts (`HotkeysState`): registering them from Settings, dropping them while a box records one, and acting on a press. |
| `shell.rs` | The app shell: sidebar (or the icon rail below 860 points), status bar, shortcut strip (`ShellState`). |
| `views.rs` | The undo toast, the Clear and set-aside dialogs (`Dialogs`), the picture cache (`Media`), the demo data used by `--screenshot` and tests, small drawing helpers. |

**Data**

| Module | What it does |
| --- | --- |
| `store.rs` | The facade of the history and the data files: `Store` (the struct and its fields, whose parts are in `store/`; `Settings`, `Clip`, `Folder` and the other plain types are in `clipcraft-model` and re-exported here), the paths the rest of the app reaches the parts by (`store::detect_sensitive`, `store::now_secs`, `store::read_secret_in`, …), `LastCopy`, `first_install_settings` and the AI tools' pairing and activity calls. |
| `store/` | `Store`'s implementation, one private module per concern (see "The `store/` modules" below). Each adds an `impl Store` or free functions and is re-exported from `store.rs` where the app uses it; the tests are in `store/tests/`. |
| `save.rs` | Writing a save with the store unlocked: the snapshot (`SaveJob`), the files on disk behind their own lock (`Disk`), the `store-save` thread (`Saver`) and `save_now` for the final save. |
| `sync.rs` | `LockExt::lock_or_recover`, the one way every `Mutex` is locked: it survives a thread that panicked while holding it. |
| `db.rs` | `HistoryDb`: the history in SQLite (`history.db`, WAL), one row per item, writing only rows that changed, and the full-text index over the texts (schema 8, `clips_fts`: a contentless FTS5 trigram table the app fills from `sync` with the folded text, so it holds no copy of any text; rebuilt from the rows when missing or not matching; never the source of truth). |
| `text_index.rs` | Search's side of that index: candidates for a text of 3+ characters (verified by the usual search), which texts match a search (`text_hits`, `HitsCache`). `storage.rs`: size on disk and "Free up space…" (plan = what is removed). `synthetic.rs`: a made-up history for tests and the benchmark. |
| `secrets.rs` | `Vault`: secret values in the macOS Keychain, Windows Credential Manager or Linux Secret Service (via `keyring`), and the keyed fingerprints that recognise a secret copied again. |
| `undo.rs` | Keeps deleted items and snippets in memory for a few seconds so "Undo" can put them back exactly. |
| `private.rs` | Files and folders only their owner may open: the data folder (0700 on Unix) and what is written in it, exports and backups (0600). |
| `storage.rs` | Size on disk and "Free up space…" (#234): how much the database, the pictures and the snippets take, and clean-up by kind, age or size, as a plan first. |
| `pins.rs`, `queue.rs`, `reorder.rs` | Pins with a title and an order (#228); "paste one by one" (`PasteQueue`, #257); moving snippets within and between folders (#249). |
| `synthetic.rs` | A made-up history of any size, for the tests and the benchmark of large histories. |
| `snippet_files.rs` | Snippets on disk (#273), the app's side: `AppFiles` answers what `clipcraft_snippets::files` asks (`private::dir`, `save::write_atomic`, `read_or_set_aside`, `save::content_hash`, `now_secs`), and `load`, `save`, `migrate` and `copy_pictures` call it. Its tests start a `Store` on a data folder: loading, the move from `snippets.json` and the crash simulations. The format, the names, the plan and their tests are in `clipcraft-snippets`. |
| `importer.rs` | The app's side of the importers: `merge_folders`, `turn_on_shortcuts` (the shortcut rule), the export (`folders_json`, `export_json`) and the JSON a backup is written as (`backup_json`), and where Clipy's preferences are. Reading a snippets file, Clipy's preferences and the report of an import (`imported_message`) are in `clipcraft-import`, re-exported here. |
| `sources.rs` | Import from other tools (#217), in `clipcraft-import` (`sources`) and re-exported here: one `ImportSource` per tool (Clipy, Maccy, text, CSV, JSON) that turns a file into `Parsed` (folders with snippets, history texts) and never panics; Maccy's database is read from a copy. `AppHost` is the app's answer to `Host` (`private::dir`). |
| `transfer.rs` | `preview` and `apply`: what goes into the store from a `Parsed`, one set of rules for restore and import (snippets by `merge_folders`, history by `Store::import_text`), and the plan a dialog shows. |
| `backup.rs` | Writing a backup (never over a file, read back before it is kept), `plan_restore` and `restore` (a safety backup first; additions only; settings laid over this computer's with its own kept). `parse_backup` is in `clipcraft-import`, re-exported here. |
| `data_ui.rs` | Settings → Backup & data (backup, restore, import, export, the reset) and its restore and import dialogs. |
| `clip_rich.rs` | The formatting beside a copied text (#220): reading the HTML (and, on macOS, RTF) from the clipboard and writing text and formatting back (AppKit on macOS, arboard's HTML elsewhere). The form itself, its caps and its row format are `Rich` in `clipcraft-model` (`rich`). |
| `code.rs` | Language detection, syntax colours and the formatter for items shown as code (`Lang` itself is in `clipcraft-model`). |
| `tours.rs` | In-app tours (docs/specs/tours.md), with no egui: the catalogue's types (`TourId`, `Tour`, `Step`, `Wait`, the `TourEvent`s a step waits for, `Trigger`), the pure state machine (`Run::apply`: an `Input` in, an `Effect` out), the offer rules (`may_offer`, `offer_now`), put-back (`SettingField`, `put_back`), and tour progress in `settings.json` (`ToursState`, `TourId`, `Progress`, read leniently record by record, are in `clipcraft-model` and re-exported here with `CATALOGUE_REV`; `Tour` implements `TourMeta` for it, and `record_effect` writes a run's outcome into it; `RETIRED` stays). A `Step` names its anchors, words, setup and Show me; nothing here draws. |
| `practice.rs` | Practice mode (`Sandbox`): `enter_practice` swaps a memory-only store of samples into `ShelfApp::store`, `real_store()` is what still acts on the world outside the window, `leave_practice` swaps back; `reset_item_state`, the simulated `practice_pick`, the copy mirror (`CopyMark`), the practice store's own expiry, the egui copy guard (`CopyGuard`), the banner and Sample badges, and the `guarded_calls_stay_guarded` source scan. |
| `tour_ui.rs` | Tours on screen: the anchor registry (`Anchor`, `.tour_anchor(…)` on a widget, a per-frame map that costs one read when no tour runs), the card's placement (`place`, pure), the dim, the ring and the coach-mark card, its keys (F6, Tab, Esc) and AccessKit names, and `ToursUi`, the app's tour state. It also has the overlay's own demo tour (`CLIPCRAFT_OPEN_TOUR=demo`), the snapshot and put-back of a settings tour (`ToursUi::before`, `put_settings_back`), and `ToursUi::acting`. |
| `tour_catalogue/` | The 27 tours themselves (`TOURS`, one per flow of docs/specs/tours.md §2), a private module tree behind the same API (`TOURS`, `tours()`, `find`, the tour statics, `put_back_fields`). `mod.rs` is the registry: the `TOURS` rank, `tours()`, `find`, and the re-exports. `welcome.rs` (the welcome tour), `everyday.rs` (batch A: popup, history, search, pins, temporary), `keeping.rs` (batch B: secrets, snippets, delete, detail, pictures), `settings.rs` (the Real tours of Settings: privacy, appearance, shortcuts, popup options, tray, types, order, menu), `data_care.rs` (import and export, updates, health, reset, start fresh) and `put_back.rs` (each settings tour's put-back fields, `put_back_fields`, the `putback:` hook) hold each group's steps, anchors, waits, setup and Show me, and words per system and state (§7); `shared.rs` has the keycaps, the Real tours' helpers and their bases (`real_base`, `settings_at`). Most of the tests live in `tests/` (`mod.rs` for the shared helpers and the welcome tour, `batch_a.rs`, `batch_b.rs`, `batch_c.rs`): anchors drawn, steps completed, whole tours leaving real data alone, stable keys. |
| `tour_offer.rs` | Contextual tour offers (docs/specs/tours.md §3.6): which triggers hold each frame (a screen or section open, a temporary item or picture shown, the pop-up used), the offer card at the bottom right of the content and its answers, "Show me how it works" in "ClipCraft is still running", "What happened?" on the Start fresh banner, and the welcome tour offered once more. A tour is offered by naming its `offer_on` trigger; the rules are pure, in `tours.rs` (`may_offer`, `offer_now`). Answers go to the real store. |
| `help_ui.rs` | Settings → Help, the tours hub (docs/specs/tours.md §3.7): every tour by group with its state and Start / Resume / Replay, "Offer tours", "Reset tour progress…" and Other help; the status bar's Help dot; the `CLIPCRAFT_TOURS` hook. It reads and writes tour progress in the real store (`real_store()`), so it works in practice mode. |

**Screens**

| Module | What it does |
| --- | --- |
| `history_ui.rs` | The History screen (`HistoryState`): filters, the list (laid out only where it is in view), rows, search box, banners, empty states, its keys, and what its rows and detail panel do to an item. |
| `detail.rs` | The detail panel shared by History and the pop-up. |
| `history_pick.rs`, `files_ui.rs`, `smart_ui.rs`, `marks.rs` | Parts of History and the detail panel: picking several items (#223), copied files and their actions (#221), smart details of common text (#226), and the marks for spaces and invisible characters (#232). |
| `transform_ui.rs`, `ask_ui.rs` | "Paste as ▸" (#224), and the sheet that asks for a snippet's `{ask:Label}` fields (#225). |
| `popup.rs`, `popup/symbols.rs` | The quick pop-up (`PopupState`): the same window turned into a small borderless list. `popup/symbols.rs` draws its Symbols tab (#428): a grid, its keys and the paste; `symbols.rs` has the data it shows, the search and the recent list, with no egui (docs/dev/symbols.md). |
| `snippets_ui.rs`, `snippets_ui/` | The Snippets screen (#337), a parent file and one private module per area, as `ai_bridge.rs` with `ai_bridge/` is. The parent has `SnippetsState`, `snippets_tab` (the entry point: the keys, the three columns and applying what they asked for), `View` and the re-exports the rest of the app uses (`delete_button`, `confirm_in_place`, `popover_open`, `hook_tab`, `no_file_dialog_in_tests`, …). `folders` is the Folder pop-over and what makes, renames, folds, moves and deletes a folder; `list` the rows, the move menu, a drag (#249) and a new snippet; `multi` the panel for several picked snippets (#248); `editor` the snippet editor panel (`snippet_editor`) and the edits it makes; `transfer` Import… and Export… with their file dialogs and the system question about the shortcuts a file came with (the one `MessageBoxW` call); `controls` the small controls Secrets shares (search box, wrapped checkbox, Delete button, hairline, `confirm_in_place`, pick badge); `hooks` the check-picture hooks (`hook_tab`, `snippet_hooks`). `tests/screen.rs` (headless checks that `popup`, `history_ui`, `secrets_ui` and others reuse) and `tests/mod.rs` (the screen's own tests) are test-only. |
| `secrets_ui.rs` | The Secrets screen and its dialogs (`SecretsState`). |
| `settings_ui/` | The Settings screen, one module per section under a parent `mod.rs` (`SettingsState`, `Section::ALL`, `SectionGroup`, `settings_tab`, which picks the section). The 14 sections sit under four sidebar headings ([docs/specs/settings-ia.md](docs/specs/settings-ia.md) says what is where): `general`, `appearance` (also the theme cards and title-bar helpers), `popup`, `menu`, `shortcuts`; `history` (limit, age, order, automatic deletion, Clear history), `types` (Content types), `pasting` (also the Formatting group); `privacy` (also Confidential copies), `exclude` (Exclusions: apps and Skip one copy), `sensitive_rules` and `rules_list` (Privacy & secrets → Text rules, one list with three actions, #367). Shared: `controls` (form lines, drop-downs, number and text fields), `language` (the language drop-down), `lowering` (the "Lower the history limit?" question). `tests.rs` holds the cross-section tests (older settings files, controls through the accessibility tree); the other tests sit beside their code. |
| `about_ui.rs` | The About section, with the update check UI and its switch. Backup & data is `data_ui.rs`, Help is `help_ui.rs`, AI tools `ai_tools_ui.rs`. |
| `ai_tools_ui.rs`, `ai_confirm_ui.rs` | Settings → AI tools (#314): the switch, the pairing requests, each paired tool's grants, the activity log; and the question a tool's change or deletion puts to the person. |
| `ai_apps.rs`, `ai_apps_detect.rs`, `ai_apps_run.rs`, `ai_apps_ui.rs` | The gallery of AI apps under Settings → AI tools (#370): the catalogue and its per-system command, block and link builders; finding the apps by path checks only; running an app's own add command as a real program with an argument list; the page and its dialog. docs/dev/mcp.md, "As built (#370)". |
| `onboarding.rs` | The welcome sheet, "ClipCraft is still running", and "Restore factory settings". |
| `app_picker.rs` | "Choose apps" for the Exclude list (scans installed apps on a short-lived thread). |
| `toast.rs` | Success, info and error messages at the bottom of the window, and the "Undo" after a deletion (`ToastState`). |

**Look and feel**

| Module | What it does |
| --- | --- |
| `theme.rs` | The Slate design tokens, six colour themes and seven accents (`Pal`, `palette_for`), egui style (`apply_style`), motion, contrast helpers and the headless accessibility test helpers (`a11y_check`). |
| `widgets.rs` | One function per Slate component (buttons, chips, rows, inputs, switches, segmented controls...), plus the components gallery. |
| `icons.rs`, `app_icon.rs`, `fonts.rs` | Painter-drawn line icons, the window and tray icon (PNGs rendered from `assets/icons/*.svg`; `icon_render.rs` makes them, tests only), and the bundled Inter font (monospace stays egui's own). |
| `keys.rs`, `shortcuts.rs` | The list of keyboard shortcuts (strip and Settings page) and the list keys (`ListKeys`, `step`); the one place that records a new shortcut (`RecorderState`). |

**Languages**

| Module | What it does |
| --- | --- |
| `i18n.rs` | Re-exports `clipcraft-i18n` (`t("…")`, `tf`, `tn`: English source text, swapped for the current language); the crate holds the code and `locales/*.yml`, one translation file per language with the English text as the key. |
| `i18n_check.rs` | Test-only: scans the UI source so every visible English literal has an entry in every language file, and every entry is still used. |

**The `store/` modules.** `store.rs` keeps `Store`'s struct and fields, the plain types and re-exports (the paths the app, `clipcraft-cli`'s tests and the fuzz crate use are the same as before the split, #338) and the AI tools' pairing and activity calls. Everything else is an `impl Store` or free functions in a private module that sees the fields through its parent, so no field is wider than `store`; a method one module calls in another is `pub(super)`. The split moved code only: the locking, the order of side effects and where I/O happens (outside the store lock) are as they were.

| Module | Responsibility |
| --- | --- |
| `store/load.rs` | Start-up: `Store::empty`, `load` and `load_from` (every data file, with the defaults for a file that can't be read, kept as it is), `load_history`, moving the snippets to files, `set_history_aside`, and `read_or_set_aside`. |
| `store/persist.rs` | Saving from the store's side: `new_id`, `touch` (the change counter), `save_due`, `save`, `begin_save` (the snapshot) and `finish_save` (its result), the scrub requests, and `SaveError` / `SaveFailure`. The writing is `save.rs`. |
| `store/clips.rs` | Adding and changing history items: text (also temporary, and the rich-text copies), files, pictures, code language, names. |
| `store/import.rs` | What an import adds: `import_room`, `place_pins`, `import_text` and the verdict for each text. |
| `store/history.rs` | What the history keeps and its order: trimming to the limits, `remove`, `clear`, expiry, `ordered`, automatic clearing, `mark_used` and the history export. |
| `store/snippets.rs` | Snippets and folders in the store: finding, adding, removing, saving one from a copy, recording a paste, and the history items that link to a snippet. |
| `store/vault.rs` | Secrets: their saved names, the fingerprints that recognise a copied value, and the `*_secret_in` calls made with the store unlocked. |
| `store/copy_rules.rs` | What a new copy is checked against: ignored text patterns, the sensitive-text rules and the apps excluded. |
| `store/sensitive.rs` | The sensitive-text detector (`detect_sensitive`) and `mask`; plain functions. |
| `store/clock.rs` | `now_secs` and `shown_date`. |

**Operating system**

| Module | What it does |
| --- | --- |
| `platform.rs` | Per-system calls: show and hide the window so focus returns to the previous app, which app is in front, clipboard marks (transient, confidential, remote), paste permission, launch at login, cursor and screen geometry. `#[cfg]` blocks for macOS, Windows and Linux. |
| `x11_front.rs` | Linux only: the active window from `_NET_ACTIVE_WINDOW`. |
| `ocr.rs`, `ocr_native.rs` | Text from pictures (#227), on this computer only: the `Engine` trait the tests fake, the limits, what may be kept, the background reader and "Copy text" (`ocr.rs`); the system's own recognisers and the battery check (`ocr_native.rs`). See "Text from pictures". |
| `tray.rs` | Menu-bar / system-tray icon and its menu. |
| `feedback.rs` | A quiet sign that a copy was seen (#232): the tray icon changes for a moment, and a sound on request. |
| `linux_clip.rs` | Linux: the data types on the clipboard, for password managers' marks. |
| `screen_capture.rs` | Screenshots saved as files (#427, macOS, off by default): where the system saves them, which names count, the `Tracker` that looks at that one folder every two seconds for files newer than the switch, and the import through `monitor::note_image_copy`. |
| `monitor.rs` | The clipboard watcher thread, and pressing the system paste shortcut after the window steps aside. |
| `update.rs` | The "is there a newer ClipCraft?" check: the request, the schedule and the state About shows. What reads the answer (`decide`, `is_newer`, the link checks) is in `clipcraft-update`, re-exported here. |
| `update_install.rs` | "Download and install" (#75): picks the installer from the release's assets (one table, `RULES` in `clipcraft-update`), checks `SHA256SUMS.txt` (its signature and its entries are read in `clipcraft-update`) and the installer against it, downloads it with progress and Cancel (HTTPS to GitHub's hosts only), and gets it ready for "Restart to update". Everything that touches the system (mounting the .dmg, staging the new copy, the swap helper, the Windows installer) is behind the `Installer` trait, so the tests use a fake one and a local fake server. See docs/user/updates.md. |

## The main data flow

1. **Watch.** `monitor::spawn` starts the `clipboard-watch` thread. Every 500 ms it reads the
   clipboard with `arboard` and hashes the content (`store::hash_text` / `hash_image`, from `clipcraft-model`'s `hash`). If the
   hash differs from `Store::last_seen`, it is a new copy. Whatever is on the clipboard at
   start-up counts as already seen.
2. **Decide.** The watcher reads the clipboard's marks (`platform::clipboard_marks`) with the
   store unlocked, then, under the store lock, checks whether to skip the copy: saving paused,
   an excluded app in front (`platform::frontmost_app`), or a copy marked transient or from
   another device. It also records "Last copy" for the status bar.
3. **Add.** `Store::add_text_marked` applies the text rules (the "Don't save" rules, a copy of a saved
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
| `control`, `control-conn` | `control::spawn_server` (not in a `--screenshot` run) | `control` only accepts. Each `control-conn` thread locks the store briefly for `pause`, `resume`, `skip_next` and `status`, never across I/O; `show`, `clear` and `copy` go to the UI thread over an `mpsc` channel (`control::Link`), which answers in `logic`, and the connection waits at most 5 s. At most 8 connections at once. |
| `update-schedule`, `update-check` | `update::spawn_scheduler`, `update::check_now` | Before and after each check. |
| `ocr-index` | `ocr::spawn_indexer` (not in a `--screenshot` run) | Briefly, to pick the next picture and to keep what was read; the reading itself (on a thread of its own, `ocr`) runs with the store unlocked. Idle while "Find pictures by their text" is off. |
| `ocr-copy` | `ocr::OnDemand::start` | Never: it hands the text back through a channel the UI polls. |
| `update-download` | `update_install::start` | Never: it shares only `update_install::Shared` (the install phase and the Cancel flag). |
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

**Practice mode and the two stores.** While a practice tour runs (see "In-app tours"),
`ShelfApp::store` is a second, memory-only `Arc<Mutex<Store>>`, and the real one waits in
`ShelfApp::practice` (`Sandbox::real`). The background threads were handed clones of the
**real** `Arc` at start-up (`monitor::spawn`, `save::Saver::spawn`,
`update::spawn_scheduler`), so they never see the swap: copies made during a tour are saved
for real, and the practice store, which has no data folder, is never saved. The UI thread
reaches the real store through `ShelfApp::real_store()` (the sandbox's, or `store` outside
practice mode).

Both are at level 1 of the order above, and **a thread never holds both store locks at
once**: take one, let it go, then take the other (as `Sandbox::watch` does: it reads the
real store, unlocks, then writes the mirror into the practice store). This isn't only about
order: outside practice mode `real_store()` **is** `store`, and `std::sync::Mutex` isn't
reentrant, so `let a = self.store.lock_or_recover(); let b = self.real_store().lock_or_recover();`
works in practice mode and deadlocks everywhere else. A guard taken inside a struct literal or
a `match` scrutinee lives to the end of it, so take such values into locals first (see
`tour_ui::copy_ctx`). The tours add no other lock: `ToursUi` holds none, and `Sandbox` only
the real store's `Arc`.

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

## The control channel and AI tools

`clipcraft-cli` and the AI tools behind `clipcraft-cli mcp` reach the app one way only:

```
script ──────────────► clipcraft-cli <command> ─┐
                                                 ├─ control.sock / named pipe ─► control.rs ─► Store
AI tool ── stdio (MCP) ─► clipcraft-cli mcp ─────┘        (one JSON line each way)
```

1. **The channel.** `control::spawn_server` makes `control.sock` in the data folder (0600, the
   folder 0700) or, on Windows, a named pipe for the account, and accepts on the `control`
   thread. A `--screenshot` run never opens it. The wire format, the framing and the commands
   are `clipcraft-bridge`.
2. **One authorization point.** Every request passes `ai_bridge::AppAuthorizer` before anything
   runs. A request with no credentials is the local user's: it may use the seven control
   commands and nothing else. A request with `auth: {client_id, token}` is a paired AI tool's:
   the switch in Settings → AI tools must be on, the token must match the hash in
   `settings.json`, and the tool's grant for the command's scope (and for a second scope, where
   `Command::also_needs` names one) must be Always or a time not yet run out
   (`AiTools::decide`). A refusal is logged too.
3. **Who does it.** What only reads or changes the store runs on the connection's thread, with
   the store locked briefly. What needs the window goes to the UI thread through
   `control::Link` and is answered in `ShelfApp::handle_control`: `show`, `clear`, `copy`, the
   clipboard tools, and every write that can be undone, so the toast's Undo is offered. A change
   that needs the person's yes waits in `ConfirmQueue` while `ai_confirm_ui.rs` asks; no answer
   in 30 seconds is a no.
4. **What may leave.** History text leaves only through `ai_bridge::history::shared_text`, and
   the tools that name a history item (`snippet_from_history`, `clipboard_copy`, `queue_load`,
   `history_pin`, `history_delete`) accept only an id that rule would share. Nothing in
   `ai_bridge/` reaches the vault. Files are never opened by the app for a tool:
   `clipcraft-cli` checks the path against its two roots and sends or receives the text.
5. **The log.** `ai_bridge::Logged` writes one row per call to `ai_activity.jsonl` (the tool,
   the client, the time, counts, ids and the search text; never an item's text).

A practice tour holds all of a tool's writes and clipboard calls (`busy`): the window shows
sample data then. [docs/dev/mcp.md](docs/dev/mcp.md) has the decisions and every tool's rules;
[docs/user/privacy.md](docs/user/privacy.md#6-ai-tools-mcp) says the same for users.

## State and screens

`ShelfApp` (`app.rs`) owns the store and one plain struct per screen or concern: 22 fields,
where it had 78 before #125. Each struct is defined in the module that draws it, has `Default`
for its starting values (but `CheckRun`, which `ShelfApp::new` fills from the hooks), and keeps
only what that screen remembers between frames; the data itself stays in the `Store`.

| Field | Struct (module) | Holds |
| --- | --- | --- |
| `store`, `tab`, `screenshot`, `last_save`, `updates` | (`app.rs`) | The shared store, the screen shown, the check-picture path (every screen asks whether this is a `--screenshot` run), the save tick, the update check. |
| `history` | `HistoryState` (`history_ui.rs`) | Search text, filter, selection, the ids in view, hidden items shown for now, the copy flash. |
| `snippets` | `SnippetsState` (`snippets_ui.rs`) | Folder and snippet chosen, "all folders", search text, the delete confirmations. |
| `secrets` | `SecretsState` (`secrets_ui.rs`) | Selection, names by id, search text, the value shown and since when, the open dialog. |
| `settings` | `SettingsState` (`settings_ui/mod.rs`) | The section shown, texts being typed, the app picker, About's disk size. |
| `popup` | `PopupState` (`popup.rs`) | The pop-up while open, the window's place before it, the folder to open on. |
| `toasts` | `ToastState` (`toast.rs`) | The message showing, the "Undo" offered, the start-up and save-error notes said once. |
| `dialogs` | `Dialogs` (`views.rs`) | Clear history, set aside, welcome, factory reset, "still running". |
| `shell` | `ShellState` (`shell.rs`) | The sidebar's width and form, the shortcut strip, where toasts centre, "scroll the selection into view". |
| `media` | `Media` (`views.rs`) | Pictures and app icons handed to egui. |
| `queries` | `Queries` (`clipcraft-search`) | The search mode and the compiled searches. |
| `clipboard` | `ClipboardState` (`app.rs`) | The system clipboard and the paste permission. |
| `hotkeys` | `HotkeysState` (`hotkeys.rs`) | The system's shortcut manager, what is registered, presses not handled yet. |
| `recorder` | `RecorderState` (`shortcuts.rs`) | Which shortcut box is recording, what it caught. |
| `window` | `WindowState` (`window.rs`) | The tray icon, quitting, the minimum size and theme last sent. |
| `shot` | `CheckRun` (`screenshot.rs`) | A `--screenshot` run's frame count and the hooks it keeps applying. |
| `tours` | `ToursUi` (`tour_ui.rs`) | The tour being taken (`Run`), the events reported since the last frame, the card's focus and placement, a settings tour's snapshot (`before`), `acting`, and the contextual offers (`Offers`, `tour_offer.rs`), which outlive a run. |
| `practice` | `Option<Sandbox>` (`practice.rs`) | While a practice tour runs: the real store, the sample ids, the mirrored copies, the copy mark and the practice store's expiry clock. `None` otherwise. |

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
  with "Start fresh…" and Settings → Backup & data a "History file" group. Both open a confirm
  (Cancel is the default) that names the new file. `Store::set_history_aside` drops any
  connection, renames `history.db` with its `-wal` and `-shm` to
  `history.db.unreadable-<secs>` (with the same endings; refused if any of those names is
  taken, and the renames done are undone if one fails, so a log never stays beside a new
  database), makes a new database and writes the session's items into it. Nothing is deleted.
  The README's "If your history can't be read" gives the same steps by hand.
- **Schema versions (`db::MIGRATIONS`).** The schema version is SQLite's `PRAGMA user_version`
  (in the file header, so it can be read before any table exists, and set inside the same
  transaction as a schema change). `MIGRATIONS` is an ordered list of `(version, fn)`:
  1 creates the tables (`clips` with `rank`, its index, `meta`), 2 rehashes the rows (#127),
  3 stamps the file for pin titles and places (#228: `Clip.name` as a pinned text's title and
  `Clip.pin_order`, both optional fields of the row's JSON, so the step touches no row and a
  row nobody ordered is written as before; the stamp makes an older build refuse the file
  instead of rewriting its rows without them).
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
  is saved with it. It uses a fixed algorithm, `HASH_SCHEME` 2 (`clipcraft-model`, `hash`): SipHash-1-3 with zero
  keys from the `siphasher` crate, over a byte layout spelled out in `store.rs`. This is the
  algorithm 0.6.0's `DefaultHasher` used, so the values 0.6.0 saved stay the same; but
  `DefaultHasher` may change in a later Rust release, and this crate won't. In the database
  this is schema version 2 (migration `rehash_rows`); `history.json` has a `hash_scheme`
  field. Either way, an older scheme gets the hash of every text and secret item made again,
  and the rows that changed rewritten. A picture keeps its saved hash,
  since its pixels aren't loaded. The table layout itself didn't change. Tests pin the hash
  values, and load a data folder written in the 0.6.0 format.
- **`snippets/`: one file per snippet folder (#273).** `snippets/<Folder name>.json`, a
  sub-folder in a directory named after its parent (`snippets/Python/Django.json`), and the
  "No folder" holder in `_top-level.json` while it holds anything. The file is the `Folder`
  as it always was plus `position` (its place among its siblings, kept while the order holds
  so a delete doesn't rewrite the others). The `id` inside is the identity, never the name.
  `files::file_stem` (`clipcraft-snippets`) makes the name (accents kept; `/ \ : * ? " < > |`, control
  characters, edge dots and spaces and Windows reserved names become `_`; 120 characters at
  most; a leading `_` gets ` (folder)`), and `plan` gives ` (2)`, ` (3)` to a name taken in any
  case or by a file ClipCraft doesn't know, keeping the name a folder already has while it fits.
  *Loading* reads `snippets/**/*.json` (three levels, hidden files skipped), sorts by
  `position` then name, gives a second folder or snippet with a used id a new one (copying its
  picture), and `folder_tree::repair` (`clipcraft-snippets`) runs on the whole list afterwards. A file that isn't a
  folder goes through `read_or_set_aside` and is named in `Store::snippet_aside`
  (`app::snippet_files_note`). *Saving* is `SaveJob::run` -> `snippet_files::save` under the disk
  lock: `Disk::snippet_files` knows which file each folder id has and the hash of its bytes, so
  only changed folders are written (`write_atomic`); a changed name or parent is one `rename`
  of the file (never copy-then-delete, so no crash leaves two files); a folder gone from the
  snapshot has its file removed last, only when every write of that save worked and only if the
  file still holds that id; nothing ClipCraft didn't load or write is ever touched or
  overwritten. *Migration* (`snippet_files::migrate`, from `Store::load_from`): if `snippets/`
  is missing and `snippets.json` is there, the files are written into `snippets.migrating`, read
  back and compared, the folder is renamed to `snippets`, and `snippets.json` to
  `snippets.json.migrated`. Any failure removes the staging folder and the session keeps using
  `snippets.json` (`Store::snippets_in_files` is false, `Store::snippet_problem` is said in
  About). An unreadable `snippets.json` is never replaced by a `snippets/` folder, which would
  hide it from the next start. 0.9.0 doesn't know `snippets/`, so after a downgrade it shows no
  snippets until `snippets.json.migrated` is renamed back (see the CHANGELOG).
- **`settings.json`, `secrets.json`.** Pretty JSON, written to a `.tmp` file
  and then renamed over the old one. A file that is present but can't be parsed is kept aside
  as `<name>.unreadable-<time>`, so it isn't replaced by defaults on the next save. A file that
  is present but can't be read at all (no permission, an I/O error: anything but NotFound) is
  listed in `Store::unreadable`. That session uses the defaults in its place and a save
  never writes it. An error toast says so once, on the first frame drawn
  (`app::unreadable_note`, worded then, in the window's language). For these files it says
  changes aren't saved until ClipCraft restarts (only permissions or the disk make them
  unreadable); for `history.db`, which a restart doesn't fix, it points to "Start fresh…". While `secrets.json` is unreadable, no secret can be added,
  because a new id could be one the vault already uses.
- **Folders in folders (#229).** The folders are a flat list (one file each, see above). A `Folder`
  may carry `parent` (the top-level folder it is in), `loose` (the one holder of snippets that
  are in no folder) and `collapsed`; none is written at its default, so a file that uses no tree
  is byte for byte what 0.9.0 wrote, and nothing is written at all until something changes. The
  holder always exists in memory once there is a folder, and is left out of the file, an export
  and a backup while it is empty. `folder_tree::repair` runs on every load and import: it puts
  the list in tree order and fixes a parent that is missing, loops or is too deep by moving that
  folder to the top level, so nothing is dropped. (ClipCraft 0.9.0 reads a `snippets.json` with a
  tree, and shows every sub-folder as a folder of its own, but it can't read the `snippets`
  folder.)
- **`Settings`.** Fields use `#[serde(default)]`, so older files still load and older builds can
  read newer files. Tests in `store/tests/` and `settings_ui/` load settings files from earlier
  versions. A field whose value a later version may change shape reads leniently
  (`theme::lenient_color_theme`, `tours::lenient_state`), so one value this build can't read
  costs only that field, never the whole file. In `tours`, a single tour's record this build
  can't read is kept as written and saved back unchanged.
- **The control channel and AI tools.** `control.sock` (Unix) or `control.pipe` (Windows, the pipe's name) exists while the app runs. `ai_activity.jsonl` is the activity log, one JSON entry per line, outside `history.db`, backups and exports. The paired tools, their token hashes and grants are in `settings.json` (`Settings.ai_tools`); a restore never brings them in. `mcp-clients.json` holds the tools' tokens and belongs to `clipcraft-cli`: the app never reads it.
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
- **Imports** (`importer.rs`) are outside input. `read_snippets_file` refuses a file over
  `MAX_IMPORT_BYTES` (256 MB: a backup holds history as text only, so 10,000 items of 1 KB
  and 50 screenshot snippets of about 3 MB come to roughly 220 MB) before reading it; the
  pictures of one import may have `MAX_IMPORT_PIXELS` (1 billion, more than 256 MB of real screenshots decode to; read from the PNG headers
  before anything is decoded) and each at most `MAX_PICTURE_PIXELS` (50 million). No shortcut
  from the file is set by `merge_folders`: usable ones are offered, and `ShelfApp::import_from`
  asks once (a system dialog listing them) before `turn_on_shortcuts` sets them.
- **Restore and import** (`backup.rs`, `sources.rs`, `transfer.rs`) only add. `Store::import_text`
  judges each history text with the rules copied text has (the "Don't save" rules, a saved secret's
  value, `detect_sensitive` with `sensitive_action`, duplicates), never moves or removes an
  existing item and never lets `trim` run, so a full history leaves items out instead of
  dropping others. `transfer::preview` and `apply` share the judging, so the dialog's counts
  are what happens. `backup::restore` and `backup::import` save a `clipcraft-before-…` backup
  first and stop if it can't be written. A source's file is size-capped (`MAX_IMPORT_BYTES`; a
  database `MAX_DB_BYTES`, read from a copy in a folder of its own with SQLite's defensive mode
  on), and at most `MAX_ITEMS` entries of at most `MAX_TEXT_BYTES` each are taken.
- **Which shortcuts may be global** is decided in one place, `hotkeys::check_shortcut`: it
  needs ⌘, ⌃ or ⌥ (a function key may be alone) and must not be one the system relies on
  (⌘/Ctrl + C, V, X, Z, A, Q, W, Tab, ⌘Space, and a few more; launcher keys such as ⌥Space
  and ⌃Space stay allowed, since `apply` would otherwise drop ones people already set). The
  recorder (`combo_check`, which shows why under the box), imports and `HotkeysState::apply`
  all use it, so a stored file holding a refused shortcut never registers it; the History
  screen then shows a warning banner with "Fix…" and Settings says why.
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
never read or write the real Keychain. Practice mode does too: its store gets a memory vault
of its own with the sample secrets (`tour_store`, which asserts it while renumbering ids), so
a tour that saves, shows, changes or deletes a secret never reaches the system vault, and a
saved secret copied during a tour isn't mirrored into the practice list (its value lives only
in the real vault). Copying a secret (`ShelfApp::use_secret`) never adds it
to the history, and, when "clear the clipboard" is on, schedules a wipe
(`Store::clipboard_wipes`) that the watcher carries out after the temporary time.

## In-app tours

Every user flow has a short tour that points at the real widget, waits for the person to do
the action, and notices when they have. The design is
[docs/specs/tours.md](docs/specs/tours.md); this is how the code is put together. Six modules
take part:

```
 tours.rs            pure: types, Run::apply (Input → Effect), offer rules, progress in settings.json
   ▲
 tour_catalogue/     the 27 tours: steps, anchors, waits, setup / Show me, words, put-back fields
   ▲
 tour_ui.rs          ToursUi on ShelfApp: tour_logic (before the screens), tour_overlay (last),
   │                 the anchor registry, placement, the card; starts runs (start_tour)
   ├── practice.rs   practice mode: the store swap, real_store(), the guards
   ├── tour_offer.rs offer cards and the two in-app offers
   └── help_ui.rs    Settings → Help (the hub) and the status bar's Help dot
```

**The state machine (`tours.rs`).** A `Run` is the tour being taken: the step and its `Phase`
(`Waiting`, `Done` by the person, `Shown` by Show me). `Run::apply(tour, input)` is the only
way it changes, and it has no clock, so nothing moves on by itself. An `Input` is an app
event (`TourEvent`), a polled `Condition` that holds this frame, or one of the card's buttons
(Next, Back, Show me, Skip this step, Skip the tour, Leave, Don't show tours again). It
returns an `Effect` for the app to carry out: run a step's setup or Show me, or end the run
(`Finished` with an `Outcome`, or `Left` at a step for Resume). A `Step` is data: its `kind`
(Look, Do, RealWorld), its `wait`, its `anchor`s, and plain `fn` pointers for its words
(`copy`, given a `Ctx` with the person's keys, system and state), its `setup`, its `show_me`
and its `when`. Setups are idempotent: they set the state a step needs (a screen, a
selection, an open dialog) rather than replaying earlier steps, so any step can be shown on
its own. Progress is `Settings.tours` (`ToursState`), read leniently record by record, and
always written to the **real** store.

**Detecting actions.** The app's own action functions report what happened with
`self.tours.observe(TourEvent::…)` wherever the action is done (a key, a button, a menu), so a
step completes however the person did it. `observe` does nothing when no tour runs. Practice
mode adds its own events (`CopySeen` for a real copy), which `tour_logic` drains each frame.

**Anchors and the overlay (`tour_ui.rs`).** A widget that a step may point at registers
itself: `ui.button(…).tour_anchor(Anchor::HistoryPin)`, or `register_rect` for a hand-drawn
area. The registry is per frame, in egui's temp data, and costs one read when no tour runs.
`tour_logic` runs before the screens draw (it takes F6, Tab and Esc for the card first, feeds
the frame's events to the run and polls a `Wait::Poll` condition); `tour_overlay` draws last:
the dim on `Order::Middle` (above the panels, below menus and dialogs), the ring, and the card
on `Order::Tooltip`, so its buttons work over a modal. Placement is a pure function
(`place`), tested on its own. A step whose anchor isn't drawn for two frames is reported on
stderr and its card waits. `ToursUi` is on `ShelfApp` as `tours`.

**Practice mode (`practice.rs`).** The tours that act on items (`SandboxKind::Practice`:
welcome, popup, history, search, pins, temporary, secrets, snippets, delete, detail, pictures)
run on a practice store. `start_tour` calls `enter_practice`, which builds `tour_store()` from
the real store (sample items, folders and secrets marked as samples, a clone of the real
settings with the four that act outside or delete by age forced off, a memory vault, no data
folder, every id renumbered above `PRACTICE_BASE` plus the real store's largest) and swaps it
into `ShelfApp::store`. From then on every screen draws and every action writes the practice
store, because they all go through `self.store`. `reset_item_state` runs on both swaps, so no
Undo, selection, search, open dialog or cached picture crosses from one store to the other.
Each frame `practice_logic` mirrors the real Pause and "Ignore next copy", notices real copies
(`CopyMark`), mirrors saved ones into the practice list, and expires practice items itself
without ever wiping the clipboard. `leave_practice` runs on every way out (Done, Skip, Leave,
the tray, an unrelated global shortcut, quitting: `before_quit` leaves practice mode first)
and drops the practice store.

The guards make "nothing reaches the outside" hold even if a screen forgets:

- `pick` hands off to `practice_pick`, which flashes the row and says "Practice: nothing was
  pasted", and writes nothing;
- `set_clipboard_text`, `set_clipboard_image`, the paste key press (`after_use`) and Clear
  history's clipboard wipe each return early in practice mode;
- `CopyGuard`, an egui plugin, drops egui's own clipboard output (⌘C on a selectable label)
  in practice mode, since eframe would write it to the system clipboard and the watcher would
  save it;
- the snippets Import and Export, Export history, the Clipy import, Restore factory settings,
  Start fresh and "Start when I log in" refuse in their handlers, and their buttons are drawn
  disabled with the tooltip "Not available while you practise" (`practice::guard`);
- Settings is read-only (every section but Help), which also covers About's buttons and every
  setting with an effect outside the store;
- a global shortcut other than the one a step waits for, and any tray action, leave the tour
  first and then act on the real store (`handle_global_hotkeys`, `handle_tray`); shortcuts
  are always registered from `real_store()`.

**Real tours and put-back.** The other 13 tours (`SandboxKind::Real`) run on the person's own
app and never enter practice mode. Their Do steps are settings the person changes with the
normal controls, or harmless real actions (closing the window, holding ⌘). `import-export`,
`reset` and `start-fresh` are Look only, and `updates` and `health` only point at their
buttons. `ToursUi::acting` is on while a step's setup or Show me runs, and the snippets
import and export, Restore factory settings, Start fresh and the update check refuse then
(`import_snippets`, `export_snippets`, `factory_reset`, `ask_set_history_aside`,
`check_for_updates`), so a tour's own code can never press them. The settings tours (`appearance`, `shortcuts`, `popup-options`,
`types`, `order`, `menu`: those with `tour_catalogue::put_back_fields`) snapshot the real
settings as they start (`ToursUi::before`). Their last step lists what changed among the
tour's own fields (`tours::changed_lines`) with "Put back what I had", which restores only
those fields (`tours::put_back`, then the language and shortcuts are applied again). It never
restores the whole struct, so a setting changed elsewhere meanwhile stays. Leaving the tour
any other way drops the snapshot and keeps the changes, as Settings would. `start-fresh` is
only there while the history can't be read (`tour_shown_now`).

**Offers and the hub.** `tour_offer.rs` checks each frame which triggers hold (a tour names
one in `offer_on`: a screen or section open, the first temporary item or picture, the first
pop-up, the first close, an unreadable history) and whether the app is quiet enough (no tour,
dialog, menu, pop-up or error toast; focus), then asks the pure rules (`ToursState::may_offer`,
`offer_now`: offers on, at most one card per run, never after two ignored, never for a tour
at or below `start_rev`, and for tours up to `PRE_TOURS_REV` new installs only). The first
close and an unreadable history aren't cards: they add "Show me how it works" to "ClipCraft
is still running" and "What happened?" to the Start fresh banner. `help_ui.rs` is Settings →
Help: every tour by group with its state badge and Start / Resume / Replay, the offers switch
and Reset tour progress. Both write the real store through `real_store()`, so Help works
while practising.

### The guard scan, and adding a guarded call

`practice::tests::guarded_calls_stay_guarded` splits the app's non-test code into functions
and looks for every call that reaches outside the window (the `OUTSIDE` list: clipboard
writes and clears, egui's copy output, the paste key, file dialogs and file writes, the
browser, the keyring, the login item, `factory_reset`). Each such call must be in a function
on one of two lists:

- `GUARDED` (file, function, number of such calls): the function checks `practising()`
  itself, before every one of those calls;
- `ALLOWED` (file, function, number, reason): the function may make them without a check,
  for the reason given (it is reached only through a guarded function, it acts only on a
  store's own data folder, which a practice store doesn't have, and so on).

A call anywhere else fails the test, and so does a count that no longer matches, so a new
call is always looked at. To add one:

1. Put a `practising()` check before it (usually `if self.practising() { return …; }` at the
   top, plus `practice::guard` on the button so it is disabled with the tooltip), or make sure
   it is reachable only from a function that has one.
2. Run `cargo test guarded_calls_stay_guarded`. The failure names the file, function and call.
3. Raise that function's count in `GUARDED`, or add it to `ALLOWED` with a reason a reviewer
   can check. Never add a reason that isn't true just to pass.
4. If the call is a new kind of outside effect, add its pattern to `OUTSIDE`, and add a
   data-safety test that does the action in practice mode and checks the real files, store
   and clipboard counter didn't change.

If the call is one a tour's own setup or Show me could make on the real app (a Real tour),
also refuse it while `self.tours.acting` is on, and extend
`a_tours_own_code_cannot_reset_set_aside_import_export_or_check`.

### Adding a tour

1. **The id.** Add a `TourId` variant with a new kebab-case key (`TourId::key`,
   `from_key`, `ALL` in rank order). A key is never reused: a removed tour's key goes on
   `tours::RETIRED`.
2. **The catalogue entry.** In `tour_catalogue.rs`, a `static` `Tour` with its title, `rev`,
   `sandbox` (Practice if it acts on items, Real otherwise), `offer_on` and steps (written over
   `Step::BLANK`), and add it to `TOURS`. Give it a hub group (`help_ui::Group::of`) and an
   icon. Every visible word goes through `t` / `tf` inside the step's `copy` fn, with
   per-system and per-state variants there. A step key is stored for Resume, so it never
   changes once shipped either.
3. **Anchors and events.** Add any new `Anchor` variant, and register it on the widget with
   `.tour_anchor(Anchor::…)` (or `register_rect`). For each Do step, emit its event from the
   action function with `self.tours.observe(TourEvent::…)`, on every path that does the
   action.
4. **A settings tour** adds its fields to `put_back_fields` (each a `SettingField` that
   restores only its own stored fields; never one that deletes data, such as the history
   limit), and a case to `putback_hook` for the check picture.
5. **Revisions** (spec §8.3). Set the tour's `rev` to the revision of the release that ships
   it. If that release hasn't bumped it yet, raise `tours::CATALOGUE_REV` by one and use the
   new value; every tour added or rewritten in the same release shares it. A plain wording
   fix doesn't bump anything. Rewriting a tour gets the new `rev` too (people who finished it
   see Updated, and are never offered it again). Leave `PRE_TOURS_REV` (2) alone: it marks the
   tours that existed for people who used ClipCraft before tours, so a tour above it is
   offered to everyone and announced with the Help dot. `tour_keys_are_stable` checks that
   the highest `rev` equals `CATALOGUE_REV`, and the batch revision tests
   (`batch_b_is_new_for_0_6_5_…`, `batch_c_is_new_for_0_6_5_…`) pin today's value, so a bump
   updates them on purpose. Today `CATALOGUE_REV` is 3: the welcome tour shipped alone at 1
   in 0.6.5, the rest of the first catalogue at 2, and 0.15.0 added `files`, `ai-tools` and
   `backups` and gave `import-export` and `detail` a step, all at 3
   (`revision_3_is_new_for_everyone_and_offered_by_its_triggers`).
6. **Translations.** Add every new string to every file in `crates/clipcraft-i18n/locales/`; `i18n_check` fails on one without
   an entry, or an entry left unused.
7. **Tests**, in `tour_catalogue.rs` next to the others:
   - add its keys to `tour_keys_are_stable` and its key to `every_flow_has_a_tour` (and the
     flow to spec §2);
   - an `every_<tour>_step_anchor_is_drawn` test (`every_step_anchor_is_drawn(&TOUR)`: every
     step at 1100 × 680 and 760 × 480, the pop-up with and without its preview, both
     languages, both interface sizes); `every_tour_has_an_anchor_test` fails until it exists;
   - each Do step done by its own key or click and by Show me (the `every_batch_*_step_can_be_completed`
     tests and their `do_*_step` helpers), and its steps ignoring other actions;
   - for a practice tour, `the_whole_<tour>_tour_leaves_real_data_and_the_clipboard_alone`;
     for a Real tour, add it to the batch C checks, and for a settings tour a put-back test;
   - `every_anchor_a_tour_uses_is_registered`, `every_wait_has_an_emitter` and
     `every_tour_has_a_group` then check the wiring on their own.
8. **Docs.** List the tour and its step keys under `CLIPCRAFT_OPEN_TOUR` in
   [docs/dev/testing.md](docs/dev/testing.md), and render each step in both languages for the pull
   request.

## Text from pictures

#227. "Copy text" in a picture's details reads the text in it, and Settings → Content types → "Find
pictures by their text" (off by default) reads new pictures in the background so the search
finds them. All of it is on this computer: the reading is done by the system's own recogniser,
never by a network service, and nothing is bundled.

- **Engines** (`ocr_native.rs`, behind the `ocr::Engine` trait): macOS, the Vision framework
  (`VNRecognizeTextRequest` through `objc2-vision`); Windows, `Windows.Media.Ocr` through the
  `windows` crate with the user's profile languages; Linux, the `tesseract` program when it is
  on the `PATH` (started with an argument list, the PNG on its standard input, the text read
  from its standard output), otherwise the action and the setting are hidden and Settings says
  why. The tests use a fake engine, so the pipeline runs on every system.
- **Limits** (`ocr.rs`): a picture over 16 million pixels is not read; a reading is given up on
  after 30 seconds (the engine thread is left to end by itself and its answer dropped; the
  Linux program is killed); at most 20 000 characters are kept. The reader takes one picture at
  a time and rests a second after each, and waits (a minute at a time) while the computer runs
  on battery (`ocr_native::on_battery`: `pmset -g batt` on macOS, asked at most once a minute;
  `GetSystemPowerStatus` on Windows; `/sys/class/power_supply` on Linux).
- **What is kept**: the text goes in the picture's own row as `ocr_text` (`Some("")` is "looked
  at, nothing kept"), so Clear history, removing the item and the size limit take it away with
  the picture, and turning the setting off clears it all (`Store::clear_ocr_text`, then a
  checkpoint of the write-ahead log). The text is not kept when it looks like a secret (the rules
  for copied text, [`detect_sensitive`], run on the whole text, each line and each word, and
  whatever Settings says about detecting copied secrets), when a "Don't save" rule matches it, when
  it holds a saved secret's value, or when the picture's app is on the Exclude list (such a
  picture is never saved in the first place; one saved before the app was excluded is not read).
  The `history.db` schema goes to version 5 for this (4 is copied files, #221) (`db::picture_text`, a stamp: the field is
  part of the row's JSON).
- **Search**: `ShelfApp::query_match` also matches a picture's text, line by line (so a fuzzy
  search does not match letters spread over a whole page), and its row shows the line that matched.
- **`unsafe`**: `ocr_native.rs` is allowed two blocks, both on Windows. `RoInitialize`
  (`init_winrt`) sets the thread up for WinRT before `Windows.Media.Ocr` is used: it takes a
  constant and no pointer. `GetSystemPowerStatus` (`on_battery`) fills a `SYSTEM_POWER_STATUS`
  that lives on the stack for the call. The macOS bindings used are safe functions, and the Linux
  engine uses `std::process`.

## The update check

`update.rs` (#74). If Settings → About → "Check for updates automatically" is on, `update-schedule` wakes up regularly after
a start-up delay and checks once a day (`update::due`). "Check for updates" in About or the tray
starts one check right away. A check is one HTTPS GET with `ureq` (native TLS on macOS and
Windows, rustls on Linux) to this repository's GitHub Releases API. It has a 10 s timeout and
sends no personal data. The User-Agent is only the app name, version and system. A 404 means
"nothing published yet". Other failures show only after a check you asked for, and never as a
pop-up. Only this repository's release pages can be opened (`update::is_release_page`).
`--screenshot` runs never check; `CLIPCRAFT_UPDATE=…` fakes each state instead. Downloading and
installing is `update_install.rs` (#75); [docs/user/updates.md](docs/user/updates.md) has what is
sent and what is verified.

## Languages (i18n)

The source text is English. Any visible string goes through `t("…")` (or `tf` with arguments,
`tn` for counts), which looks it up in the current language's file in `crates/clipcraft-i18n/locales/` and falls back to
English. The `rust-i18n` crate reads those files when the `clipcraft-i18n` crate is built (its `build.rs` makes a
change to one rebuild it); the files are flat, one `"English text": "translation"` line each, so
the dots in the sentences never nest. English has no file. The list of languages is one macro,
`translated_languages!` in `crates/clipcraft-i18n/src/lib.rs`. The app's own widgets call `t` for you. "Match system" reads the OS language with
`sys-locale`. The current language is a global atomic; in tests it is thread-local (the `per-thread-language`
feature of `clipcraft-i18n`, switched on by the app's dev-dependency), so parallel tests don't
affect each other. `i18n_check.rs` fails the build's tests if a visible English
literal has no entry in a language file, or if an entry is no longer used. Details, and how to add a
language: [CONTRIBUTING.md](CONTRIBUTING.md#translations-every-visible-string-needs-every-language).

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

`cargo test --locked` runs everything, in every workspace member. Tests are
`#[cfg(test)]` modules next to the code, with three exceptions that start a binary:
`apps/clipcraft/tests/data_guard.rs` starts the debug app to check that it refuses the real data
folder (#288), and `apps/clipcraft-cli/tests/headless.rs` and `mcp.rs` start the app with
`--headless` in a temporary folder and drive it with the real `clipcraft-cli` (the commands, and
an MCP session from pairing to every tool).
(`apps/clipcraft/examples/` holds two developer tools, not tests.)

- **Unit tests** for the store (adding, expiring, duplicates, loading broken or old files,
  migration to SQLite), search, the sensitive-text detector, shortcuts, the update logic and
  more. Every test that touches disk uses its own temporary folder (`Store::load_from(dir)`)
  and never the real data folder or Keychain.
- **Headless egui tests.** `theme::tests::a11y_check::context()` creates an `egui::Context` with
  AccessKit on. Tests run frames of a single widget or of the whole `ShelfApp` (the `test_app`
  helper in `app.rs`, on the demo data) without a window or GPU, then check the AccessKit tree.
  They cover screen-reader names, tab order, the focus ring, rows that never read a value
  aloud, and no overlap on narrow windows, at every interface size and in both languages.
- **Contrast and parity tests.** Every text and control colour pair meets WCAG AA in all six
  themes (`theme::tests::contrast`, `widgets::component_colours_reach_contrast`). The Rust
  tokens match `tokens.py`. Every visible string has a translation (`i18n_check`). Settings
  files from older versions still load.
- **Screenshot hooks.** `--screenshot <file.png>` draws any screen, dialog or state from demo
  data into a PNG and exits. It never takes focus, never touches real data and never starts
  the watcher, shortcuts or update check. The `CLIPCRAFT_*` variables that choose the screen
  are listed in [docs/dev/testing.md](docs/dev/testing.md). Use it to compare a UI change before and
  after. Every hook is read through `hooks::var` / `hooks::is_set` (`hooks.rs`), which return
  nothing unless `main` opened the gate for a `--screenshot` run. Outside such a run the hooks
  do nothing (#129). The test
  `hooks::tests::every_clipcraft_variable_is_an_option_or_behind_the_screenshot_gate` scans
  `apps/clipcraft/src/`. It fails on any direct read of a `CLIPCRAFT_*` variable that isn't a real option
  (`hooks::OPTIONS`: `CLIPCRAFT_DATA_DIR`, `CLIPCRAFT_ALLOW_REAL_DATA` and `CLIPCRAFT_STARTUP_TIMING`). It also fails on any variable not listed in
  docs/dev/testing.md.
- **Tours.** The state machine, placement and offer rules are pure and tested directly
  (`tours.rs`, `tour_ui.rs`). Headless `ShelfApp` tests start each tour at each step and check
  its anchor is drawn and the card stays off it, at two window sizes, both languages and two
  interface sizes; do each step by its own key or click and by Show me; and run each whole
  practice tour, once doing every step and once with Show me, against a real temporary data
  folder, checking afterwards that the files are the same byte for byte, the real store in
  memory is unchanged, the system vault was never reached and the clipboard counter
  (`ClipboardState::writes`) is 0. Source scans keep every practice-mode guard in place
  (`guarded_calls_stay_guarded`), every anchor registered, every wait emitted and every key
  stable. See "In-app tours" and [docs/dev/testing.md](docs/dev/testing.md#tours-and-practice-mode).
- **CI** ([.github/workflows/ci.yml](.github/workflows/ci.yml)) runs rustfmt, clippy with
  `-D warnings`, build and tests on macOS, Windows and Linux, `cargo deny`, and an MSRV
  check. A real-X11 test runs under Xvfb. The packaging workflow starts each installer once
  with `--screenshot`.

## Where to start

| You want to… | Look at |
| --- | --- |
| Add a setting | The `Settings` struct in `crates/clipcraft-model/src/settings.rs` (with `#[serde(default)]`; `store::Settings` re-exports it), its row in the matching section module of `settings_ui/`, a line in each `crates/clipcraft-i18n/locales/*.yml`, and a load test for older files. |
| Change what gets saved from the clipboard | `monitor.rs` (when) and `Store::add_text_marked` / `add_image` in `store/clips.rs` (what). |
| Change sensitive-text detection | `store::detect_sensitive` and its tests. |
| Change how something looks | The token in `theme.rs` (and `tokens.py`), or the component in `widgets.rs`. Then render before and after with `--screenshot`. |
| Add or change visible text | Write it in English inside `t("…")` or an app widget, and add the translations to `crates/clipcraft-i18n/locales/*.yml`. `cargo test` tells you what's missing. |
| Work on a screen | Its module (`history_ui.rs`, `snippets_ui.rs` and `snippets_ui/`, `secrets_ui.rs`, `settings_ui/`, `popup.rs`, `detail.rs`) and its state struct there; shared chrome is in `shell.rs`. See "State and screens". |
| Fix something on one OS | The `#[cfg(target_os = …)]` blocks in `platform.rs`, `shortcuts.rs` or `tray.rs`. Type-check Windows from macOS as described in [CONTRIBUTING.md](CONTRIBUTING.md#the-checks). |
| Add a screenshot hook | `screenshot.rs` (read it with `crate::hooks::var` or `is_set`, which work only in `--screenshot` runs), and document it in [docs/dev/testing.md](docs/dev/testing.md). |
| Add or change a tour | "Adding a tour" under "In-app tours": `tour_catalogue.rs`, the widget's `.tour_anchor(…)`, `observe(TourEvent::…)` in the action, `CATALOGUE_REV`, the tests and the four translations. |
| Add something that reaches outside the window (clipboard, files, browser, keychain) | "The guard scan, and adding a guarded call" under "In-app tours". |
| Touch the history database | `db.rs`, keeping `HistoryDb::sync` writing only changed rows, plus a test with a temporary folder. |
| Add a `clipcraft-cli` command or an MCP tool | "The control channel and AI tools" above: the `Command` and its scope in `crates/clipcraft-bridge`, the answer in `control.rs` or `ai_bridge/`, the tool's schema in `apps/clipcraft-cli/src/mcp/`, the fuzz seeds, and [docs/dev/mcp.md](docs/dev/mcp.md). |
| Change packaging or releases | [docs/release/packaging.md](docs/release/packaging.md), `scripts/`, and `.github/workflows/package.yml` / `release.yml` / `publish.yml`. |
