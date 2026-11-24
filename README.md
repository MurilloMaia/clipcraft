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

Version 0.1.0. Built and used day to day on macOS (Apple Silicon). Windows and Linux
builds are checked by CI only.

## Building

```bash
cargo build --release
cargo test
```

`--screenshot <file.png>` renders the window with sample data, saves the PNG and exits
without taking focus. For tests, `CLIPCRAFT_DATA_DIR` points the app at a throw-away data
folder (other `CLIPCRAFT_*` variables, such as `CLIPCRAFT_START_TAB`, drive the
screenshot checks).

## Data

History, snippets and settings live in a `ClipCraft` folder in the user's data
directory (`~/Library/Application Support/ClipCraft` on macOS). Secrets live in the
system keychain under the service name `ClipCraft`.

## License

Licensed under either of the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
