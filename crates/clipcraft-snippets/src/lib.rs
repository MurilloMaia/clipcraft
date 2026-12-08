//! ClipCraft's snippets, the parts that need no window: the folder tree ([`folder_tree`]), which
//! repairs the folder list every time it is loaded or changed, so a snippet is never lost; the
//! files the folders are kept in ([`files`]: one JSON file per folder, and the move from
//! 0.9.0's `snippets.json`); and the placeholders in a snippet's text ([`placeholders`]).
//!
//! `files` touches the disk, but only through `std::fs` and the few calls of [`files::Host`],
//! which the app answers with its own (private folders and files, setting an unreadable file
//! aside, the clock). What decides *where* the data folder is, and what is done with a
//! problem (`Store`), stays in the app. [`starter_folders`] are the snippets of a new install.

pub mod files;
pub mod folder_tree;
pub mod placeholders;
mod starter;

pub use files::SnippetProblem;
pub use starter::starter_folders;
