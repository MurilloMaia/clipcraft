//! Reading a backup file (#217): the JSON the app's `backup_json` writes (settings, snippets with
//! their pictures, the saved history text and the names of secrets; never their values). Backups
//! from every older version read the same way. Writing one, and restoring it, are in the app
//! (`backup.rs`): they need the store.

use crate::ImportText;
use crate::snippets_file::{ImportError, SnippetsFile};
use crate::sources::Parsed;
use serde_json::Value;

/// A backup file, read.
#[derive(Debug, Default)]
pub struct Backup {
    /// Its snippets (with pictures) and its history texts.
    pub parsed: Parsed,
    /// Its settings, as saved (None: the file has none).
    pub settings: Option<Value>,
    /// The names of the secrets it lists (the values are not in a backup).
    pub secret_names: Vec<String>,
    /// The ClipCraft version that wrote it.
    pub app_version: Option<String>,
    /// Whether the file has a `snippets` / `history` list at all (#328): an automatic backup can
    /// leave a part out, and Restore says which. (A list that is there but empty counts as there.)
    pub has_snippets: bool,
    pub has_history: bool,
}

/// Read a backup. Fails for anything that isn't one: a list of folders (a snippets export), a
/// Clipy file, or JSON that isn't ClipCraft's. Never panics.
pub fn parse_backup(text: &str) -> Result<Backup, ImportError> {
    let mut v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let Some(o) = v.as_object_mut() else {
        return Err(ImportError::NotFormat("ClipCraft backup"));
    };
    let ours = match o.get("app") {
        Some(a) => a.as_str() == Some("ClipCraft"),
        None => true,
    };
    if !ours
        || !["settings", "snippets", "history"]
            .iter()
            .any(|k| o.contains_key(*k))
    {
        return Err(ImportError::NotFormat("ClipCraft backup"));
    }
    let mut out = Backup {
        app_version: o.get("version").and_then(Value::as_str).map(str::to_string),
        settings: o.remove("settings").filter(Value::is_object),
        has_snippets: o.get("snippets").is_some_and(Value::is_array),
        has_history: o.get("history").is_some_and(Value::is_array),
        ..Default::default()
    };
    if let Some(Value::Array(list)) = o.remove("snippets") {
        out.parsed.folders =
            crate::snippets_file::folders_from_json(list).or_else(|e| match e {
                ImportError::Empty => Ok(SnippetsFile::default()),
                e => Err(e),
            })?;
    }
    if let Some(Value::Array(list)) = o.remove("history") {
        for item in list {
            match history_item(&item) {
                Some(i) => out.parsed.history.push(i),
                None => out.parsed.unusable += 1,
            }
        }
    }
    if let Some(Value::Array(names)) = o.remove("secret_names") {
        out.secret_names = names
            .into_iter()
            .filter_map(|n| n.as_str().map(str::to_string))
            .collect();
    }
    Ok(out)
}

/// One entry of a backup's history: `text`, `copied` (local time), `pinned`, and since pins can
/// be named, `title`; and since formatting can be kept, `html` and `rtf`.
fn history_item(v: &Value) -> Option<ImportText> {
    let o = v.as_object()?;
    // Copied files (#221): a list of paths in place of a text. One that is not a clean list of
    // paths is unusable, never kept in part.
    let files = match o.get("files") {
        Some(Value::Array(list)) => {
            let paths: Option<Vec<String>> = list
                .iter()
                .map(|p| p.as_str().map(str::to_string))
                .collect();
            Some(clipcraft_model::files::clean(paths?)?)
        }
        Some(_) => return None,
        None => None,
    };
    let text = match &files {
        Some(_) => "",
        None => o.get("text")?.as_str()?,
    };
    // A blank text is never saved as a copy, so one in a backup is unusable, as in every source.
    if text.len() > crate::sources::MAX_TEXT_BYTES || (files.is_none() && text.trim().is_empty()) {
        return None;
    }
    Some(ImportText {
        files,
        text: text.to_string(),
        copied: o
            .get("copied")
            .and_then(Value::as_str)
            .and_then(clipcraft_model::dates::parse_local_time),
        copies: 1,
        pinned: o.get("pinned").and_then(Value::as_bool).unwrap_or(false),
        title: o.get("title").and_then(Value::as_str).map(str::to_string),
        pin_order: o
            .get("pin_order")
            .and_then(Value::as_u64)
            .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32),
        // The formatting, if the backup has it (#220): each form is checked as a copy's is.
        rich: clipcraft_model::Rich::new(
            o.get("html").and_then(Value::as_str).map(str::to_string),
            o.get("rtf").and_then(Value::as_str).map(str::to_string),
        ),
        ..Default::default()
    })
}
