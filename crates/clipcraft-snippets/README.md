# clipcraft-snippets

The parts of the snippets that need no window:

- **The folder tree** ([`src/folder_tree.rs`](src/folder_tree.rs), #229): folders inside folders
  (one extra level), the "No folder" holder, `repair` (which runs on every load and import, so a
  snippet is never lost or duplicated), and the moves, deletions and labels, as plain functions on
  a `Vec<Folder>`. Its tests include the ones that no move loses a snippet.
- **The files** ([`src/files.rs`](src/files.rs), #273): one JSON file per folder under
  `snippets/`, the file names, the plan of which folder goes to which file, loading, saving, and
  the move from 0.9.0's `snippets.json`. Its tests cover names, moves, deletes and a crash in the
  middle of a save. What it needs from the app (a folder or file only its owner may open, the
  write that survives a crash, setting an unreadable file aside, a hash, the clock) it asks for
  through the `Host` trait; the app's side is `apps/clipcraft/src/snippet_files.rs`, with the tests
  that start a `Store`. The file format is `Folder` as `clipcraft-model` writes it plus
  `position`: a change to either is a change to every user's snippet files.
- **The starter snippets** ([`src/starter.rs`](src/starter.rs)): what a new install starts with, in
  the language in use, and `SnippetProblem` (in `files`), what About reports when the move to
  files did not finish.
- **The placeholders** ([`src/placeholders.rs`](src/placeholders.rs), #225): what a snippet's
  text may hold between braces (`{date}`, `{clipboard}`, `{selection}`, `{ask:Label}`, `{cursor}`) and what it
  becomes when pasted.

No egui and no platform call, so it is tested alone. An internal crate of
[ClipCraft](../../README.md) (`publish = false`): its API is only what the app uses and can change
at any time. [ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit
together.
