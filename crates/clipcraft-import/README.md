# clipcraft-import

What ClipCraft reads from files that come from outside, the parts that need no window and no
store:

- **A snippets file** ([`src/snippets_file.rs`](src/snippets_file.rs)): ClipCraft's own JSON
  export, the snippets of a ClipCraft backup, or Clipy's XML export (`parse_snippets`,
  `read_snippets_file`), with the limits that keep a file from being read whole when it is huge
  (`MAX_IMPORT_BYTES`, `MAX_IMPORT_PIXELS`), the tree put right on reading (`folder_tree::repair`)
  and the pictures a file carries (`SnippetsFile`).
- **A backup** ([`src/backup.rs`](src/backup.rs)): `parse_backup`, the settings, snippets, history
  text and secret names it holds. Backups from every older version read the same way.
- **The other tools** ([`src/sources.rs`](src/sources.rs)): one `ImportSource` per tool (Clipy,
  Maccy, text, CSV, JSON) that turns a file into `Parsed`. Maccy's database is read from a copy in
  a private folder, which the app makes (`sources::Host`).
- **Clipy's preferences** ([`src/clipy.rs`](src/clipy.rs)) and **the report of an import**
  ([`src/imported.rs`](src/imported.rs)).

Every reader is a function of the file's text that never panics on any input; none of them adds
anything to the history or the snippets. That is the app's `merge_folders`, `Store::import_text`,
the shortcut rule, the preview and the restore, which need the `Store` and so stay in the app and
apply the same rules to every source.

The `import_snippets` and `import_sources` fuzz targets are in [`fuzz/`](fuzz/), with their seeds
(see [fuzz/README.md](../../fuzz/README.md)); `src/fuzz_api.rs` is what they run, and the crate's
tests run the seeds too.

No egui and no platform call, so it is tested alone. An internal crate of
[ClipCraft](../../README.md) (`publish = false`): its API is only what the app uses and can change
at any time. [ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit
together.
