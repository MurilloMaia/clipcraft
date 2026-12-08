//! What ClipCraft reads from files that come from outside, the parts that need no window and no
//! store: a snippets file ([`snippets_file`]: ClipCraft's export, the snippets of a backup, Clipy's
//! XML), a backup ([`backup`]), the other tools and plain files ([`sources`]: Clipy, Maccy, text,
//! CSV, JSON), Clipy's preferences ([`clipy`]) and the report of what an import did ([`imported`]).
//!
//! Every reader is a function of the file's text (Maccy's, of a copy of its database) that never
//! panics on any input, with a limit on what it reads. What they return is only data: adding it
//! to the history and the snippets (`merge_folders`, `Store::import_text`, the shortcuts, the
//! preview and the restore) needs the store and the shortcut rule, so it stays in the app and
//! applies the same rules to every source.
//!
//! The one thing a reader does on the disk that has a rule of its own, the private folder where
//! Maccy's database is copied, is asked of the app through [`sources::Host`].
//!
//! The `import_snippets` and `import_sources` fuzz targets are next to this crate
//! (`crates/clipcraft-import/fuzz`).

pub mod backup;
pub mod clipy;
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
mod import_text;
pub mod imported;
pub mod snippets_file;
pub mod sources;

pub use import_text::ImportText;
