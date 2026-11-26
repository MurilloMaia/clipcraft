# ClipCraft

A clipboard manager for macOS, Windows and Linux, written in Rust with eframe/egui.

- Searchable clipboard history (stored locally in SQLite)
- Snippets in folders, each with its own shortcut and an optional description
- Secrets kept in the system keychain / credential store, never in the history file
- Temporary items that delete themselves
- Quick pop-up from any app (⌘⇧V on macOS), menu-bar / tray icon, global shortcuts
- Text shown as code with a formatter
- Interface in English and Portuguese

## Look

Since 0.6 the interface is the "Slate" design: a sidebar on the left (History and its
filters, Snippets and its folders, Secrets, the Settings sections), the list in the middle, a
detail panel on the right and a status bar at the bottom. Below 860 points wide, the sidebar
becomes an icon rail. There are six colour themes (Light, Dark, Midnight, Sepia, Forest, High
contrast) and a System card that follows the computer, plus six accent colours for Light and
Dark. Every pair of colours reaches WCAG AA, and a test checks this. The design, its frames
and its contrast tables are in [docs/wireframes/](docs/wireframes/README.md); for example
[History](docs/wireframes/png/01-history/01-01-history-text.png) and
[the six themes](docs/wireframes/png/11-themes/11-07-popups-all-themes.png). The
implementation spec is [docs/specs/slate.md](docs/specs/slate.md), and the check that nothing
was lost is [docs/specs/slate-audit.md](docs/specs/slate-audit.md).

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

Window and look:

- `CLIPCRAFT_SIZE=WxH` opens the window at that size in points (e.g. `760x480`; the
  minimum window size still applies).
- `CLIPCRAFT_THEME=system|light|dark|midnight|sepia|forest|high-contrast` picks the theme
  card (the sample data is dark otherwise).
- `CLIPCRAFT_ACCENT=cyan|blue|violet|emerald|amber|rose` picks the accent (Light and Dark).
- `CLIPCRAFT_FX=on|off` turns glow, glass panels and the grid on or off.
- `CLIPCRAFT_DENSITY=compact|comfortable|spacious` sets the density.
- `CLIPCRAFT_SCALE=<factor>` sets Settings → Appearance → Interface size (`0.9`, `1.0`,
  `1.15`, `1.3`).
- `CLIPCRAFT_LANG=pt` shows the interface in Portuguese.
- `CLIPCRAFT_GALLERY=1` draws the components gallery (every control in every state) instead
  of the app.

Which screen and which state:

- `CLIPCRAFT_START_TAB=snippets|secrets|settings:<section>` opens that screen (`general`,
  `appearance`, `popup`, `menu`, `types`, `exclude`, `shortcuts`, `privacy`, `advanced`,
  `about`).
- `CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets` opens History on that filter.
- `CLIPCRAFT_SEARCH=<text>` types it into the screen's search field.
- `CLIPCRAFT_SELECT=text|image|temp|secret|color|link` opens History on the first item of that
  kind.
- `CLIPCRAFT_SELECT_CODE=1` starts History, Snippets and the pop-up on the first item shown
  as code.
- `CLIPCRAFT_DEMO_ITEMS=<n>` adds `n` older plain-text items to the sample history (e.g.
  `10000`, the largest history limit), to check a long History.
- `CLIPCRAFT_EMPTY=1` starts with nothing in History, Snippets or Secrets, to check the empty
  states.
- `CLIPCRAFT_PAUSED=1` starts with saving paused.
- `CLIPCRAFT_PASTE_BLOCKED=1|open` acts as if macOS has not allowed pasting (no Accessibility
  permission), as after choosing an item without it: the History banner, Settings → General
  (with "Paste automatically" on) and About show the "Not allowed to paste yet" texts (`open`:
  the banner opened by "Fix…").
- `CLIPCRAFT_BANNER=shortcuts|tray` shows the "global shortcuts unavailable" or "tray icon
  couldn't be created" banner.
- `CLIPCRAFT_TOAST=success|info|error|undo` keeps a sample message of that kind showing.
- `CLIPCRAFT_SHOW_HINTS=1` shows the shortcut badges and the strip, as while ⌘ / Ctrl is held.
- `CLIPCRAFT_TAB=<n>` presses Tab `n` times before the picture is taken, to show the keyboard
  focus ring.

Dialogs, pop-overs, the pop-up and the welcome:

- `CLIPCRAFT_OPEN_DIALOG=clear|reset|reset-everything|secret|lower|old-items|still-running|change-value|replace-value`
  opens that dialog ("Clear history", "Restore factory settings" and its "Everything" step,
  "Save to Secrets" for the selected item when it is text, "Lower the history limit?",
  "Remove old items?", "ClipCraft is still running", "Change value…" and its "Replace the
  saved value?" question).
- `CLIPCRAFT_CHANGE_SECRET=1|confirm` opens "Change value…" on the selected secret, with
  `CLIPCRAFT_START_TAB=secrets` (`confirm`: at its "Replace the saved value?" question).
- `CLIPCRAFT_SHOW_SECRET=1` shows the selected secret's sample value.
- `CLIPCRAFT_OPEN_POPOVER=folder|folder-recording|type-shortcut` opens the Folder pop-over
  (recording its shortcut), or "Type the shortcut" in Settings → Shortcuts.
- `CLIPCRAFT_CONFIRM=delete-folder|delete-snippet|delete-secret` opens that in-place
  question.
- `CLIPCRAFT_OPEN_PICKER=1` opens "Choose apps to exclude".
- `CLIPCRAFT_OPEN_POPUP=1` opens the quick pop-up; `CLIPCRAFT_POPUP_DESC=1` starts it on a
  snippet with its description; `CLIPCRAFT_POPUP_PICTURES=small|medium|large|<points>` sets
  its picture size.
- `CLIPCRAFT_OPEN_WELCOME=1` opens the welcome, and `CLIPCRAFT_WELCOME_PAGE=1|2|3` picks the
  page.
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
