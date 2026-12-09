//! What the MCP server says to the app for the file and tidy-up tools (#319): `snippets_export`,
//! `snippets_import`, `cleanup_plan` and `history_delete`, and the app's answers.
//!
//! Plain data with its serde and the limits of its fields, like [`crate::write`]. The app never
//! opens a path an AI tool names: the MCP process (`clipcraft-cli`) is the one that holds the
//! roots, reads the file an import is about and writes the file an export makes, and it hands
//! the app the text only. So there is no path in this module, and a request cannot name one.
//! Which snippets an export holds, what an import would add and whether the person must say
//! yes first are the app's (`ai_bridge/files.rs`).

use crate::ai::LimitError;
use serde::{Deserialize, Serialize};

/// The most a file may hold for an import, and an export may give back, in bytes. A frame is at
/// most [`crate::frame::MAX_FRAME_BYTES`] and JSON may spell a byte as six, so this leaves room.
pub const MAX_FILE_BYTES: usize = 1 << 20;
/// The longest file name an import says, in characters (it is shown to the person).
pub const MAX_NAME_CHARS: usize = 120;
/// The longest folder spec of an export, in characters.
pub const MAX_FOLDER_CHARS: usize = 200;
/// `history_delete` takes at most this many ids.
pub const MAX_DELETE_IDS: usize = 20;
/// `cleanup_plan`'s `days` for unused snippets: from 1, at most this, default [`DEFAULT_UNUSED_DAYS`].
pub const MAX_UNUSED_DAYS: u32 = 3_650;
pub const DEFAULT_UNUSED_DAYS: u32 = 90;
/// A report lists at most this many groups.
pub const MAX_GROUPS: usize = 50;
/// A group lists at most this many entries.
pub const MAX_ENTRIES: usize = 10;

fn limit(m: impl Into<String>) -> LimitError {
    LimitError(m.into())
}

/// `snippets_export`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportParams {
    /// A folder (an id or a path) and its sub-folders; nothing: every folder that is switched on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

impl ExportParams {
    pub fn check(&self) -> Result<(), LimitError> {
        if self
            .folder
            .as_deref()
            .is_some_and(|f| f.chars().count() > MAX_FOLDER_CHARS)
        {
            return Err(limit(format!(
                "`folder` is longer than {MAX_FOLDER_CHARS} characters"
            )));
        }
        Ok(())
    }
}

/// What an export is: the file's text, to be written by the MCP process, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exported {
    /// ClipCraft's own export format (the one Snippets → Export writes), as JSON text.
    pub json: String,
    pub snippets: u32,
    pub folders: u32,
    /// Snippets left out because they are the value of a saved secret or look like a password or
    /// a key. Only a count.
    pub withheld: u32,
}

/// `snippets_import`'s parameters: the file as the MCP process read it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportParams {
    /// The file's name (not its path), for the person's question.
    pub name: String,
    /// The file's text.
    pub text: String,
    /// True: say what would happen and change nothing.
    pub dry_run: bool,
}

impl std::fmt::Debug for ImportParams {
    // The text may be long and is the person's: a log of a request shows its size.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportParams")
            .field("name", &self.name)
            .field("bytes", &self.text.len())
            .field("dry_run", &self.dry_run)
            .finish()
    }
}

impl ImportParams {
    pub fn check(&self) -> Result<(), LimitError> {
        if self.name.trim().is_empty() || self.name.chars().count() > MAX_NAME_CHARS {
            return Err(limit(format!(
                "`name` is from 1 to {MAX_NAME_CHARS} characters"
            )));
        }
        if self.text.len() > MAX_FILE_BYTES {
            return Err(limit(format!(
                "the file is longer than {MAX_FILE_BYTES} bytes"
            )));
        }
        if self.text.trim().is_empty() {
            return Err(limit("the file is empty"));
        }
        Ok(())
    }
}

/// What an import would add, or did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// False: only a plan (a dry run, or nothing to add).
    pub applied: bool,
    /// Snippets in the file.
    pub in_file: u32,
    /// Snippets added (or, in a plan, that would be).
    pub add: u32,
    pub new_folders: u32,
    /// Snippets that are in ClipCraft already, or twice in the file: left out.
    pub already_there: u32,
    /// Added snippets that look like a password or a key (the person is told when asked).
    pub look_secret: u32,
    /// History items the file also had: an AI tool never adds history, so they are left out.
    pub history_left_out: u32,
    /// Rows of the file that could not be used.
    pub unusable: u32,
}

/// `snippets_export_ask` takes `ExportParams` (a folder, no path). `snippets_import_ask` takes
/// only this: whether to make a plan or to add (#358). Neither says where the file is: the
/// person chooses it in the system's file window, which the app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportAskParams {
    /// True: say what would happen and change nothing.
    pub dry_run: bool,
}

/// What came of a file window (#358): the person saved the export, or cancelled. It carries no
/// path: the tool is never told where the person put the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowAnswer {
    /// True: the person chose a place and the file was written.
    pub saved: bool,
    pub snippets: u32,
    pub folders: u32,
    pub withheld: u32,
}

impl WindowAnswer {
    /// The person closed the window without choosing.
    pub const fn cancelled() -> Self {
        Self {
            saved: false,
            snippets: 0,
            folders: 0,
            withheld: 0,
        }
    }
}

/// How an AI tool's file tools find their files (#358): shown in Settings → AI tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    /// The folders the server was started with (`--automation-read-root` and `-write-root`).
    Flags,
    /// The folders the tool's client works in (MCP roots).
    Roots,
    /// The system's file window, each time: the person chooses the file.
    Window,
}

