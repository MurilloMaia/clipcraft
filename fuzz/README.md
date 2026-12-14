# Fuzzing

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) (libFuzzer) targets for the code that
reads input from outside ClipCraft. Each target is a thin wrapper around a function that says
what is read and what must hold for any input. The targets of parsers that still need the whole
app are here in `fuzz/`, with their functions in
[`apps/clipcraft/src/fuzz_api.rs`](../apps/clipcraft/src/fuzz_api.rs). A parser that lives in a
crate has its target next to it, in that crate's own `fuzz/` folder (`crates/<name>/fuzz`): its own
cargo-fuzz crate and lockfile, outside the workspace (the root `Cargo.toml` lists `crates/*/fuzz`
under `exclude`), with the function in the crate's `fuzz_api` module (built only for `cargo fuzz`
and for the crate's tests). `clipcraft-cli` has its own the same way, in `apps/clipcraft-cli/fuzz`.

| Target             | Reads                                                                        |
| ------------------ | ---------------------------------------------------------------------------- |
| `merge_snippets`   | a snippets file someone imports, merged into a store, exported and read back (needs the `Store`) |
| `transfer_sources` | a backup, or a file from Clipy (XML), Maccy (database), text, CSV or JSON, previewed and added to a store that has items (needs the `Store`) |
| `history_search`   | what an AI tool with a history grant types as a search (any text, a pattern written to be slow or huge): nothing that may not be shared is listed, counted or found by id (needs the `Store`) |

Next to a crate:

