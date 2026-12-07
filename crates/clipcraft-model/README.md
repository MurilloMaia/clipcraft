# clipcraft-model

The plain data types of ClipCraft's files, with their serde: `Clip` and `ClipData` (a history
item), `Sensitive`, `AppRef`, `Snippet` and `Folder`, `Lang` (the language an item is shown as
code in) and the choices `settings.json` stores by name (`SortBy`, `SearchMode`, `ClearEvery`, …),
and the date forms of the app (`dates`: `2026-11-24`, `20:37`, the month names). No egui, no
system call, so it is tested alone.

`history.db`, `snippets/*.json`, `settings.json`, backups and exports are written from and read
into these types, so a change here is a file-format change: a field's name, its `#[serde(default)]`
and its `skip_serializing_if` decide what older and newer builds can read. The tests in each module
pin the written form. `Settings` and `Store` are still in the app.

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time. The module comment in [`src/lib.rs`](src/lib.rs) has the rules;
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
