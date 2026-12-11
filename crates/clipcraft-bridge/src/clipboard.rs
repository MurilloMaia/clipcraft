//! What the MCP server says to the app to put text on the clipboard, load the paste queue, pin a
//! history item and open a secret in the app (#318): `clipboard_copy`, `queue_load`,
//! `history_pin` and `secret_open`.
//!
//! Plain data with its serde and the limits of its fields, like [`crate::write`]. Whether a
//! caller may do it, which history items it may name (the rule of `history_get`) and what
//! happens in the window are the app's (`ai_bridge/clipboard.rs`, `ai_clipboard.rs`). None of
//! these presses the paste key, and none carries a secret's value: the answers hold counts and
//! ids only.

use crate::ai::LimitError;
use serde::{Deserialize, Serialize};

/// The longest text `clipboard_copy` puts on the clipboard, and each text of `queue_load`, in
/// characters.
pub const MAX_COPY_CHARS: usize = 50_000;
/// How few and how many items a paste queue takes (one item is just a paste).
pub const MIN_QUEUE: usize = 2;
pub const MAX_QUEUE: usize = 20;
/// A tool adds at most this many items to the history (copies it keeps, queued texts) in
/// [`ADDS_WINDOW_SECS`] (the app enforces it; the tool descriptions say it).
pub const MAX_HISTORY_ADDS: usize = 30;
pub const ADDS_WINDOW_SECS: u64 = 600;
/// The longest title of a pin, in characters.
pub const MAX_PIN_TITLE_CHARS: usize = 100;
/// The longest secret name `secret_open` takes, in characters.
pub const MAX_SECRET_NAME_CHARS: usize = 100;

/// What a copy does besides putting the text on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepCopy {
    /// It is also kept in the history, as any copy is (the default).
    History,
    /// It is kept as a hidden temporary item and the clipboard is wiped after the temporary
    /// time, as for a copied password.
    Temporary,
    /// It is not kept: the clipboard only.
    None,
}

fn too_long(name: &str, max: usize) -> LimitError {
    LimitError(format!("`{name}` is longer than {max} characters"))
}

/// `clipboard_copy`'s parameters: either some `text`, or the `clip_id` of a history item the
/// tool may read (`history:read`); exactly one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipboardCopy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_id: Option<u64>,
    /// Only with `text`. Nothing: [`KeepCopy::History`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<KeepCopy>,
}

impl ClipboardCopy {
    pub fn check(&self) -> Result<(), LimitError> {
        match (&self.text, self.clip_id) {
            (Some(_), Some(_)) => Err(LimitError(
                "give either `text` or `clip_id`, not both".into(),
            )),
            (None, None) => Err(LimitError("give `text` or `clip_id`".into())),
            (Some(t), None) => {
                if t.trim().is_empty() {
                    return Err(LimitError("`text` is empty".into()));
                }
                if t.chars().count() > MAX_COPY_CHARS {
                    return Err(too_long("text", MAX_COPY_CHARS));
                }
                Ok(())
            }
            (None, Some(_)) if self.keep.is_some() => Err(LimitError(
                "`keep` goes with `text`: an item from the history is already kept".into(),
            )),
            (None, Some(_)) => Ok(()),
        }
    }
}

/// `queue_load`'s parameters: the history items (`ids`, which the tool may read) or the texts
/// (`items`, kept in the history) to paste one by one; exactly one of them, 2 to 20.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueLoad {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
}

impl QueueLoad {
    pub fn check(&self) -> Result<(), LimitError> {
        let n = match (self.ids.is_empty(), self.items.is_empty()) {
            (false, false) => {
                return Err(LimitError("give either `ids` or `items`, not both".into()));
            }
            (true, true) => return Err(LimitError("give `ids` or `items`".into())),
            (false, true) => self.ids.len(),
            (true, false) => self.items.len(),
        };
        if !(MIN_QUEUE..=MAX_QUEUE).contains(&n) {
            return Err(LimitError(format!(
                "a paste queue has {MIN_QUEUE} to {MAX_QUEUE} items"
            )));
        }
        for t in &self.items {
            if t.trim().is_empty() {
                return Err(LimitError("an item is empty".into()));
            }
            if t.chars().count() > MAX_COPY_CHARS {
                return Err(too_long("items", MAX_COPY_CHARS));
            }
        }
        Ok(())
    }
}

/// `history_pin`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryPin {
    pub id: u64,
    pub pinned: bool,
    /// A title for a new pin. Never replaces a title the person gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl HistoryPin {
    pub fn check(&self) -> Result<(), LimitError> {
        let Some(title) = &self.title else {
            return Ok(());
        };
        if !self.pinned {
            return Err(LimitError("a `title` goes with `pinned: true`".into()));
        }
        if title.trim().is_empty() {
            return Err(LimitError("`title` is empty".into()));
        }
        if title.chars().count() > MAX_PIN_TITLE_CHARS {
            return Err(too_long("title", MAX_PIN_TITLE_CHARS));
        }
        Ok(())
    }
}

/// `secret_open`'s parameters: the name of a saved secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretOpen {
    pub name: String,
}

impl SecretOpen {
    pub fn check(&self) -> Result<(), LimitError> {
        if self.name.trim().is_empty() {
            return Err(LimitError("`name` is empty".into()));
        }
        if self.name.chars().count() > MAX_SECRET_NAME_CHARS {
            return Err(too_long("name", MAX_SECRET_NAME_CHARS));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
