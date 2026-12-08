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
//! `Store` (loading, saving, the lists and their rules) and `Settings` itself stay in the app: the
//! settings hold the colour theme, the tours' progress and the update notice, which are still
//! tied to the window.

mod app_ref;
mod clip;
pub mod dates;
mod lang;
pub mod rich;
mod settings;
mod snippet;

pub use app_ref::AppRef;
pub use clip::{Clip, ClipData, Sensitive, default_picture_name};
pub use lang::Lang;
pub use rich::Rich;
pub use settings::{
    ClearEvery, ConfidentialAction, Highlight, OpenMode, PopupPosition, SearchMode,
    SensitiveAction, SortBy, ThemeChoice, TrayIconStyle,
};
pub use snippet::{Folder, Snippet};
