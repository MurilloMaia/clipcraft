# Packaging and releases

Installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
(`cargo install cargo-packager --locked`). Its settings are in `apps/clipcraft/Cargo.toml` under
`[package.metadata.packager]`.

## macOS

`scripts/package-macos.sh` builds `dist/ClipCraft.app` and
`dist/ClipCraft_<version>_<arch>.dmg` (`UNIVERSAL=1` for Apple Silicon + Intel, `OUT_DIR=<dir>`
for another folder). It signs in
one of four modes, and logs which:

- **Developer ID** when `APPLE_SIGNING_IDENTITY` is set (plus notarization). Not set up yet
  (#55).
- Otherwise the **project's release identity** when `MACOS_SIGNING_P12_BASE64` and
  `MACOS_SIGNING_P12_PASSWORD` are set: what the release workflow uses, from its `release`
  environment. Self-signed, with a fixed designated requirement, not notarized.
- Otherwise a **local identity**, when the keychain has a code-signing identity named
  `ClipCraft Local Signing` (or `LOCAL_SIGNING_IDENTITY`).
- Otherwise **ad-hoc**.

Use the local identity for builds you install on your own Mac: macOS then keeps the
Accessibility and keychain permissions across rebuilds, which an ad-hoc build loses every
time. It is self-signed and for local builds only, and must be **trusted for code signing**
once:

```bash
security find-certificate -c "ClipCraft Local Signing" -p > cert.pem
security add-trusted-cert -r trustRoot -p codeSign -k ~/Library/Keychains/login.keychain-db cert.pem
```

macOS privacy permissions (TCC) only accept a trusted certificate, so without this step
Accessibility is still refused. The script warns and reports `local=1 trusted=0` when the
trust is missing.

If pasting is refused after the switch from ad-hoc builds: trust the certificate, run
`tccutil reset Accessibility io.github.murillomaia.clipcraft`, quit and reopen ClipCraft,
press "Ask for permission" in the app, then quit and reopen it again. If it is still refused
later, remove ClipCraft from Accessibility with − and press "Ask for permission" again.

How to make the identity, troubleshooting, and the Developer ID setup are in
[macos-signing.md](macos-signing.md).

## Windows

```bash
cargo build --release && cargo packager --release --formats nsis
```

This makes a per-user installer (no administrator rights needed) in `dist/` (`*-setup.exe`).
It is not code-signed yet ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)).

## Linux

```bash
cargo build --release && cargo packager --release --formats deb,appimage
```

The build libraries are the ones listed in [CONTRIBUTING.md](../CONTRIBUTING.md#linux) (and
in `.github/workflows/ci.yml`).

## CI and releases

- `.github/workflows/ci.yml` builds and tests on Windows and Linux, and keeps unsigned
  installers from `main` as workflow artifacts. `.github/workflows/macos.yml` ("macOS (best
  effort)") does the same for macOS on `main`, weekly and by hand: hosted macOS runners are
  often unavailable, and a job that never starts would fail `CI` even as `continue-on-error`. GitHub Actions is switched off for this
  repository at the moment, so these workflows do not run until it is turned back on.
