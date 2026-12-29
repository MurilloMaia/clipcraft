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

Fedora, openSUSE and RHEL-like systems (#305): `scripts/package-rpm.sh dist/clipcraft_<version>_amd64.deb`
turns the `.deb` into `dist/clipcraft-<version>-1.x86_64.rpm`. The Linux job of `package.yml`
does this after the `.deb` passed its checks, then installs, starts and removes the `.rpm` in a
Fedora container. The `.rpm` has the `.deb`'s files plus the two licences, so the two packages
cannot drift apart. The package's settings are in
[packaging/rpm/clipcraft.spec](../../packaging/rpm/clipcraft.spec). It needs `rpmbuild` (on
Ubuntu and Debian, `sudo apt-get install rpm`) and `dpkg-deb`, and downloads nothing.

- rpmbuild finds the libraries the programs link against itself. The ones winit and eframe open
  at run time are listed in the spec by library name (`libxkbcommon.so.0()(64bit)`), not by
  package, so the same `.rpm` installs on Fedora and openSUSE.
- A pre-release `0.25.0-rc.1` becomes `0.25.0~rc.1`, which rpm sorts before `0.25.0`.
- The `.rpm` is not signed with GPG: `dnf install ./clipcraft-….rpm` installs it as it does any
  local file, and `zypper install --allow-unsigned-rpm` on openSUSE. The release's signed
  `SHA256SUMS.txt` covers it like every other installer.
- The updater announces a new version to an `.rpm` install but does not install it: it handles the
  AppImage and a `.deb` only (`update_install.rs`, `kind_for`).
- Tested in Docker on the 0.24.0 `.deb`: built in `ubuntu:22.04` (the release runner), then
  `rpmlint` (no errors), `dnf install`, `--screenshot` under Xvfb and `dnf remove` in Fedora 45.
  On openSUSE Tumbleweed it installs and every dependency resolves; in a container the window
  did not open (wgpu found no GL adapter under Xvfb). The program is the `.deb`'s, so this points
  to the container's graphics drivers, not the package; it was not checked on an openSUSE desktop.

Flathub and the Snap Store are evaluated in [linux-stores.md](linux-stores.md).

Arch Linux: `packaging/aur/clipcraft-bin/` holds the AUR package `clipcraft-bin`, which
repackages the release's `.deb` (#305). How to update, test and publish it is in
[packaging/aur/README.md](../../packaging/aur/README.md).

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
  [CHANGELOG.md](../../CHANGELOG.md); how a release works is below.

## How a release works (#356)

The installers a release publishes are built **once**, on `main`, by the commit that sets the
new version, and the tag only publishes them. A failure at tag time can therefore no longer
burn a version number (`v*` tags are protected: they cannot be deleted or moved), and the files
people download are the ones that were built, signed and attested in one run.

| Event | Workflow | What happens |
|---|---|---|
| Push to `main` that does not change `version` | `ci.yml`, `macos.yml` | Unsigned installers as a check, kept 14 days as artifacts, as before. `release.yml` starts only when the root `Cargo.toml` changed, and its first job stops at once. |
| Push to `main` whose commit changes `version` (the release commit; `scripts/ci-release-commit.sh` compares it with its first parent) | `release.yml` | `ci.yml` and `macos.yml` still test it but build no unsigned installers. `release.yml` checks the changelog has the version's section and that no release or tag of that version exists, builds every installer once through `package.yml` (macOS signed with the project's identity, in the `release` environment), then, in the `release` environment too, writes `SHA256SUMS.txt`, signs it with minisign, attests the files this run built, and creates or replaces a **draft** release `v<version>` with every file and the changelog notes. The draft's target is the commit's full SHA. |
| Run **Release** by hand on `main` (`workflow_dispatch`) | `release.yml` | The same, for the current head of `main` and the `version` in its `Cargo.toml`: replaces the draft's files with a build of a later commit. Refused on any other branch. |
| Push of tag `v<version>` | `publish.yml` | Builds and attests nothing. Checks that the tagged commit is on `main`, that `version` and the changelog agree with the tag, that a **draft** release for the tag exists whose target is the tagged commit, and that it has exactly the files of a release (`scripts/release-assets.sh`), all uploaded; then publishes it (a pre-release tag such as `v1.0.0-rc.1` makes a pre-release). Any difference fails without publishing; fix it (or run **Release** again) and re-run the tag's run. |

Notes on the parts that are easy to get wrong:

- **The draft has no tag.** GitHub creates a draft's tag only when the draft is published and
  none exists, and then at the draft's target (the release commit's SHA, never a branch name).
  `publish.yml` runs because the tag was pushed, so the tag exists when the draft is published
  and GitHub makes none of its own. Publishing the draft by hand ("Publish release") before
  pushing a tag also gives a tag at the release commit; the tag's run then finds it published,
  repeats the checks and changes nothing.
