# Packaging files

Files the installers are built from. How they are used is in
[docs/release/packaging.md](../docs/release/packaging.md).

- `macos/Info.plist` and `macos/entitlements.plist`: the app bundle's settings and the
  hardened-runtime entitlements, used by cargo-packager and `scripts/package-macos.sh`.
- `macos/clipcraft-release-signing.crt`: the public certificate releases are signed with.
  [docs/release/macos-signing.md](../docs/release/macos-signing.md#the-projects-release-identity)
  shows how to check a copy of ClipCraft against it.

The installer settings for every system are in
[`apps/clipcraft/Cargo.toml`](../apps/clipcraft/Cargo.toml) (`[package.metadata.packager]`).
