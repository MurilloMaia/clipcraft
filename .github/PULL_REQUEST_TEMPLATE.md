<!-- Thanks for contributing! Please read CONTRIBUTING.md first. -->

## What changed and why

<!-- A short description of the change and the reason for it. -->

Closes #

## How I checked it

<!-- Commands you ran and their results. Say which systems you tested on. -->

- [ ] `cargo build --locked --all-targets` (no new warnings)
- [ ] `cargo test --locked`
- [ ] `cargo clippy --all-targets --locked -- -D warnings`
- [ ] `cargo fmt --check`
- [ ] Windows type-check: `cargo check --locked --target x86_64-pc-windows-msvc --all-targets` (see CONTRIBUTING.md)
- [ ] Linux check in Docker, if the change touches Linux-only code

## What I could not check

<!-- Anything untested, and why. -->

## Checklist

- [ ] Every new or changed visible string has a line in every file of `crates/clipcraft-i18n/locales/`.
- [ ] Logic changes have unit tests, especially anything that can delete data.
- [ ] Tests and screenshot runs use a temporary `CLIPCRAFT_DATA_DIR`, never real data or the keychain.
- [ ] User-visible changes have a line under "Unreleased" in `CHANGELOG.md`.
- [ ] No private data in screenshots, logs or test fixtures.

## Screenshots

<!-- For visible changes: before and after, rendered with --screenshot (docs/dev/testing.md).
     English and Portuguese, light and dark, at the smallest window size when it matters. -->
