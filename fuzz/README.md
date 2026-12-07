# Fuzzing

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) (libFuzzer) targets for the code that
reads input from outside ClipCraft. Each target is a thin wrapper around a function in
[`apps/clipcraft/src/fuzz_api.rs`](../apps/clipcraft/src/fuzz_api.rs), which says what is read and what must hold for any input.

| Target            | Reads                                                                        |
| ----------------- | ---------------------------------------------------------------------------- |
| `import_snippets` | a snippets file someone imports: ClipCraft's export or backup, Clipy's XML |
| `settings_file`   | `settings.json` from any version (unknown fields, old values)              |
| `release_json`    | GitHub's `releases/latest` answer, the asset choice and the link checks    |
| `sha256sums`      | a release's `SHA256SUMS.txt`                                               |
| `minisig`         | a release's `SHA256SUMS.txt.minisig`, checked against the built-in keys    |
| `import_sources`  | a backup, or a file from Clipy (XML), Maccy (database), text, CSV or JSON   |
| `color`           | any copied text, read as a colour (HEX, RGB, HSL, names) and written back  |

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
mkdir -p /tmp/corpus-import
cargo +nightly fuzz run import_snippets /tmp/corpus-import corpus/import_snippets -- -max_total_time=120
```

On Linux the build needs the same system libraries as the app (see CONTRIBUTING.md). On ARM64
Linux the instrumented binaries are too big for GNU ld ("relocation truncated to fit:
R_AARCH64_CALL26"): install `lld` and add `RUSTFLAGS=-Clink-arg=-fuse-ld=lld` in front of the
`cargo` commands. x86_64 Linux (CI) and macOS need nothing more.

## A crash

libFuzzer saves the input under `artifacts/<target>/` and prints how to run it again
(`cargo +nightly fuzz run <target> artifacts/<target>/crash-…`). Then:

1. Fix the bug, with a unit test in the module it is in.
2. Copy the input (renamed to say what it is) into `corpus/<target>/`. The test
   `fuzz_api::tests::the_fuzz_corpora_still_pass`, run by `cargo test`, runs every file there,
   so it stays fixed.

Never put real data (your own snippets, settings or history) in the corpus: it is public.

## How the fuzz crate reaches the code

ClipCraft is a binary crate with no library target. The fuzz crate is its own package and
workspace, with its own `Cargo.lock`, whose library is ClipCraft's own `apps/clipcraft/src/main.rs`: built with
`--cfg fuzzing` (cargo fuzz sets it), `main.rs` adds the public module `fuzz_api`. So the
fuzz crate repeats ClipCraft's dependencies. Keep each dependency's version requirement,
features and default-feature setting in sync with `../apps/clipcraft/Cargo.toml`, including target-specific
entries. `fuzz_api::tests::the_fuzz_crate_matches_the_app` checks both manifests during
`cargo test`. The app's own build, `cargo deny` and the top-level `Cargo.lock` never see this folder (the three crates in `../crates` are path dependencies).
