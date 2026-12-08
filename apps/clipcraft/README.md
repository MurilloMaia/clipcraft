# clipcraft (the app)

The `clipcraft` binary: every screen, the clipboard watcher, the history and data files, the
secrets vault, the tray, the global shortcuts, the per-system calls, and the app's half of the
control channel that [`clipcraft-cli`](../clipcraft-cli/README.md) and its MCP server talk to. Everything that needs
egui, eframe or the platform lives here; logic that needs neither is in
[`crates/`](../../crates).

- [`src/`](src): one flat module per screen or concern. The module map, the threads and the data
  flow are in [ARCHITECTURE.md](../../ARCHITECTURE.md#module-map).
- [`tests/data_guard.rs`](tests/data_guard.rs): starts the debug binary to check that it refuses
  the real data folder. Every other test is a `#[cfg(test)]` module next to its code.
- [`examples/`](examples): two developer tools, `make_icons` (run by `scripts/make-icons.sh`) and
  `post_key` (sends one key press to a process, macOS only).
- [`keyring-compat/`](keyring-compat/README.md): a separate CI-only crate, not part of the app.
- `Cargo.toml`: the dependencies and the installer settings (`[package.metadata.packager]`, see
  [docs/release/packaging.md](../../docs/release/packaging.md)).

Run it only on a throw-away data folder; a debug build refuses anything else:

```sh
CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft
```

[CONTRIBUTING.md](../../CONTRIBUTING.md) has the set-up and the checks, and
[docs/dev/testing.md](../../docs/dev/testing.md) the `--screenshot` hooks and the test-only
`--headless` run.
