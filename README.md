# ClipCraft

A clipboard manager for macOS, Windows and Linux, written in Rust with eframe/egui.

- Searchable clipboard history (stored locally in SQLite)
- Snippets in folders, each with its own shortcut and an optional description
- Secrets kept in the system keychain / credential store, never in the history file
- Temporary items that delete themselves
- Quick pop-up from any app (⌘⇧V on macOS), menu-bar / tray icon, global shortcuts
- Text shown as code with a formatter
- Interface in English and Portuguese

## Status

See [CHANGELOG.md](CHANGELOG.md) for versions. Built and used day to day on macOS (Apple Silicon). Windows and Linux
builds are checked by CI only.

## Building

```bash
cargo build --release
cargo test
```

## Packaging

Installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
(`cargo install cargo-packager --locked`); its settings are in `Cargo.toml` under
`[package.metadata.packager]`.

- macOS: `scripts/package-macos.sh` builds `dist/ClipCraft.app` and
  `dist/ClipCraft_<version>_<arch>.dmg` (`UNIVERSAL=1` for Apple Silicon + Intel). It signs
  in one of three modes, and logs which: **Developer ID** when `APPLE_SIGNING_IDENTITY` is set
  (plus notarization; for builds others use), else a **local identity** when the keychain has
  a code-signing identity named `ClipCraft Local Signing` (or `LOCAL_SIGNING_IDENTITY`), else
  **ad-hoc**. Use the local identity for builds you install on your own Mac: macOS then keeps
  the Accessibility and keychain permissions across rebuilds, which an ad-hoc build loses every
  time. It is self-signed and for local builds only, and must be **trusted for code signing**
  once (`security add-trusted-cert -r trustRoot -p codeSign -k ~/Library/Keychains/login.keychain-db cert.pem`,
  with `cert.pem` from `security find-certificate -c "ClipCraft Local Signing" -p > cert.pem`):
  macOS privacy permissions (TCC) only accept a trusted certificate, so without it
  Accessibility is still refused. The script warns and reports `local=1 trusted=0` when this is
  missing. If pasting is refused after the switch from ad-hoc builds: trust the certificate,
  run `tccutil reset Accessibility io.github.murillomaia.clipcraft`, quit and reopen
  ClipCraft, press "Ask for permission" in the app, then quit and reopen it again. If it is
  still refused later, remove ClipCraft from Accessibility with − and press "Ask for
  permission" again. How to make the identity, troubleshooting, and the Developer ID
  setup are in [docs/macos-signing.md](docs/macos-signing.md).
- Windows: `cargo build --release && cargo packager --release --formats nsis` makes a
  per-user installer in `dist/` (`*-setup.exe`).
- Linux: `cargo build --release && cargo packager --release --formats deb,appimage`
  (build libraries: see `.github/workflows/ci.yml`).
- CI (`.github/workflows/ci.yml`) builds and tests on all three systems and keeps unsigned
  installers from `main` as workflow artifacts.
- Releases: the version lives only in `Cargo.toml`. Update `CHANGELOG.md`, then push a tag
  `v<version>`; `.github/workflows/release.yml` builds every installer and attaches them to a
  draft GitHub release.
- The app icon is drawn in `src/app_icon.rs`; `scripts/make-icons.sh` regenerates
  `assets/icons/` from it.

`--screenshot <file.png>` renders the window with sample data, saves the PNG and exits
without taking focus. For tests, `CLIPCRAFT_DATA_DIR` points the app at a throw-away data
folder (other `CLIPCRAFT_*` variables, such as `CLIPCRAFT_START_TAB`, drive the
screenshot checks). These are read only with `--screenshot`:

- `CLIPCRAFT_SIZE=WxH` opens the window at that size in points (e.g. `760x480`; the
  minimum window size still applies).
- `CLIPCRAFT_THEME=light|dark` picks the theme (the sample data is dark otherwise).
- `CLIPCRAFT_SCALE=<factor>` sets Settings → Appearance → Interface size (`0.9`, `1.0`,
  `1.15`, `1.3`).
