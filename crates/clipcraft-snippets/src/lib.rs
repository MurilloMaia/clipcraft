//! ClipCraft's snippets, the parts that need no window and no system call: the folder tree
//! ([`folder_tree`]), which repairs the folder list every time it is loaded or changed, so a
//! snippet is never lost. `snippet_files` (the one-file-per-folder format) will join it when the
//! store's helpers it needs are crates of their own.

pub mod folder_tree;