- The version lives only in the root `Cargo.toml` (`[workspace.package]`, which the app and the crates inherit). To release, move the notes under "Unreleased" in
  [CHANGELOG.md](../CHANGELOG.md) to a new version heading, set the same version in
  `Cargo.toml`, and push a tag `v<version>`. `.github/workflows/release.yml` checks that the
  tag, `Cargo.toml` and the changelog agree, builds every installer, and **publishes** the
  GitHub release (a tag like `v1.0.0-rc.1` becomes a pre-release). The assets are uploaded
  to a draft first and the release is made public only when all of them are there:
  `ClipCraft_<version>_universal.dmg`, `ClipCraft_<version>_x64-setup.exe`,
  `ClipCraft_<version>_x86_64.AppImage`, `clipcraft_<version>_amd64.deb` and
  `SHA256SUMS.txt` (plus `SHA256SUMS.txt.minisig` and `clipcraft-<version>.intoto.jsonl`, the
  build-provenance attestation as a file, whose `.intoto.jsonl` suffix is what OpenSSF
  Scorecard looks for). The update check and updater rely on these names (the comment at the
  top of `release.yml` is the reference). Each asset has a build-provenance attestation:
  `gh attestation verify <file> --repo MurilloMaia/clipcraft` (add
  `--bundle clipcraft-<version>.intoto.jsonl` to check against the release's copy offline).
- The app icon is described in [App icon](#app-icon) below.

## App icon

The icon is drawn as SVG in `assets/icons/`, and every bitmap is generated from it:

- `clipcraft.svg` is the master: a 1024 px canvas on the macOS grid (824 px continuous-corner
  coral tile, 100 px margin, soft shadow), with a hand-inked clipboard and blue selected row.
- `clipcraft-16.svg`, `-20`, `-22`, `-24`, `-32`, `-40` and `-48` are hand-tuned versions for
  those sizes: drawn on their own pixel grid with fewer details, so nothing blurs.

After changing any of them, run:

```bash
scripts/make-icons.sh
```

It renders with resvg (a dev-dependency, so the output is the same on every system) and
writes:

| File | Sizes | Used by |
|---|---|---|
| `png/<n>.png` | 16, 22, 24, 32, 48, 64, 128, 256, 512 | Linux: cargo-packager installs each as `hicolor/<n>x<n>/apps/clipcraft.png`. The window icon and the Windows/Linux tray icon embed `256.png` (macOS) or `48.png`, and `32.png`. The icon on Settings → About draws `256.png` on macOS (the window icon again) and `48.png` or `256.png` elsewhere, whichever fits its pixel size best, so Windows and Linux also embed `256.png` |
| `clipcraft.svg` (as is) | scalable | Linux: `hicolor/scalable/apps/clipcraft.svg`, through `files` in the deb and AppImage settings |
| `clipcraft.ico` | 16, 20, 24, 32, 40, 48, 64, 256 | Windows: the NSIS installer. A tight crop of the master (no margin or shadow), BMP images below 256 px |
| `clipcraft.icns` | 16 to 1024 (7 pixel sizes) | macOS: the .app |

`apps/clipcraft/src/icon_render.rs` says which artwork makes which size. Its tests fail when a committed file
no longer matches the SVGs, so a forgotten `make-icons.sh` shows up in `cargo test`.

To check a build: `iconutil --convert iconset --output x.iconset ClipCraft.app/Contents/Resources/clipcraft.icns`
and `sips -g pixelWidth -g hasAlpha x.iconset/*`.

Not done yet:

- **macOS 26 dark and tinted icons.** These need an Icon Composer `.icon` file compiled by
  `xcrun actool` into `Assets.car` (plus `CFBundleIconName` in `Info.plist`; keep the .icns
  for macOS 11 to 15). Make the `.icon` in Icon Composer from layers of the master: the blue
  body as the background fill, and the board, rows and clip as separate SVG layers, so the
  system can draw the glass, dark (a dark body with the same board) and tinted (monochrome)
  versions itself. Then run
  `xcrun actool --compile <Resources> --app-icon ClipCraft --platform macosx --minimum-deployment-target 11.0 --output-partial-info-plist icon.plist ClipCraft.icon`
  in `scripts/package-macos.sh` after cargo-packager. On the Mac this was written on, `actool`
  failed to start (Xcode wanted `xcodebuild -runFirstLaunch`), so it could not be checked.
- **Windows .exe icon.** The executable has no icon resource, so Explorer and the Start menu
  shortcut show the generic one (the taskbar uses the window icon). Embedding `clipcraft.ico`
  needs a Windows build step (for example `embed-resource` in a `build.rs`).