- `CLIPCRAFT_DEMO_ITEMS=<n>` adds `n` older plain-text items to the sample history (e.g.
  `10000`, the largest history limit), to check a long History.
- `CLIPCRAFT_SELECT=text|image|temp|secret` opens History on the first item of that kind
  (plain text, a picture, a temporary item, a secret).
- `CLIPCRAFT_EMPTY=1` starts with nothing in History, Snippets or Secrets, to check the empty
  states.
- `CLIPCRAFT_OPEN_DIALOG=clear|reset|secret` opens "Clear history", "Restore factory
  settings" or "Save to Secrets" (for the selected item when it is text, so it can be combined
  with `CLIPCRAFT_SELECT=text`).
- `CLIPCRAFT_CHANGE_SECRET=1|confirm` opens "Change value…" on the selected secret, with
  `CLIPCRAFT_START_TAB=secrets` (`confirm`: at its "Replace the saved value?" question).
- `CLIPCRAFT_PAUSED=1` starts with saving paused.
- `CLIPCRAFT_PASTE_BLOCKED=1` acts as if macOS has not allowed pasting (no Accessibility
  permission), as after choosing an item without it: the History banner, Settings → General
  (with "Paste automatically" on) and About show the "Not allowed to paste yet" texts.
- `CLIPCRAFT_SELECT_CODE=1` starts History, Snippets and the pop-up on the first item shown
  as code.
- `CLIPCRAFT_TAB=<n>` presses Tab `n` times before the picture is taken, to show the keyboard
  focus ring (e.g. `3` on History is the third filter chip).
- `CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking` shows that update-check state in
  Settings → About and the quiet indicators (the dot on Settings and beside About), with no
  network: a newer 0.5.0 with sample notes, up to date, a check you asked for that failed,
  nothing published yet (404), or a check still running. Use it with
  `CLIPCRAFT_START_TAB=settings:about`. The app never checks for updates during a
  `--screenshot` run.

## Data

History, snippets and settings live in a `ClipCraft` folder in the user's data
directory (`~/Library/Application Support/ClipCraft` on macOS). Secrets live in the
system keychain under the service name `ClipCraft`.

## Updates

Once a day, ClipCraft sends one HTTPS request to this repository's GitHub Releases to see
whether a newer version is out. It sends no personal data. You can switch this off in
Settings → Privacy & secrets. See [docs/updates.md](docs/updates.md).

## License

Licensed under either of the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.

### Bundled fonts

`assets/fonts/` holds subsets of third-party fonts built into the app: Inter, the interface
font, on every system (made by `scripts/make-inter-fonts.sh`), and small symbol subsets on Linux
and Windows so that symbols such as ⌘ ↑ ✕ draw there (made by `scripts/make-symbol-fonts.sh`).
They keep their own licenses, not the ones above:

- `inter-regular.otf`, `inter-medium.otf`, `inter-semibold.otf`: Inter, by The Inter Project
  Authors ("Inter" is a trademark of Rasmus Andersson), cut down to Latin and the symbols the app
  uses. SIL Open Font License 1.1. See [LICENSE-Inter.txt](assets/fonts/LICENSE-Inter.txt).

- `symbols-dejavu.ttf`: DejaVu Sans, by the DejaVu fonts team, based on Bitstream Vera, with
  glyphs from Arev by Tavmjong Bah. Bitstream Vera and Arev licenses; DejaVu changes are in
  the public domain. See [LICENSE-DejaVu.txt](assets/fonts/LICENSE-DejaVu.txt) (DejaVu's own
  LICENSE file).
- `symbols-noto2.ttf`, `symbols-notomath.ttf`, `symbols-notoemoji.ttf`: Noto Sans Symbols 2,
  Noto Sans Math and Noto Emoji, by Google. SIL Open Font License 1.1. See
  [LICENSE-Noto.txt](assets/fonts/LICENSE-Noto.txt).