/// Why a folder the client offered was not used (#358). The reason only: never its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootRefusal {
    /// The home folder itself, a folder that holds it, or the top of a drive.
    TooBroad,
    /// Not a `file://` folder on this computer.
    NotLocal,
    /// There is no such folder.
    NotAFolder,
    /// It is ClipCraft's data folder, inside it, or a folder that holds it.
    OverlapsData,
    /// It is a hidden folder (its name starts with a dot) or inside one.
    Hidden,
}

/// What the MCP process tells the app about a tool's files (`ai_file_mode`, #358): for the
/// person to read in Settings, nothing more. The app decides nothing from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileModeNote {
    pub mode: FileMode,
    /// Why a folder the client offered was not used, if one was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<RootRefusal>,
}

/// What `cleanup_plan` looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupWhat {
    /// Snippets with the same text in the same folder.
    DuplicateSnippets,
    /// Folders with nothing in them.
    EmptyFolders,
    /// Snippets never used and older than `days`.
    UnusedSnippets,
}

impl CleanupWhat {
    pub fn name(self) -> &'static str {
        match self {
            CleanupWhat::DuplicateSnippets => "duplicate_snippets",
            CleanupWhat::EmptyFolders => "empty_folders",
            CleanupWhat::UnusedSnippets => "unused_snippets",
        }
    }
}

/// `cleanup_plan`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanupParams {
    pub what: CleanupWhat,
    /// For `unused_snippets`: how old, in days (default [`DEFAULT_UNUSED_DAYS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
}

impl CleanupParams {
    pub fn check(&self) -> Result<(), LimitError> {
        if self.days.is_some() && self.what != CleanupWhat::UnusedSnippets {
            return Err(limit("`days` only goes with `unused_snippets`"));
        }
        if self.days.is_some_and(|d| d == 0 || d > MAX_UNUSED_DAYS) {
            return Err(limit(format!("`days` is from 1 to {MAX_UNUSED_DAYS}")));
        }
        Ok(())
    }
}

/// A snippet or a folder in a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Snippet,
    Folder,
}

/// One thing a report names. Ids and the person's own titles and folder paths, never the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupEntry {
    pub kind: EntryKind,
    pub id: u64,
    /// A snippet's title, or a folder's name.
    pub title: String,
    /// "Folder" or "Folder › Sub-folder": where it is.
    pub folder_path: String,
    /// How many times a snippet was used.
    pub uses: u32,
    /// How old a snippet is, in days.
    pub age_days: u32,
}

/// Things that go together: copies of one snippet, or one empty folder or unused snippet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupGroup {
    pub entries: Vec<CleanupEntry>,
    /// Which one to keep, in a group of copies (the one used most, then the oldest); None for the
    /// other reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<u64>,
}

/// What `cleanup_plan` found. It is a suggestion: nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupReport {
    pub what: CleanupWhat,
    pub groups: Vec<CleanupGroup>,
    /// How many groups there are in all (`groups` holds the first [`MAX_GROUPS`]).
    pub total: u64,
}

/// `history_delete`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteParams {
    pub ids: Vec<u64>,
}

impl DeleteParams {
    pub fn check(&self) -> Result<(), LimitError> {
        if self.ids.is_empty() || self.ids.len() > MAX_DELETE_IDS {
            return Err(limit(format!("`ids` has from 1 to {MAX_DELETE_IDS} ids")));
        }
        Ok(())
    }
}

/// What `history_delete` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deleted {
    /// Items deleted; the person can undo it for a few seconds.
    pub deleted: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_each_request() {
        assert!(ExportParams { folder: None }.check().is_ok());
        assert!(
            ExportParams {
                folder: Some("x".repeat(MAX_FOLDER_CHARS + 1))
            }
            .check()
            .is_err()
        );
        let import = |name: &str, text: &str| ImportParams {
            name: name.into(),
            text: text.into(),
            dry_run: true,
        };
        assert!(import("a.json", "[]").check().is_ok());
        assert!(import(" ", "[]").check().is_err());
        assert!(import("a.json", "  \n").check().is_err());
        assert!(
            import("a.json", &"x".repeat(MAX_FILE_BYTES + 1))
                .check()
                .is_err()
        );
        let cleanup = |what, days| CleanupParams { what, days };
        assert!(
            cleanup(CleanupWhat::UnusedSnippets, Some(30))
                .check()
                .is_ok()
        );
        assert!(
            cleanup(CleanupWhat::UnusedSnippets, Some(0))
                .check()
                .is_err()
        );
        assert!(
            cleanup(CleanupWhat::UnusedSnippets, Some(MAX_UNUSED_DAYS + 1))
                .check()
                .is_err()
        );
        assert!(
            cleanup(CleanupWhat::EmptyFolders, Some(30))
                .check()
                .is_err()
        );
        assert!(DeleteParams { ids: vec![] }.check().is_err());
        assert!(DeleteParams { ids: vec![1; 21] }.check().is_err());
        assert!(DeleteParams { ids: vec![1; 20] }.check().is_ok());
    }

    #[test]
    fn an_import_never_shows_its_text_in_a_debug_line() {
        let p = ImportParams {
            name: "a.json".into(),
            text: "the person's own words".into(),
            dry_run: false,
        };
        let shown = format!("{p:?}");
        assert!(!shown.contains("own words"), "{shown}");
        assert!(shown.contains("a.json"));
    }
}
