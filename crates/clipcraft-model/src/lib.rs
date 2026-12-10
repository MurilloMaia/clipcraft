//! ClipCraft's data model: the plain types that `history.db`, `snippets/*.json`, `settings.json`,
//! backups and exports are written from and read into, with their serde rules (field names,
//! defaults, which fields are left out when empty). No window and no system call.
//!
//! A change here can change a file format: a field's name, its `#[serde(default)]` or its
//! `skip_serializing_if` decides what older and newer builds can read. The tests at the bottom of
//! each module pin the written form.
//!
//! `dates` holds the forms of a date and a time (`2026-11-24`, `20:37`, the month names of the
//! language in use): pure functions of a civil date, used by the app and by the placeholders.
//!
//! `hash` holds the content hashes saved in `history.db` and the scheme that says how they were
//! made, so an item that is copied again is the same item.
//!
//! `Settings` (every preference, its defaults and `from_file`, the reader of `settings.json`) is
//! here with what it is made of: the appearance choices (`theme`), the tours' progress (`tours`)
//! and the update notice (`update`). `Store` (loading, saving, the lists and their rules) stays
//! in the app.

pub mod ai_tools;
mod app_ref;
pub mod auto_backup;
mod clip;
pub mod dates;
pub mod files;
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
pub mod hash;
pub mod keymap_file;
mod lang;
pub mod rich;
pub mod rules;
mod settings;
mod settings_file;
mod snippet;
pub mod theme;
pub mod tours;
pub mod update;

pub use app_ref::AppRef;
pub use clip::{Clip, ClipData, OcrFailure, Sensitive, SnippetRef, default_picture_name};
pub use lang::{Lang, lenient_lang};
pub use rich::Rich;
pub use settings::{
    ClearEvery, ConfidentialAction, Highlight, OpenMode, PopupPosition, SearchMode,
    SensitiveAction, SortBy, TemporaryNotice, ThemeChoice, TrayIconMark, TrayIconStyle,
};
pub use settings_file::Settings;
pub use snippet::{
    Folder, ORIGIN_AI, Origin, Snippet, lenient_flag, lenient_origin, lenient_shared,
};
