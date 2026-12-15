# Contributing to ClipCraft

Thank you for helping. Bug reports, translations, documentation, fixes and features are all
welcome. This page explains how to set up the project, what a pull request needs, and the few
rules that keep ClipCraft safe for the people who trust it with their clipboard.

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md). Security
problems go through [SECURITY.md](SECURITY.md), not public issues.

## Before you start

- **Questions:** ask in [Discussions → Q&A](https://github.com/MurilloMaia/clipcraft/discussions/categories/q-a).
  [SUPPORT.md](SUPPORT.md) says where each kind of request goes.
- **Bugs:** search the [issues](https://github.com/MurilloMaia/clipcraft/issues) first, then
  open one with the bug report form. Remove anything private from screenshots and logs: a
  clipboard manager shows what you copied.
- **Features and larger changes:** open an issue (or comment on an existing one) before you
  write a lot of code, so we can agree on the approach. The plan is in
  [ROADMAP.md](ROADMAP.md).
- **Small fixes** (typos, wording, an obvious bug) can go straight to a pull request.
- **Working with an AI coding agent?** [AGENTS.md](AGENTS.md) has the rules it follows (how to
  work, this repository's layout and checks, and how it differs from the Craft standards);
  `CLAUDE.md` points to it. People can read it as the short version of this page.
- **New to the code?** [ARCHITECTURE.md](ARCHITECTURE.md) maps the modules, the data flow and where to start.
- **Looking for a document?** [docs/README.md](docs/README.md) lists every one, by reader.

## Development setup

You need a recent stable Rust from [rustup](https://rustup.rs) (the 2024 edition; ClipCraft
needs Rust 1.100 or newer) and a C compiler, since SQLite is compiled in.

```bash
git clone https://github.com/MurilloMaia/clipcraft.git
cd clipcraft
cargo build
cargo test
```

The repository is a Cargo workspace. The app is `apps/clipcraft` (the binary `clipcraft`, built
to `target/debug/clipcraft`; `cargo build -p clipcraft` builds only it). `apps/clipcraft-cli` is
the command line that ships beside it (`clipcraft-cli`: the commands for scripts and the MCP
server for AI tools). `crates/clipcraft-*` hold the logic that needs no window (colours, links,
text transforms, picking several rows, the search modes, the data model, the snippet files, the
importers, the translations, and the protocol between the app and `clipcraft-cli`).
`cargo build`, `cargo test`, `cargo clippy` and `cargo fmt` from the root cover all of them.
[ARCHITECTURE.md](ARCHITECTURE.md#workspace-layout) says what lives where.

### macOS

Xcode Command Line Tools (`xcode-select --install`). To test pasting (Accessibility) across
rebuilds, package the app with `scripts/package-macos.sh` and a local signing identity; see
[docs/release/macos-signing.md](docs/release/macos-signing.md).

### Windows

The MSVC build tools (Visual Studio "Desktop development with C++").

### Linux

The development packages for the window, keyboard, tray and D-Bus libraries. On Debian and
Ubuntu:

```bash
sudo apt-get install pkg-config libdbus-1-dev libxkbcommon-dev libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libgl1-mesa-dev libwayland-dev
```

### Run a dev build

```bash
CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft
```

A debug build (anything without `--release`) refuses to start on your real data folder: with
`CLIPCRAFT_DATA_DIR` unset, or pointing at the real folder (symlinks and letter case are
resolved), it prints the command above to stderr and exits with status 2 before it opens any
file, the keychain, the clipboard or a window. `--screenshot <file.png>` runs on sample data and
needs no data folder. `CLIPCRAFT_ALLOW_REAL_DATA=1` lifts the guard for the owner's own debug
build, on purpose; contributors and agents never set it. Release builds are not affected.
`clipcraft --version` prints the version and exits in every build.

## Never touch your real data

ClipCraft's data folder holds your real clipboard history, and the system keychain holds your
real secrets. While developing:

- A debug build refuses to run on the real folder anyway (see "Run a dev build"), and so does a
  debug `clipcraft-cli`, but do not rely on it. Run the app only with `--screenshot <file.png>` and `CLIPCRAFT_DATA_DIR` set to a fresh
  temporary folder (see [Screenshots](#screenshots)), or point `CLIPCRAFT_DATA_DIR` at a
  throw-away folder when you start it by hand.
- Tests must use their own temporary data folder and an in-memory vault, as the existing ones
  do. A test must never read or write the real data folder or the keychain. A test that needs
  the running app (the control channel, `clipcraft-cli`, MCP) starts it with `--headless`, which
  has no window, no clipboard watcher and no keychain, and ends it again
  ([docs/dev/testing.md](docs/dev/testing.md#control-channel-and---headless)).
- Add or adjust unit tests for any logic you change, and especially for anything that can
  delete data.

## The checks

Every pull request must pass these, with no new warnings:

```bash
cargo build --locked --all-targets
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo fmt --check

# Windows type-check, from macOS or Linux (catches cfg errors that would break Windows):
rustup target add x86_64-pc-windows-msvc   # once
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 SQLITE3_LIB_DIR=$(mktemp -d) \
  cargo check --locked --target x86_64-pc-windows-msvc --target-dir target/wincheck --all-targets
```

The two `SQLITE3` variables stop the bundled SQLite from being compiled for Windows, which
needs a Windows C toolchain; the check only type-checks the Rust code. If you can't run one of
the checks, say so in the pull request.

CI also runs `cargo deny --locked check` (licences, advisories, sources) and ClipCraft's own
source rules with ast-grep: `ast-grep scan --config lint/ast-grep/sgconfig.yml apps crates`
([docs/dev/lint.md](docs/dev/lint.md)). Run them too if you have the tools.

[CI](.github/workflows/ci.yml) runs the same checks on Windows and Linux for every pull
request (macOS has its own best-effort workflow, [macos.yml](.github/workflows/macos.yml), on `main`, weekly and on pull requests that change macOS code) (pull requests from first-time contributors wait for a maintainer to approve the run).
Running them yourself first saves a round trip.
A draft pull request runs no workflow jobs at all: CI starts when you mark it "Ready for
review" and then runs on every push, so open a draft while the work is unfinished
([details](docs/dev/testing.md#draft-pull-requests)).
A docs-only pull request (Markdown, `docs/`, `site/`, issue templates; the list is in
[scripts/ci-code-changed.sh](scripts/ci-code-changed.sh)) passes CI in seconds without a build.
Each tree is tested once, in its pull request: after the merge, `main` builds the installers
but does not run the tests again when the pull request was up to date with `main`
([what CI runs, and when](docs/dev/testing.md#what-ci-runs-and-when)). So merge `main` into
your branch before it is merged, and expect the fuzz, keyring and macOS jobs only on pull
requests that change their files.

If you change a parser of outside input (the snippets importer, `settings.json`, the update
check or `SHA256SUMS.txt`, a message of the control channel, the arguments of an MCP tool), also
run its fuzz target for a minute or two: see
[fuzz/README.md](fuzz/README.md) (the targets are in `fuzz/` and next to the crate they fuzz,
`crates/*/fuzz` and `apps/clipcraft-cli/fuzz`). [fuzz.yml](.github/workflows/fuzz.yml) builds the fuzz crates a pull request's changes reach
(a change to the app, or to a crate it uses, builds the app's own; `Cargo.toml` or `Cargo.lock`
builds all), so a refactor cannot break them unnoticed, runs each of their targets for 90
seconds, and runs every target every week.

### Linux check in Docker

If you change anything that is compiled only on Linux (X11, the tray, the Linux paste path),
build and test it in a container. From the repository root:

```bash
docker run --rm -v "$PWD":/src:ro -v clipcraft-linux-target:/target -e CARGO_TARGET_DIR=/target \
  rust:1-bookworm bash -euc '
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends pkg-config libdbus-1-dev libxkbcommon-dev \
      libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev libwayland-dev \
      xvfb xauth libgl1-mesa-dri libxkbcommon-x11-0 libegl1 fontconfig fonts-noto-cjk >/dev/null
    mkdir /work && cd /src && tar --exclude=./target --exclude=./.git -cf - . | tar -xf - -C /work
    cd /work
    cargo build --locked --all-targets
    CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo test --locked
    CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=light CLIPCRAFT_SIZE=900x600 \
      xvfb-run -a -s "-screen 0 1600x1200x24" /target/debug/clipcraft --screenshot /tmp/linux.png
  '
```

The named volume `clipcraft-linux-target` keeps the build between runs. Add
`-v "$PWD/shots":/out` and save the screenshot to `/out/linux.png` to look at it.

### Faster local builds with sccache (optional)

[sccache](https://github.com/mozilla/sccache) (Apache-2.0) is a compiler cache: it keeps what
`rustc` produced for each crate on disk and hands it back when the same crate is compiled again
with the same inputs. Every git worktree has its own `target/` folder, so without it each
worktree compiles all the dependencies from scratch; with it, the second worktree's first build
reuses the first one's. It also makes a build after `cargo clean` much shorter. It is optional:
a build without it works as before, and CI does not use it (see [#347](https://github.com/MurilloMaia/clipcraft/issues/347)).

```bash
brew install sccache        # or: cargo install sccache --locked

# For one shell:
export RUSTC_WRAPPER=sccache SCCACHE_CACHE_SIZE=40G

# Or for every build, in ~/.cargo/config.toml:
#   [build]
#   rustc-wrapper = "sccache"
```

- **Where the cache lives:** on disk, in your user cache folder (on macOS
  `~/Library/Caches/Mozilla.sccache`; `sccache --show-stats` prints the path as "Cache
  location"). The default size limit is 10 GiB; `SCCACHE_CACHE_SIZE` (for example `40G`)
  changes it, and `SCCACHE_DIR` moves it. The oldest entries are dropped when the limit is
  reached. Delete the folder (after `sccache --stop-server`) to start over.
- **Is it working?** `sccache --show-stats` after a build: "Cache hits (Rust)" should grow on
  the second build of the same dependencies. `sccache --zero-stats` resets the counters. The
  first build is slower, because it also fills the cache.
- **What it does not cache:** the workspace crates themselves (cargo builds them incrementally)
  and the linking of binaries, so your own edits still compile as usual; only dependencies
  and unchanged crates are shared.
- **Do not share one `CARGO_TARGET_DIR`** between worktrees as a substitute: concurrent builds
  would wait on its lock and overwrite each other's binaries. sccache is what shares the work.
- **Parallel builds:** a cache does not make twelve builds at once fast. With several agents or
  worktrees, run at most 2 or 3 builds or test runs at a time, or limit each with
  `CARGO_BUILD_JOBS` (for example `CARGO_BUILD_JOBS=4`).

## Screenshots

`--screenshot` draws any screen, dialog or state into a PNG with sample data and exits:

```bash
CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=dark CLIPCRAFT_LANG=pt CLIPCRAFT_SIZE=760x480 \
  target/debug/clipcraft --screenshot /tmp/history-pt.png
```

Every variable (`CLIPCRAFT_START_TAB`, `CLIPCRAFT_OPEN_DIALOG`, `CLIPCRAFT_OPEN_POPUP`,
`CLIPCRAFT_GALLERY` and many more) is listed in [docs/dev/testing.md](docs/dev/testing.md).

For a visible change, render it before and after, in English and one other language, in a light and a
dark theme, and at the smallest window size, look at the pictures yourself, and attach them to
the pull request. Keep them out of the repository (`/shots/` is ignored).

## Translations: every visible string needs every language

The interface is written in English and translated to Portuguese (Brazil), Spanish, German,
French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian and Russian. Each language is one file in `crates/clipcraft-i18n/locales/` (`pt-BR.yml`, `es.yml`, `de.yml`, `fr.yml`, `it.yml`, `nl.yml`, `pl.yml`, `tr.yml`, `sv.yml`, `uk.yml`, `ru.yml`).
A line is the English text in double quotes, which is the key, then the translation:

```yaml
"Clear history": "Verlauf löschen"
```

- Put visible text through `t("…")`, `tf("…", &[…])` or `tn(…)` from `crates/clipcraft-i18n` (the app's `crate::i18n` re-exports it), or the
  app's own widgets that translate their text. Don't pass a literal straight to egui
  (`ui.label("…")`).
- Add a line for each new or changed English string to **every** file in `crates/clipcraft-i18n/locales/`, then run
  `cargo test write_i18n_template -- --ignored` to refresh `crates/clipcraft-i18n/i18n/template.yml`.
- Keep every `{}` where it belongs in the sentence; the app fills it in. A key written
  `"context|text"` is the same English word shown in two places that need different words.
- Sentences that differ per system use `theme::per_os("mac sentence", "other sentence")`;
  both need an entry.
- `apps/clipcraft/src/i18n_check.rs` enforces this: a test fails for any visible literal without an entry in
  any language, for an entry that is no longer used, for a repeated key and for `{}` that do not
  match the English.
- Follow the word choices at the top of each file (for example, "Secrets" and "Snippets" stay in
  English, and excluding apps is "Ignorar apps" in Portuguese). Spanish, German and French follow
  the glossary in [GLOSSARY.md](crates/clipcraft-i18n/i18n/GLOSSARY.md), taken from the clipboard managers Maccy
  and Clipy, so the words match what their users already know.

### Add a language

Five steps. Only one place in the Rust code lists languages.

1. **Copy the template.** `cp crates/clipcraft-i18n/i18n/template.yml crates/clipcraft-i18n/locales/<tag>.yml`, where `<tag>` is the language
   tag (`it`, `nl`, `pt-PT`, `zh-Hans`). Languages written in the Latin, Cyrillic or Greek
   script work with the bundled font (a subset of Inter that keeps those three scripts; a test in
   `apps/clipcraft/src/fonts/tests.rs` checks every character of every language file); a language
   with a character the font lacks needs the ranges of `scripts/make-inter-fonts.sh` extended
   first, with the size cost in the pull request. Japanese, Chinese and Korean are drawn with the
   system's own fonts instead (#266): `drawn_by_the_system` in `apps/clipcraft/src/fonts/tests.rs` lists their characters, a
   test checks that the system's fonts draw them (on Linux, install `fonts-noto-cjk`), and
   `fonts::han_locale` names the language whose Han forms they take. Right-to-left languages
   need layout work first and are not accepted yet.
2. **Translate every line.** Fill each `""` with the translation, in plain, short words. Read
   [GLOSSARY.md](crates/clipcraft-i18n/i18n/GLOSSARY.md) and `crates/clipcraft-i18n/locales/pt-BR.yml` for the vocabulary, and write a
   few comment lines at the top of your file about the choices you made. Do not change a key.
3. **Add one line to `translated_languages!` in `crates/clipcraft-i18n/src/lib.rs`:** the variant name (also what
   `settings.json` stores, so it never changes), the code for `CLIPCRAFT_LANG`, the file's tag,
   the language in its own words (the picker shows it), its English name (the picker's search
   finds a language by it), the first part of the system locale it answers to, and how it
   counts, a `Plural` rule (`OneOther` for most, `ZeroOne` for French, whose 0 is singular,
   `OneFewMany` for Polish, `OneFewManyEast` for Ukrainian and Russian). A language with another rule needs a new `Plural` case and a
   test of its numbers (CLDR has the rules). Polish, Ukrainian and Russian have a third text for 2 to 4: add a line
   `"few|{} files": "{} pliki"` after each plural text, as GLOSSARY.md describes; the tests
   list the counts and fail on a missing one. The picker sorts itself: do not place the line
   by alphabet.
4. **Run the checks.** `cargo test` fails on any untranslated, repeated or empty line, on
   placeholders that do not match, and on window layouts that overflow in your language. Fix the
   words that do not fit (shorter is better) rather than the layout.
5. **Look at it.** Render the narrow window and the main screens with `--screenshot`, in your
   language, and read them for clipped text (the commands are in [docs/dev/testing.md](docs/dev/testing.md);
   `CLIPCRAFT_LANG=<code>`). Attach a few pictures to the pull request and say that you are a
   native speaker (or who reviewed it). Keep the pictures out of the repository.

## Changing the database schema

`history.db` carries its schema version in `PRAGMA user_version`, and `apps/clipcraft/src/db.rs` lists the
steps in `MIGRATIONS`. To change the schema:

- Append a new `(version, fn)` with the next number. Never edit, reorder or renumber a step
  that has been released: databases out there are already past it.
- The step gets a `&Transaction`; `HistoryDb::open` runs every pending step and sets
  `user_version` in that same transaction, and commits it only if every row then loads, so a
  failing step (or rows that wouldn't load) leaves the file unchanged. Don't commit or change the
  journal mode inside a step.
- Read rows through a type frozen inside the step (like `frozen_v2` for step 2), never through
  `Clip` or another type that will keep changing, and keep every field you don't change as
  it is.
- There are no down migrations. An older build refuses a newer database and doesn't write it.
- Add a test in `db.rs` that builds a database at the previous version with raw SQL, opens it,
  and checks the data survived.
- If the change affects what Export or the backup writes, Import must still read the older
  files: add a test that imports one.

See "Persistence and the data files" in ARCHITECTURE.md.

## Design system

ClipCraft's interface is the "Slate" design: a sidebar on the left (History and its filters,
Snippets and its folders, Secrets, the Settings sections), the list in the middle, a detail
panel on the right and a status bar at the bottom. Below 860 points wide, the sidebar becomes
an icon rail.

- The design, every frame, and the contrast tables: [docs/wireframes/](docs/wireframes/README.md);
  for example [History](docs/wireframes/png/01-history/01-01-history-text.png) and
  [the six themes](docs/wireframes/png/11-themes/11-07-popups-all-themes.png).
- The implementation spec: [docs/specs/slate.md](docs/specs/slate.md). The check that nothing
  was lost in the redesign is kept in the archive
  ([slate-audit](docs/archive/slate-audit-2026-11.md)).
- Colours, type, sizes and themes live in `apps/clipcraft/src/theme.rs`; the shared controls in
  `apps/clipcraft/src/widgets.rs`. `CLIPCRAFT_GALLERY=1` draws every control in every state.
- Use the theme's tokens, never hard-coded colours. Every text and control colour pair must
  meet WCAG AA in all six themes, and a test checks this.
- Hand-drawn controls need a screen-reader name and a visible focus ring. Text is never
  smaller than 11 points, and click targets never smaller than 32 points.

## Pull requests

- Branch from `main` with a short descriptive name, such as `fix/search-backspace` or
  `feat/snippet-search`.
- Keep a pull request to one topic. Write small commits with clear messages in English, in
  the imperative ("Keep picture snippets through export").
- Fill in the pull request template: what changed and why, how you checked it (commands and
  results), what you could not check, and screenshots for visible changes.
- Add one `Closes #<n>` line for each issue the pull request fixes.
- Add a line under "Unreleased" in [CHANGELOG.md](CHANGELOG.md) for anything a user would
  notice, written for users rather than developers.
- Don't change the version in `Cargo.toml`; that happens at release time
  ([docs/release/packaging.md](docs/release/packaging.md)).
- A maintainer reviews and merges.

## License

ClipCraft is dual licensed under the [MIT License](LICENSE-MIT) and the
[Apache License, Version 2.0](LICENSE-APACHE). Unless you explicitly state otherwise, any
contribution intentionally submitted for inclusion in ClipCraft by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any additional terms or
conditions.
