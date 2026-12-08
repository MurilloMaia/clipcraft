//! A text a source brings for the history.

/// A text to bring into the history (see `Store::import_text`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportText {
    pub text: String,
    /// When it was copied (Unix seconds); None: now, in the order of the file.
    pub copied: Option<u64>,
    pub first_copied: Option<u64>,
    pub copies: u32,
    pub pinned: bool,
    /// A pinned item's title.
    pub title: Option<String>,
    /// A pinned item's place among the pins in the file (1 is the first; 0: none).
    pub pin_order: u32,
    /// The formatting the text had (a ClipCraft backup's `html` and `rtf`), kept under the same
    /// rules as a copy's (#220).
    pub rich: Option<clipcraft_model::Rich>,
    /// Copied files (#221): the paths, in place of a text (a backup lists them as `files`).
    pub files: Option<Vec<String>>,
}
