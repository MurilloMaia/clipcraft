# clipcraft-snippets

The snippet folders as a tree ([`src/folder_tree.rs`](src/folder_tree.rs), #229): folders inside
folders (one extra level), the "No folder" holder, `repair` (which runs on every load and import,
so a snippet is never lost or duplicated), and the moves, deletions and labels, as plain functions
on a `Vec<Folder>`. Its tests include the ones that no move loses a snippet. The `snippet_files`
format (one file per folder) joins it once what it needs from the store is a crate of its own.

No egui and no system call, so it is tested alone. An internal crate of
[ClipCraft](../../README.md) (`publish = false`): its API is only what the app uses and can change
at any time. [ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit
together.
