# keyring-compat

A CI-only check (#85): secrets that ClipCraft 0.3 saved with keyring 3.6 still open with the
keyring 4 that ClipCraft uses now, in the macOS Keychain, Windows Credential Manager and Linux
Secret Service.

It is not part of the app and not a member of the workspace: it has its own `Cargo.toml`,
`Cargo.lock` and target folder, so keyring 3 never enters ClipCraft's own lockfile.

- `src/main.rs`: the helper that writes, reads, changes and deletes test secrets with each
  keyring version.
- `run.sh`: the steps (keyring 3 writes, keyring 4 reads, changes, deletes and writes, keyring 3
  reads back), with a look at the store between them. The test secrets are always deleted again.
- `sync-lock.sh`: pins this crate's keyring 4 crates to the versions in ClipCraft's `Cargo.lock`,
  so the check tests what the app ships.

**Do not run it on your own computer.** It writes to the system's real secure store.
`.github/workflows/keyring-compat.yml` runs it on runners that each use a throw-away store:
on pull requests that change the vault, this helper or the locked keyring crates, and weekly.

An internal crate of [ClipCraft](../../../README.md) (`publish = false`).
[ARCHITECTURE.md](../../../ARCHITECTURE.md#workspace-layout) says where it sits.
