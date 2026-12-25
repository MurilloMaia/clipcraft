# Packaging files

Files the installers are built from. How they are used is in
[docs/release/packaging.md](../docs/release/packaging.md).

- `macos/Info.plist` and `macos/entitlements.plist`: the app bundle's settings and the
  hardened-runtime entitlements, used by cargo-packager and `scripts/package-macos.sh`.
- `macos/clipcraft-release-signing.crt`: the public certificate releases are signed with.
  [docs/release/macos-signing.md](../docs/release/macos-signing.md#the-projects-release-identity)
  shows how to check a copy of ClipCraft against it.

- `rpm/clipcraft.spec`: the `.rpm` for Fedora, openSUSE and RHEL-like systems, which
  `scripts/package-rpm.sh` builds from the `.deb`
  ([docs/release/packaging.md](../docs/release/packaging.md#linux)).
- `aur/clipcraft-bin/`: the Arch Linux package (`PKGBUILD` and `.SRCINFO`) kept in step with
  the AUR's copy; [aur/README.md](aur/README.md) says how to update, test and publish it.

The installer settings for every system are in
[`apps/clipcraft/Cargo.toml`](../apps/clipcraft/Cargo.toml) (`[package.metadata.packager]`).
