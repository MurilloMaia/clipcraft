# clipcraft-model

The plain data types of ClipCraft's files, with their serde: `Clip` and `ClipData` (a history
item), `Sensitive`, `AppRef`, `Snippet` and `Folder` (and `Origin`, the mark of a snippet an AI
tool made), `Lang` (the language an item is shown as
code in), `Settings` (every preference, its defaults and `Settings::from_file`) with the choices
it stores by name (`SortBy`, `SearchMode`, `ClearEvery`, …), the appearance choices (`theme`:
`ColorTheme`, `Accent`, `Backdrop`, `Density`), the tours' progress (`tours`: `ToursState`,
`TourId`; `TourMeta` is what it asks of a tour of the app's catalogue) and the update notice
(`update`: `Release`), Settings → AI tools as plain data (`ai_tools`: the paired clients, a `Grant`
per `Scope`, the pairing requests and the activity log's entries), the date forms of the app and the local time zone they are read in
(`dates`: `2026-11-24`, `20:37`, the month names, `local_zone`, `parse_local_time`) and the content
hashes saved in `history.db` (`hash`). No egui, no system call, so it is tested alone.

`history.db`, `snippets/*.json`, `settings.json`, backups and exports are written from and read
into these types, so a change here is a file-format change: a field's name, its `#[serde(default)]`
and its `skip_serializing_if` decide what older and newer builds can read. The tests in each module
pin the written form. The `settings_file`, `history_row` and `file_paths` fuzz targets are in
[`fuzz/`](fuzz/), with their seeds. `Store`
is still in the app.

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time. The module comment in [`src/lib.rs`](src/lib.rs) has the rules;
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
