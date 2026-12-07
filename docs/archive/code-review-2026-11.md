> **Historical (2026-11-26), not maintained.** A code review of ClipCraft 0.6.0. Its findings were
> fixed or filed as issues; file names and line numbers are those of that commit (`src/…` is now
> `apps/clipcraft/src/…`). See [ARCHITECTURE.md](../../ARCHITECTURE.md) for the code as it is, and
> the [docs index](../README.md) for current documents.

# ClipCraft code review, November 2026

Reviewed: `main` at `ebf42ac` (0.6.0, about 30,600 lines of Rust before formatting, 43,400 after),
measured against the conventions of mature Rust projects (ripgrep, helix, zed, tokio, egui).
File:line references point at the `chore/code-quality` branch, after `rustfmt`, unless marked
"(main)". Items marked **Fixed** are fixed on that branch; the others link a tracking issue.

| Severity | Count | Fixed on the branch | Filed as issues |
|---|---|---|---|
| Critical | 0 | - | - |
| High | 6 | 2 | 4 |
| Medium | 10 | 5 | 5 |
| Low | 11 | 2 | 3 (in #125, #127, #131); 6 are notes |

Issues filed (labels `tech-debt`, `backlog`, project 3): #125, #126, #127, #128, #129, #130, #131.

## Summary

**Already excellent.** These are what a reviewer should notice first, and they are rarer in hobby
projects than in the tools named above:

- **The test suite tests what matters.** 300 tests (297 run on macOS, 295 on Linux, 12 to 16 s):
  i18n parity that reads the source to find untranslated literals (`i18n_check.rs`), AccessKit
  role/name checks for every screen, WCAG contrast for every theme and accent, Rust design
  tokens checked against `docs/wireframes/tools/tokens.py`, settings round-trips against a frozen
  0.4.4 `Settings`, and a frozen-schema `history.db` from an older release (`db.rs:225`).
  Time-zone tests re-run the test binary in a subprocess per zone instead of mutating `TZ`.
- **The update check is a model of a careful network call** (`update.rs`): a 10 s global
  timeout, a 1 MiB body cap, `https_only`, at most 3 redirects, a User-Agent with nothing personal,
  404 treated as "nothing published", and an allow-list for the only URLs it will ever open
  (`is_release_page`, `update.rs:29`). Its tests use a local fake server.
- **Storage design.** History in SQLite with WAL and an incremental `sync` that writes only rows
  whose fingerprint changed (`db.rs:98`); sensitive items are never written; secret values live
  only in the OS keychain; JSON files are written temp-then-rename (`store.rs:1634`).
- **Defensive text handling.** Highlighting checks char boundaries before slicing
  (`popup.rs:299`), case folding that changes byte lengths disables highlighting instead of
  panicking (`search.rs:32`), user regexes have a size limit (`search.rs:82`). There are no
  `unwrap`s on user data in non-test code other than lock unwraps (see H2).
- **Comments say why.** For example, why the paste key uses a fixed key code
  (`monitor.rs:170`), why links open through NSWorkspace and not `/usr/bin/open`
  (`platform.rs:56`). Every module but two had a `//!` doc; 86% of `pub` items have a doc comment.
- **Dependencies are lean and deliberate.** No OpenSSL on any system (native TLS on macOS and
  Windows, rustls on Linux, explained in `Cargo.toml`), `image` with only PNG, Renovate
  configured. `cargo audit`: 0 vulnerabilities.

**What a portfolio reviewer would have flagged first** (in the order they would see it):

1. `cargo fmt --check` failed with 1,597 hunks: the code had never been formatted. (H6, fixed.)
2. `cargo clippy` printed 73 warnings; no `[lints]`, no `rust-version`. (M5, fixed.)
3. `app.rs` is 4,154 lines and `ShelfApp` has 74 fields. (H1, #125.)
4. 166 `.lock().unwrap()` calls on a shared `Mutex`. (H2, #126.)
5. `Result<_, String>` everywhere instead of typed errors. (M1, #128.)
6. CI has no lint, format, licence or MSRV gate. (M6, #130.)

---

## Findings

### High

**H1. `app.rs` and `ShelfApp` are a god object.** `src/app.rs` (4,154 lines); `ShelfApp`
at `app.rs:599` (74 fields).
*What:* one struct holds the UI state of every screen, the dialogs, the pop-up, shortcut
recording and the shared `Arc<Mutex<Store>>`; 15 `impl ShelfApp` blocks across 13 modules extend
it. `self.store.lock()` is called 105 times from UI modules (52 in `app.rs`). Five more files are
past 2,400 lines (`settings_ui.rs` 3,599, `widgets.rs` 3,468, `theme.rs` 3,081, `store.rs` 3,062,
`popup.rs` 2,526).
*Why:* every screen can read and change every other screen's state, so ownership is by
convention; a screen cannot be tested without building the whole app; review diffs are hard to
scope. This is the first thing a maintainer of zed or helix would ask to change.
*Fix:* group state into per-screen structs owned by `ShelfApp`, give each screen a
`ui(&mut self, ui, &mut AppCtx)` entry point, split `app.rs` into `app/{mod,hotkeys,window,hooks}.rs`,
and consider a library crate for the non-UI modules. Incremental, one group per PR: **#125**.

**H2. A panic while the store is locked brings the whole app down.** 166 `.lock().unwrap()`
calls, 140 on `Arc<Mutex<Store>>`; e.g. `monitor.rs:29`, `app.rs:1908`, `update.rs:291`.
*What:* `std::sync::Mutex` is poisoned when a thread panics while holding it; every later
`.lock().unwrap()` then panics.
*Why:* one panic on the clipboard-watcher thread (say, in `add_image` on an odd payload) poisons
the store; the UI thread panics on its next frame, and `before_quit` (`app.rs:1169`) cannot save.
*Fix:* a `lock()` helper using `unwrap_or_else(PoisonError::into_inner)`, or `parking_lot::Mutex`;
then enable `clippy::unwrap_used` for non-test code: **#126**.

**H3. Disk, Keychain and clipboard work happens under the store lock, on the UI thread.**
`app.rs:1905-1912`, `monitor.rs:28-63`, `store.rs:926` (called from `app.rs:1352`).
*What:* `ShelfApp::logic` calls `Store::save()` every 2 s with the lock held; `save()` syncs SQLite
and rewrites `snippets.json`, `settings.json` and `secrets.json` in full even when only the
history changed. The watcher holds the same lock across `save()`, `cb.get_text()`/`cb.clear()`
and `platform::clipboard_marks()`. `read_secret` reads the OS keychain, which can block on a
system prompt, with the lock held from the UI.
*Why:* any slow disk, keychain prompt or clipboard owner stalls rendering and the other thread.
egui redraws on input, so a stall is visible as a frozen window.
*Fix:* snapshot under the lock and do I/O outside it; a dirty flag per file; read secrets outside
the lock: **#126**.

**H4. Hashes saved to disk come from `DefaultHasher`, whose algorithm may change.**
`store.rs:19` (`hash_text`), `store.rs:37` (`hash_image`), `secrets.rs:28` (`fingerprint`); stored
in `Clip.hash` (`store.rs:82`, every `history.db` row) and `SecretMeta.fp` (`secrets.rs:23`).
*What:* the standard library says `DefaultHasher`'s algorithm "is subject to change".
*Why:* after a toolchain update that changes it, copies of existing items come back as
duplicates and plain copies of saved secrets stop being recognised (a silent privacy
regression: tests compute both sides with the same compiler, so none would fail).
*Fix:* a fixed algorithm (`siphasher` SipHash-1-3 with fixed keys, or `blake3::keyed_hash` for the
secret fingerprint), a schema version in the `meta` table to recompute on load, and a test that
pins the hash of a fixed input: **#127**.

**H5. An unreadable data file was silently replaced by defaults.** **Fixed.**
(main) `store.rs:684-725`; now `store.rs:708` (`load_from`) and `store.rs:1616` (`read_or_set_aside`).
*What:* `Store::load` ignored a `snippets.json`, `secrets.json`, `settings.json` or (fallback)
`history.json` that failed to parse, and the next save, two seconds later, wrote an empty list or
the defaults over it.
*Why:* a truncated file (crash mid-write in an older version, a full disk) or one bad hand edit
lost every snippet or every secret's name for good. With `secrets.json` gone, `next_id` can also
fall below the ids still in the keychain, so a new secret can reuse an id and overwrite an old
value. Setting the file aside keeps the names recoverable; the id reuse itself is part of #127's
migration work.
*Fix (done):* a file that exists but does not parse is renamed to `<name>.unreadable-<secs>` and
logged; valid and missing files behave as before. Test:
`unreadable_files_are_kept_aside_not_overwritten`.

**H6. The code had never been through `rustfmt`.** **Fixed.**
*What:* `cargo fmt --check` reported 1,597 hunks in 35 files. No `rustfmt.toml` setting gets close
to the existing style (the best, `max_width = 120` with `use_small_heuristics = "Max"`, still
leaves 732 hunks), so the default style is used and no config file is needed.
*Why:* unformatted code is the first thing a reviewer sees; it also makes every later diff noisy.
*Fix (done):* one formatter-only commit (`55fdf0c`), listed in `.git-blame-ignore-revs` so
`git blame` and GitHub skip it.

### Medium

**M1. Errors are `String`s.** 19 functions return `Result<_, String>`, e.g. `secrets.rs:116`
(`Vault::set`), `store.rs:844` (`add_secret`), `importer.rs`, `code.rs`, `tray.rs`.
*Why:* callers can only match on text; the source chain is lost; translation of error messages is
scattered. *Fix:* a `thiserror` enum per area (`VaultError`, `ImportError`, `StoreError`) with
`#[from]` conversions; one place maps them to translated messages: **#128**.

**M2. Write failures are dropped, and the temp file is not synced.** `store.rs:1634`
(`write_json` ignores both the write and the rename error), `settings_ui.rs:2441` ("Export
history…" does `let _ = std::fs::write(path, b)`, so a failed export looks like a success; the
backup and snippet exports do report errors).
*Why:* a full disk or read-only folder loses changes silently. Without `sync_all` before the
rename, a power cut can leave an empty file on some file systems.
*Fix:* return `io::Result` from `write_json`, keep `dirty` set on failure so the next tick
retries, show one toast; `sync_all` off the UI thread: **#128**.

**M3. Some review hooks are active in normal sessions.** `app.rs:840` (`CLIPCRAFT_START_TAB`),
`app.rs:864` (`CLIPCRAFT_LANG`), `app.rs:868` (`CLIPCRAFT_OPEN_WELCOME`), `app.rs:872`
(`CLIPCRAFT_TEST_RECORD`, which also makes the macOS key monitor `exit(0)`, `shortcuts.rs:305` and `shortcuts.rs:407`),
`app.rs:876` and `app.rs:879` (`OPEN_POPUP`, `OPEN_PICKER`), `popup.rs:356` (`POPUP_DESC`),
`theme.rs:1531` (`SHOW_HINTS`).
*Why:* not a security issue (the environment is the person's), but test hooks that change a
real session are surprising, and the reads are spread across seven files with no single list.
Most other hooks are correctly gated on `--screenshot`, as is all sample data.
*Fix:* one `ReviewHooks` struct read in `main` only with `--screenshot`, same variable names and
values: **#129**.

**M4. Regex and Mixed search compile a regex per item, per frame.** `search.rs:79`, called per
item from `app.rs:2098`, `popup.rs:564-568`, `snippets_ui.rs:1633-1635`, and per drawn row from
`popup.rs:293`.
*Why:* with a long history and a query in Regex or Mixed mode, thousands of compilations per
frame while typing. *Fix:* a `Query` compiled once when the text or mode changes: **#131**.

**M5. 73 clippy warnings; no `[lints]`, no MSRV.** **Fixed.**
*What:* default clippy on macOS: 56 `collapsible_if`, 4 `type_complexity`, 3
`doc_lazy_continuation`, 2 `unnecessary_sort_by`, and one each of `int_plus_one`,
`manual_is_multiple_of`, `manual_checked_ops`, `identity_op`, `single_range_in_vec_init`,
`needless_borrow`, `question_mark`, `unnecessary_get_then_check`; 4 more in Linux-only code.
*Fix (done):* all fixed; `[lints]` table in `Cargo.toml:12` (see Tooling); `rust-version = "1.95"`.

**M6. CI has no quality gates and runs with default token rights.** `.github/workflows/ci.yml`.
*What:* no `fmt`/`clippy`/`cargo deny`/`cargo audit`/MSRV jobs; no top-level `permissions:` in
`ci.yml` or `package.yml`; actions pinned to moving tags (`actions/checkout@v4`,
`dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, `ci.yml:25-27`); no `timeout-minutes`.
`release.yml` already sets `permissions:` well.
*Fix:* a `lint` job, a weekly advisories run, an MSRV job on 1.95, `permissions: contents: read`,
SHA-pinned actions kept fresh by Renovate: **#130**.

**M7. `unsafe` was not linted and mostly undocumented.** **Fixed.**
`platform.rs` (AX trust checks, Win32 foreground window, cursor and monitor queries, AppKit icon
rendering), `shortcuts.rs` (the NSEvent key monitor).
*What:* 13 unsafe sites (plus two in tests); one had a `// SAFETY:` comment.
*Fix (done):* `unsafe_code = "deny"` crate-wide, `#[allow(unsafe_code, reason = "...")]` on the
seven functions that need FFI, a `// SAFETY:` comment on every block, enforced by
`clippy::undocumented_unsafe_blocks`. The two test-only sites are gone (see M8).

**M8. Tests changed the process environment while other tests read it.** **Fixed.**
(main) `db.rs:259-262`.
*What:* `old_history_json_moves_into_the_database` called `unsafe { set_var("CLIPCRAFT_DATA_DIR") }`
in the shared test process ("only this test reads it" was not true: every `ShelfApp::new` in
other tests reads `CLIPCRAFT_*` variables). Since Rust 2024 this is `unsafe` for good reason:
concurrent `setenv`/`getenv` is undefined behaviour on glibc.
*Fix (done):* `Store::load_from(dir)`; the test passes the folder directly. The time-zone test,
which ran in its own subprocess, uses it too, so no test calls `set_var` any more.

**M9. `fingerprint.key` was briefly world-readable.** **Fixed.** `secrets.rs:39-81`.
*What:* written with the default umask (usually 0644), then `chmod 0600`.
*Why:* a window in which another local account could read the key that makes secret
fingerprints unguessable. *Fix (done):* created with `OpenOptions::mode(0o600)` (`write_private`);
the old `chmod` stays for a file that already existed. Test: `a_new_key_file_is_private_and_reads_back`.

**M10. No supply-chain policy.** **Fixed (config); upstream crates remain.**
*What:* no `deny.toml`; `cargo audit` reports 0 vulnerabilities but 4 "unmaintained" notices, all
transitive: `ttf-parser` (winit → sctk-adwaita, Wayland title bar), `zvariant`, `zvariant_derive`,
`zbus_names` (eframe → AccessKit's AT-SPI bridge).
*Fix (done):* `deny.toml` (licences, advisories with `unmaintained = "all"` and the 4 notices
ignored with reasons, bans, sources). `cargo deny check`: advisories, bans, licenses, sources ok.
Drop the ignores when eframe/winit move off those crates (Renovate PRs will show it).

### Low

**L1. Everything is `pub` in a binary crate.** 1,185 lines declaring `pub` items or fields against 207 `pub(crate)`.
In a binary `pub` means `pub(crate)`, so it is harmless, but it hides which items are the real
interface of a module. Becomes enforceable with `unreachable_pub` once there is a library crate
(#125).

**L2. Release profile leaves size and speed on the table.** `Cargo.toml:157`: only
`opt-level = 3` and `strip = true`. Consider `lto = "fat"` (or `"thin"`), `codegen-units = 1` and
`panic = "abort"` (the app never catches panics), then compare binary size and start time. Not
changed here because it changes the shipped binary.

**L3. `permission_app_name` runs `ps` from `PATH`.** `platform.rs:329`. Use `/bin/ps` or
`proc_pidpath`/`sysctl` so a modified `PATH` can't pick the program. Low impact: the result is
only a display name.

**L4. The fingerprint key comes from `RandomState`, not a CSPRNG.** `secrets.rs:85`. It is
randomly seeded by the OS, but that is not its documented purpose; use `getrandom` (already in
the tree): **#127**.

**L5. A doc comment said the fingerprint key lives in the secure vault.** **Fixed.**
`secrets.rs:19-21`: it lives in `fingerprint.key` in the data folder; the comment now says so.

**L6. `--screenshot` pictures change with the clock.** Relative times and the temporary item's
countdown come from `now_secs()`, so two renders of the same commit differ (seen while checking
this branch: "32 s" vs "33 s"). Pin the clock in check pictures: **#131**.

**L7. `history.db` rows that don't parse are skipped without a word.** `db.rs:78`. They stay in
the file (not deleted), but the person never learns some history is unreadable. Log a count.
`HistoryDb::is_empty` (`db.rs:56`) also reports "empty" when the query fails; harmless today.

**L8. Quit is `std::process::exit(0)`.** `app.rs:1751`. Destructors don't run; it is safe today
because `before_quit` saves and SQLite's WAL is durable, but a future `Drop`-based cleanup
would silently not run. `ViewportCommand::Close` plus `on_exit` is the egui way.

**L9. Two main modules had no module docs.** **Fixed.** `main.rs` and `app.rs` now start with
`//!` docs describing the command line, the data layout and how the screens extend `ShelfApp`.

**L10. 30 crates appear in two or three versions.** `cargo deny check bans` (warn level): e.g.
`windows-sys` ×3, `dirs` 6 and 7 (through `auto-launch`), `objc2` 0.5 and 0.6. Mostly from GUI
dependencies; worth a look when bumping `auto-launch` and `tray-icon`.

**L11. `clippy::pedantic`: 926 warnings on main, 844 after this branch.** The remainder is
`unreadable_literal` (285, colour tables), the `cast_*` family (289, UI geometry between `f32`,
`usize` and `u8`), `doc_markdown` (84), `too_many_lines` (53). Not worth enabling as a group;
the useful part is enabled one lint at a time (see Tooling).

---

## Architecture and module boundaries

| File | Lines | Role |
|---|---|---|
| app.rs | 4,154 | `ShelfApp`, frame loop, hotkeys, tray, window commands, review hooks |
| settings_ui.rs | 3,599 | every Settings page |
| widgets.rs | 3,468 | design-system widgets (buttons, rows, fields, tiles) |
| theme.rs | 3,081 | tokens, palettes, fonts, egui style, a11y checks |
| store.rs | 3,062 | data model, settings, load/save, expiry, secrets bookkeeping |
| popup.rs | 2,526 | the quick pop-up |
| shell.rs | 2,482 | sidebar, status bar, shortcut strip |

The non-UI core (`store`, `db`, `search`, `secrets`, `importer`, `code`, `undo`, `update`) does
not depend on egui except through `egui::Context::request_repaint` in the background threads,
which is a good base for a library crate. The coupling problem is on the UI side: screens share
`ShelfApp` rather than owning state (H1), and the store is reached through a lock from 105 places
(H2, H3). Testability is nonetheless good thanks to `egui_kittest`-style frame tests
(`test_app`, `app.rs:3710`) and AccessKit tree checks; splitting state would let those run per
screen.

## Idiomatic Rust

- **Error handling:** see M1, M2. `anyhow` is not needed in an app this size; `thiserror` for
  the store, vault and importer is enough.
- **Unwraps:** non-test code has no unwrap on user data. Outside locks: one `expect` on
  thread spawn at start-up (`monitor.rs:159`, acceptable), two `last().unwrap()` in the importer
  (replaced by an index on this branch, `importer.rs:506`), one regex literal in a `OnceLock`
  (`about_ui.rs:201`, fine).
- **Ownership and cloning:** `popup_entries` clones every snippet's title, content and
  description into an `Entry` each frame (`popup.rs:544-553`); borrowing (`Entry<'a>`) or
  caching per store `version` would avoid it. `Store.images` correctly shares decoded pictures
  through `Arc`.
- **Iterators, naming:** idiomatic throughout; let-chains (edition 2024) now replace the nested
  `if let` pyramids that `collapsible_if` flagged.
- **Visibility:** L1. **Unsafe:** M7.

## Safety and robustness

- **Locking:** H2, H3. There is no lock-order deadlock risk today: each path takes the store
  lock alone, and `update::finish` (`update.rs:304`) takes the store lock and the update-state
  lock one after the other, never nested.
- **Atomic writes:** JSON files use temp + rename (good); no `fsync` (M2). SQLite uses WAL
  with `synchronous = NORMAL` (good for this use).
- **Data loss:** H5 fixed; M2 open.
- **Input validation:** imports, settings and the update answer are parsed with serde and
  checked (`is_release_page`, `parse_size` bounds, `MAX_BODY`). Clipboard text is never
  interpreted as a command.
- **Review hooks:** M3. Sample data is only used with `--screenshot`, and `--screenshot` runs
  start no watcher, no hotkeys and no update check (`app.rs:1018`).

## Security

- **Clipboard:** sensitive items (detected or marked confidential/transient) are kept in memory
  only and expire; expired secrets are wiped from the system clipboard if still there
  (`monitor.rs:42-50`); concealed/transient pasteboard types and excluded apps are honoured.
- **Keychain:** values only in the OS store under fixed names (tested,
  `secrets.rs:secure_store_names_stay_the_same`); only names and dates on disk.
- **Update check:** see Summary; no auto-download yet (#75).
- **Paths:** the data folder comes from `dirs::data_dir()` or `CLIPCRAFT_DATA_DIR`; exports go
  where the person picks; "Open folder" only opens existing non-package directories
  (`platform.rs:33`). L3 for `ps`.
- **Dependencies:** `cargo audit` 0 vulnerabilities, 4 unmaintained transitive crates (M10);
  `cargo deny` ok; licences all permissive plus MPL-2.0 (`option-ext`) and font licences
  (OFL-1.1, Ubuntu-font-1.0) from egui's default fonts.

## Tooling

| Check | main (`ebf42ac`) | this branch |
|---|---|---|
| `cargo fmt --check` | 1,597 hunks | clean, no `rustfmt.toml` needed |
| `cargo clippy --all-targets` (default) | 73 warnings (macOS), 4 more on Linux | 0, also with `-D warnings`, on macOS, Windows (cross-check) and Linux (Docker, Rust 1.100) |
| `cargo clippy -- -W clippy::pedantic` | 926 | 844 (see L11) |
| `[lints]` | none | see below |
| `rust-version` | none | 1.95 |
| `cargo audit` | 0 vulnerabilities, 4 unmaintained | same |
| `cargo deny check` | no config | advisories, bans, licenses, sources ok |

Pedantic counts by lint on main (macOS, `--all-targets`): `unreadable_literal` 285,
`cast_possible_truncation` 134, `doc_markdown` 84, `cast_precision_loss` 57, `collapsible_if` 56,
`cast_sign_loss` 49, `cast_lossless` 32, `redundant_closure_for_method_calls` 23,
`map_unwrap_or` 21, `too_many_lines` 20, `cast_possible_wrap` 17, `many_single_char_names` 15,
`struct_excessive_bools` 12, `assigning_clones` 12, `similar_names` 11, `default_trait_access` 9,
`format_push_string` 9, `single_match_else` 8, `explicit_iter_loop` 7, `assert_is_empty` 6,
`semicolon_if_nothing_returned` 5, and 34 lints with 4 or fewer.

**The `[lints]` table** (`Cargo.toml:12`): `unsafe_code = "deny"` and `unsafe_op_in_unsafe_fn`;
`clippy::all`; `allow_attributes_without_reason`, `undocumented_unsafe_blocks`, `dbg_macro`,
`todo`, `unimplemented`; and 17 pedantic lints that catch needless work or real mistakes
(`semicolon_if_nothing_returned`, `redundant_closure_for_method_calls`, `explicit_iter_loop`,
`manual_let_else`, `implicit_clone`, `match_wildcard_for_single_variants`, `ptr_as_ptr`,
`borrow_as_ptr`, `unnested_or_patterns`, `stable_sort_primitive`, `needless_for_each`, ...).
`clippy::unwrap_used` is not enabled yet: 166 lock unwraps would need the helper from #126 first.

**MSRV.** `rust-version = "1.95"`: eframe, egui, epaint and the rest of egui 0.37 declare 1.95,
the highest `rust-version` in `Cargo.lock` (next: `tray-icon` and `rfd` at 1.92), so no older
toolchain can build ClipCraft. Edition 2024 needs 1.85 and let-chains 1.88, both below. Checked by
reading every package's `rust-version` from `cargo metadata`, and with clippy's
`incompatible_msrv` lint, which flags standard-library APIs newer than `rust-version` (none
flagged). Not built with a 1.95 toolchain, which is not installed here; the MSRV CI job in #130
would close that gap.

**Workspace, features, edition.** One package, edition 2024, no features (none needed), platform
dependencies split cleanly by `cfg`. `Cargo.lock` is committed (correct for a binary).

## Tests

- **Shape:** unit tests next to the code (300), including UI frame tests driven through AccessKit,
  data-format compatibility tests, and subprocess tests for process-wide state (time zones, the
  picture-snippet round trip).
- **Speed:** 12 s on macOS, 12 to 16 s on Linux in Docker; no test is slow enough to need
  `#[ignore]` beyond the two subprocess-only ones. No render timeouts were seen in these runs.
- **Determinism:** fixed after M8 (no `set_var`). Tests write under `target/test-tmp/<name>-<pid>`,
  which keeps parallel runs apart. Check pictures are not deterministic (L6).
- **Helpers:** `theme::a11y_check::context()`, `test_app`, `Store::empty(None)` with an in-memory
  vault: good, reusable building blocks.
- **Gaps:** no test for poisoned locks (H2), no pinned-hash test (H4), no property tests for
  `search` (a good fit for `proptest`: highlight ranges always on char boundaries).

## Docs in code

All modules now have `//!` docs. About 86% of `pub` items have `///` docs (78 of 539 without),
written for a reader who doesn't know the code, often with the issue number that explains a
decision. Spec references (`spec §4.13`, `07-13`) point at `docs/specs`, which is in the repo.
Suggested next step once a library crate exists: `#![warn(missing_docs)]` on it and
`cargo doc` in CI.

## CI readiness

CI is switched off. The workflows are well organised (a reusable `package.yml`, a release
workflow with scoped `permissions:`, a real X server test for the front-app detection), but see
M6 for the gaps to close before turning it back on: **#130**.
