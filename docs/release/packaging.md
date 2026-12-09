# Packaging and releases

Installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
(`cargo install cargo-packager --locked`). Its settings are in `apps/clipcraft/Cargo.toml` under
`[package.metadata.packager]`.

## macOS

`scripts/package-macos.sh` builds `dist/ClipCraft.app` and
`dist/ClipCraft_<version>_<arch>.dmg` (`UNIVERSAL=1` for Apple Silicon + Intel, `OUT_DIR=<dir>`
for another folder). It signs in one of four modes, first match wins, and logs which:
Developer ID (not set up yet, #55), the project's release identity (what the release workflow
uses), a local identity for builds you install on your own Mac, or ad-hoc.

[macos-signing.md](macos-signing.md) is the reference for all four: the variables each one
reads, how to make and trust the local identity (so macOS keeps the Accessibility and keychain
permissions across rebuilds), how to check a build, and what to do when pasting is refused.

## Windows

```bash
cargo build --release && cargo packager --release --formats nsis
```

This makes a per-user installer (no administrator rights needed) in `dist/` (`*-setup.exe`).
It is not code-signed ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)).

## Linux

```bash
cargo build --release && cargo packager --release --formats deb,appimage
```

The build libraries are the ones listed in [CONTRIBUTING.md](../../CONTRIBUTING.md#linux) (and
in `.github/workflows/ci.yml`).

## The command line in every package

Every package also carries the command line, `clipcraft-cli` (`apps/clipcraft-cli`): it is the
second entry of `binaries` in `apps/clipcraft/Cargo.toml`, so cargo-packager puts it next to the
app: `Contents/MacOS/clipcraft-cli` in the .app (a universal binary, signed before the app with
the same certificate and the hardened runtime, under its own identifier
`io.github.murillomaia.clipcraft.cli`), the install folder on Windows (not on the `PATH`),
`/usr/bin/clipcraft-cli` in the .deb, and `usr/bin/clipcraft-cli` in the AppImage. It adds no
release asset, so `SHA256SUMS.txt`, its signature and the attestations cover it through the
installers. `package.yml` checks it is there and runs `clipcraft-cli --help` on each system.

## CI and releases

- `.github/workflows/ci.yml` builds and tests on Windows and Linux, and keeps unsigned
  installers from `main` as workflow artifacts. `.github/workflows/macos.yml` ("macOS (best
  effort)") does the same for macOS on `main`, weekly and by hand: hosted macOS runners are
  often unavailable, and a job that never starts would fail `CI` even as `continue-on-error`.
  A push to `main` that changes code always builds the installers, also when its tests are
  not run again because the tree passed in its pull request
  ([what CI runs, and when](../dev/testing.md#what-ci-runs-and-when)).
- The version lives only in the root `Cargo.toml` (`[workspace.package]`, which the app and
  the crates inherit; `scripts/version.sh` prints it). The release steps are at the top of
  [CHANGELOG.md](../../CHANGELOG.md). Pushing the tag `v<version>` starts
  `.github/workflows/release.yml`, which checks that the tag, `Cargo.toml` and the changelog
  agree, builds every installer, and **publishes** the GitHub release (a tag like
  `v1.0.0-rc.1` becomes a pre-release). The assets are uploaded
  to a draft first and the release is made public only when all of them are there:
  `ClipCraft_<version>_universal.dmg`, `ClipCraft_<version>_x64-setup.exe`,
  `ClipCraft_<version>_x86_64.AppImage`, `clipcraft_<version>_amd64.deb` and
  `SHA256SUMS.txt` (plus `SHA256SUMS.txt.minisig` and `clipcraft-<version>.intoto.jsonl`, the
  build-provenance attestation as a file, whose `.intoto.jsonl` suffix is what OpenSSF
  Scorecard looks for). The update check and updater rely on these names (the comment at the
  top of `release.yml` is the reference). Each asset has a build-provenance attestation:
  [README → Verifying downloads](../../README.md#verifying-downloads) shows how to check it.
  How `SHA256SUMS.txt` is signed, and how the keys are kept and rotated, is in
  [updates.md](../user/updates.md#release-signing-keys).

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
| `clipcraft.icns` | 16 to 1024 (7 pixel sizes) | macOS: the .app. Laid out as Apple's `iconutil` writes it: the 16 and 32 px images are ARGB (`ic04`, `ic05`), the larger ones PNG. macOS reads those two types only as ARGB, and showed a PNG there as coloured noise |

`apps/clipcraft/src/icon_render.rs` says which artwork makes which size. Its tests fail when a committed file
no longer matches the SVGs, so a forgotten `make-icons.sh` shows up in `cargo test`.

The default menu-bar / tray icon depends on the system. On Windows and Linux it is the colour app
icon, the hand-tuned `png/48.png`. On macOS it is the monochrome ClipCraft mark
(`tray/clipcraft-mark.svg` rendered to `tray/clipcraft-mark.png`, 44 px with a solid clipboard 42 px tall, black with transparency:
its clip in a notch, the selected row and two text lines cut out; a template image macOS tints). The colour icon
on macOS, a choice in Settings → Menu bar, is `tray/clipcraft-mac-44.png` (44 px, a 36 px tile of
the 48 px artwork centred with a clear margin, no Dock margin or shadow; shown at 22 pt, not a
template image). `make-icons.sh` writes both PNGs, and the same test checks them (the mark's SVG
uses masks, which resvg crops to whole pixels, so `icon_render::tray_mark` draws it at 4x and
averages down). The other marks, chosen in Settings → Menu bar, are monochrome: `apps/clipcraft/src/tray.rs` draws them (template images that macOS
tints, a blue mask elsewhere).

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