| Target            | Folder                        | Reads                                                                       |
| ----------------- | ----------------------------- | --------------------------------------------------------------------------- |
| `decode`          | `crates/clipcraft-bridge/fuzz` | what any program of the user can send to the control channel: one request line, a stream of lines and a response, decoded, answered and written back |
| `tool_args`       | `apps/clipcraft-cli/fuzz`     | the arguments of a call to any of the MCP tools, as an AI tool sends them, turned into a bridge command (the JSON-RPC around it is `rmcp`'s) |
| `color`           | `crates/clipcraft-color/fuzz` | any copied text, read as a colour (HEX, RGB, HSL, names) and written back |
| `smart`           | `crates/clipcraft-text/fuzz`  | any copied text, read as a date, number, email address, file path or JSON, and written back |
| `settings_file`   | `crates/clipcraft-model/fuzz` | `settings.json` from any version (unknown fields, old values), saved and read back |
| `history_row`     | `crates/clipcraft-model/fuzz` | a `history.db` row or any JSON item, with its kept formatting (a deflated value is size-limited as it is unpacked), written and read back |
| `file_paths`     | `crates/clipcraft-model/fuzz` | the paths of a copy of files, one to a line: which are kept, split into folder and name, and the paste payload |
| `import_snippets` | `crates/clipcraft-import/fuzz` | a snippets file someone imports: ClipCraft's export or backup, Clipy's XML (the reading) |
| `import_sources`  | `crates/clipcraft-import/fuzz` | a backup, or a file from Clipy (XML), Maccy (database), text, CSV or JSON (the reading) |
| `chord`           | `crates/clipcraft-keymap/fuzz` | any text, read as a shortcut (`Ctrl+Alt+K`, `CmdOrCtrl+Shift+Space`) on each system, written back in the stored and the shown form |
| `filter`          | `crates/clipcraft-search/fuzz` | any text, read as the search box (`app:Safari`, `today`, `7d`, `since:2026-12-01`), in English and with translated words: the filters print and read back as themselves, a second commit finds nothing, and every moment works out without a panic |
| `release_json`    | `crates/clipcraft-update/fuzz` | GitHub's `releases/latest` answer, the asset choice and the link checks |
| `sha256sums`      | `crates/clipcraft-update/fuzz` | a release's `SHA256SUMS.txt` |
| `minisig`         | `crates/clipcraft-update/fuzz` | a release's `SHA256SUMS.txt.minisig`, checked against the built-in keys |
| `keymap`          | `crates/clipcraft-keymap/fuzz` | the `keymap` field of `settings.json` from any version (unknown actions, bad values, clashes, too many keys), on each system: it builds, and writing it back and reading it again changes nothing |

`import_snippets` and `import_sources` check what is read; what happens next needs the `Store`,
so `merge_snippets` and `transfer_sources` stay in `fuzz/`, with their own copies of the seeds. The
updater's checks (`release_json`, `sha256sums`, `minisig`) are in `clipcraft-update`, which needs no
window and no network, so they build without the app.

## Running

cargo-fuzz needs a nightly toolchain (for the sanitizer flags); any recent one works locally.
[fuzz.yml](../.github/workflows/fuzz.yml) uses a dated one, `nightly-2026-12-05`
(`FUZZ_TOOLCHAIN`), so that a broken nightly cannot fail a pull request and its build cache
keeps hitting. To move it, change the date there and here in one pull request; the run on
that pull request shows whether the new nightly builds every target. The cargo-fuzz version
is the one fuzz.yml installs:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz --version 0.13.2 --locked

cd fuzz
cargo +nightly fuzz list
# A scratch folder first: new inputs go there, the committed seeds stay as they are.
mkdir -p /tmp/corpus-merge
cargo +nightly fuzz run merge_snippets /tmp/corpus-merge corpus/merge_snippets -- -max_total_time=120
```

A target next to a crate is run the same way from that crate's `fuzz/` folder, or from the top with
`--fuzz-dir`:

```bash
cargo +nightly fuzz run --fuzz-dir crates/clipcraft-color/fuzz color /tmp/corpus-color \
  crates/clipcraft-color/fuzz/corpus/color -- -max_total_time=60
```

On Linux the build here needs the same system libraries as the app (see CONTRIBUTING.md); a
crate's fuzz crate needs nothing of the kind. On ARM64
Linux the instrumented binaries are too big for GNU ld ("relocation truncated to fit:
R_AARCH64_CALL26"): install `lld` and add `RUSTFLAGS=-Clink-arg=-fuse-ld=lld` in front of the
`cargo` commands. x86_64 Linux (CI) and macOS need nothing more.

## What CI runs

[fuzz.yml](../.github/workflows/fuzz.yml), in this order:

- **Pull requests that change code** (anything under `apps/`, `crates/` or `fuzz/`, `Cargo.toml`,
  `Cargo.lock`, or the workflow): the job "Choose the fuzz targets" picks the fuzz crates the
  change reaches, "Build the fuzz targets" compiles those, then one "Fuzz (<target>)" job per
  target runs it for 90 seconds on the committed seeds. A fuzz crate is picked when a changed
  file is in it, in the package it fuzzes, or in a crate that package depends on by path, at any
  depth; `scripts/ci-fuzz-targets.sh` reads that from the manifests with `cargo metadata`, so
  there is no list to keep. The crate here compiles the whole app under `cfg(fuzzing)`, so a
  change to the app or to any crate it uses picks it, and a red build job means the change
  broke that build. A change to the root `Cargo.toml` or `Cargo.lock`, to the workflow or the
  script, or to a file under `apps/` or `crates/` that belongs to no package a fuzz crate uses,
  picks every target. A new push cancels the older run. Documentation-only pull requests start
  no run.
- **Every Wednesday** (and by hand): every target, on `main`. This is the run that saves the
  build cache the pull requests read.
- **Not on a push to `main`** (#347): the pull request already fuzzed that tree.

## A crash

libFuzzer saves the input under `artifacts/<target>/` and prints how to run it again
(`cargo +nightly fuzz run <target> artifacts/<target>/crash-…`). Then:

1. Fix the bug, with a unit test in the module it is in.
2. Copy the input (renamed to say what it is) into `corpus/<target>/` of the fuzz folder the
   target is in. The test `fuzz_api::tests::the_fuzz_corpora_still_pass` (the targets here) or
   the crate's own `fuzz_api` test (`the_fuzz_corpus_still_passes`, `the_fuzz_corpora_still_pass`
   or `the_seed_corpus_passes`), run by `cargo test`, runs
   every file there, so it stays fixed.

Never put real data (your own snippets, settings or history) in the corpus: it is public.

## How the fuzz crate reaches the code

ClipCraft is a binary crate with no library target. The fuzz crate is its own package and
workspace, with its own `Cargo.lock`, whose library is ClipCraft's own `apps/clipcraft/src/main.rs`: built with
`--cfg fuzzing` (cargo fuzz sets it), `main.rs` adds the public module `fuzz_api`. So the
fuzz crate repeats ClipCraft's dependencies. Keep each dependency's version requirement,
features and default-feature setting in sync with `../apps/clipcraft/Cargo.toml`, including target-specific
entries. `fuzz_api::tests::the_fuzz_crate_matches_the_app` checks both manifests during
`cargo test`. The app's own build, `cargo deny` and the top-level `Cargo.lock` never see this folder (the crates in `../crates` are path dependencies).

A crate's fuzz crate is simpler: it depends on that crate and `libfuzzer-sys` only, and the crate
builds its `fuzz_api` module under `cfg(any(fuzzing, test))`. A new one is a `fuzz/` folder in the
crate (copy `crates/clipcraft-color/fuzz`), one line in the `FUZZ_TARGETS` list of
[fuzz.yml](../.github/workflows/fuzz.yml) (`{ target: <name>, dir: crates/<crate>/fuzz }`;
`fuzz_api::tests::every_fuzz_target_runs_in_the_workflow` fails without it) and its `Cargo.lock`,
which a release refreshes with the others.
