# Packaging and releases

Installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
(`cargo install cargo-packager --locked`). Its settings are in `Cargo.toml` under
`[package.metadata.packager]`.

## macOS

`scripts/package-macos.sh` builds `dist/ClipCraft.app` and
`dist/ClipCraft_<version>_<arch>.dmg` (`UNIVERSAL=1` for Apple Silicon + Intel). It signs in
one of three modes, and logs which:

- **Developer ID** when `APPLE_SIGNING_IDENTITY` is set (plus notarization). This is for
  builds other people use.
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

- `.github/workflows/ci.yml` builds and tests on macOS, Windows and Linux, and keeps unsigned
  installers from `main` as workflow artifacts. GitHub Actions is switched off for this
  repository at the moment, so these workflows do not run until it is turned back on.
- The version lives only in `Cargo.toml`. To release, move the notes under "Unreleased" in
  [CHANGELOG.md](../CHANGELOG.md) to a new version heading, set the same version in
  `Cargo.toml`, and push a tag `v<version>`. `.github/workflows/release.yml` checks that the
  tag, `Cargo.toml` and the changelog agree, builds every installer and attaches them to a
  **draft** GitHub release. Nothing is published until someone presses "Publish release".
- The app icon is drawn in `src/app_icon.rs`; `scripts/make-icons.sh` regenerates
  `assets/icons/` from it.