- **Attestations** are made by `release.yml`, in the run that built the files, so the
  provenance names that run. `publish.yml` has no `id-token` or `attestations` permission.
  Verify as before (README → Verifying downloads); the attestation's workflow is
  `release.yml` on `refs/heads/main`.
- **No approvals.** The `release` environment has no required reviewer since 0.16.0 (the
  owner's choice): its secrets go to jobs from `main` only, and the run fills the draft without
  waiting. The manual step is the tag, which nothing creates for you; a draft no one tags is
  never published.
- **Concurrency.** `release.yml`'s signing job and `publish.yml` share the group
  `release-v<version>`, so a tag cannot publish a draft that is being filled. GitHub keeps
  one waiting job per group: a second run for the same version replaces a waiting one.
- **The tag is yours.** Nothing creates it for you: `git tag v<version> <release commit> && git push origin v<version>`.
  The tag job is not in the `release` environment and holds no secret; it needs only
  `contents: write`. The winget job after it holds only `WINGET_TOKEN` (see below).
- **Asset names, `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig`** are the updater's contract
  (`apps/clipcraft/src/update.rs`, `update_install.rs`) and did not change; the comment at the
  top of `release.yml` is the reference. `ClipCraft_<version>_universal.dmg`,
  `ClipCraft_<version>_x64-setup.exe`, `ClipCraft_<version>_x86_64.AppImage`,
  `clipcraft_<version>_amd64.deb`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig` and
  `clipcraft-<version>.intoto.jsonl` (the build-provenance attestation as a file, whose
  `.intoto.jsonl` suffix is what OpenSSF Scorecard looks for). `clipcraft-<version>-1.x86_64.rpm`
  (#305) is there too, but it is not part of the contract: no updater rule matches a `.rpm`. The
  release also carries the five installers again, byte for byte, as `Install-ClipCraft-macOS.dmg`,
  `Install-ClipCraft-Windows-x64.exe`, `Install-ClipCraft-Linux-x86_64.AppImage`,
  `Install-ClipCraft-Linux-amd64.deb` and `Install-ClipCraft-Linux-x86_64.rpm`: the website links to
  `releases/latest/download/<name>`, so it moves to a new version without a change of its own.
  They are in `SHA256SUMS.txt` and attested like the others, and they don't start with
  `clipcraft`, so the app's updater never takes one. How `SHA256SUMS.txt` is signed,
  and how the keys are kept and rotated, is in
  [updates.md](../user/updates.md#release-signing-keys).

### One-time setup of the `release` environment

Settings → Environments → `release` (only the repository owner can change it):

1. **Deployment branches and tags**: allow the branch `main` (selected branches and tags, rule
   type Branch, name pattern `main`). The old `v*` tag rule is no longer needed (the tag job
   uses no environment) and can be removed.
2. **Required reviewers**: none. To ask for an approval again, add the owner here (and leave
   "Prevent self-review" off while there is one maintainer, or the owner cannot approve their own release).

The secrets stay in the environment: `MACOS_SIGNING_P12_BASE64`, `MACOS_SIGNING_P12_PASSWORD`,
`MINISIGN_SECRET_KEY` and `MINISIGN_PASSWORD`. Until the environment allows `main`, a release
commit's run fails at the first job that enters it.

### winget (#304)

The Windows installer is in winget as `MurilloMaia.ClipCraft`
([microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)). After the **Publish
release** job, `publish.yml`'s last job runs [komac](https://github.com/russellbanks/Komac)
(pinned by version and checksum) to open the pull request that adds the new version, from the
owner's fork `MurilloMaia/winget-pkgs`. Microsoft's pipeline installs it in a sandbox, and a
moderator merges it, usually within a day or two; until then `winget install` gets the version
before. A pre-release is not sent. If the job fails, the release is already public: re-run the
job.

One-time setup (owner): a classic token with only the `public_repo` scope (komac cannot open the
pull request with a fine-grained one), saved as the secret `WINGET_TOKEN` of the environment
`winget` (Settings → Environments; allow only tags `v*`). Without the secret the job only
warns. The first time, Microsoft's CLA bot asks the owner, in the pull request, to agree to its
Contributor License Agreement.

### When something goes wrong before the tag

- A build or check failed: fix `main`; the fix is a new commit, so run **Release** by hand on
  `main` (the version is unchanged, so the push itself starts nothing). The draft's files are
  replaced. Tag the commit the new draft was built from.
- The draft is wrong or no longer wanted: delete it on GitHub, and run **Release** again.
- The tag was pushed too early or on the wrong commit: the tag's run fails. Tags cannot be
  moved or deleted, so if it was the wrong commit the version is spent: release the next one.
  If it was too early (no draft yet, or the draft was still being filled), re-run the tag's run
  when the draft is complete.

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
