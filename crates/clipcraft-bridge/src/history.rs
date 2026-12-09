//! The history requests of the MCP server (#317) and their answers: `history_search`,
//! `history_get` and the recent items.
//!
//! Plain data with its serde, like [`crate::ai`]: no policy. Which items may be named at all, and
//! what is left out of the text, is decided by the app, which never puts an item in an answer
//! unless it passed (docs/dev/mcp.md, "What a history grant shares"). Text from the history is
//! only ever in the fields named `preview`, `pin_title` and `text`, so the MCP side can wrap those
//! as untrusted data and nothing else.

use crate::ai::{LimitError, MAX_CURSOR_CHARS, MAX_QUERY_CHARS};
use serde::{Deserialize, Serialize};

/// The most items one page holds, and what a page holds when `limit` is left out.
pub const MAX_HISTORY_LIMIT: u32 = 20;
pub const DEFAULT_HISTORY_LIMIT: u32 = 10;
/// How many items the recent-items resource shows.
pub const RECENT_ITEMS: u32 = 10;
/// A preview is at most this many characters.
pub const PREVIEW_CHARS: usize = 200;
/// `history_get` returns this many characters when `max_chars` is left out, and never more than
/// the cap.
pub const DEFAULT_GET_CHARS: u32 = 4_000;
pub const MAX_GET_CHARS: u32 = 16_000;
/// The longest `source_app`, `since` and `until`, in characters.
pub const MAX_SOURCE_CHARS: usize = 100;
pub const MAX_DATE_CHARS: usize = 40;

/// How a search text is read (the modes of ClipCraft's own search).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryMode {
    /// The words, in any case.
    Exact,
    /// The letters in order, with anything between.
    Fuzzy,
    /// A regular expression.
    Pattern,
}

/// `history_search`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistorySearch {
    /// What to look for in the text and in the title of a pinned item. Nothing: every item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// How `query` is read. Nothing: the mode the person chose in ClipCraft's Settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<HistoryMode>,
    /// Only items copied at or after this time: an RFC 3339 time or a date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Only items copied before this time: an RFC 3339 time or a date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Only items copied from an app whose name has this text in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    /// Only pinned (true) or only unpinned (false) items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    /// How many to return, 1 to [`MAX_HISTORY_LIMIT`].
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// What an earlier answer's `next_cursor` said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

fn default_limit() -> u32 {
    DEFAULT_HISTORY_LIMIT
}

impl HistorySearch {
    /// The limits of the fields; the error says which one is wrong.
    pub fn check(&self) -> Result<(), LimitError> {
        if !(1..=MAX_HISTORY_LIMIT).contains(&self.limit) {
            return Err(LimitError(format!(
                "`limit` is from 1 to {MAX_HISTORY_LIMIT}"
            )));
        }
        for (name, value, max) in [
            ("query", &self.query, MAX_QUERY_CHARS),
            ("since", &self.since, MAX_DATE_CHARS),
            ("until", &self.until, MAX_DATE_CHARS),
            ("source_app", &self.source_app, MAX_SOURCE_CHARS),
            ("cursor", &self.cursor, MAX_CURSOR_CHARS),
        ] {
            if value.as_deref().is_some_and(|v| v.chars().count() > max) {
                return Err(LimitError(format!(
                    "`{name}` is longer than {max} characters"
                )));
            }
        }
        Ok(())
    }
}

/// `history_get`'s `max_chars`: 1 to [`MAX_GET_CHARS`].
pub fn check_max_chars(max_chars: u32) -> Result<(), LimitError> {
    if (1..=MAX_GET_CHARS).contains(&max_chars) {
        Ok(())
    } else {
        Err(LimitError(format!(
            "`max_chars` is from 1 to {MAX_GET_CHARS}"
        )))
    }
}

/// One item in a page: its facts and the start of its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: u64,
    /// When it was last copied, as an RFC 3339 time in UTC.
    pub copied_at: String,
    /// The app it was copied from, when ClipCraft knew it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    /// Why `source_app` is missing (`unknown` or `unnamed`); nothing when it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app_reason: Option<String>,
    /// The language it is shown as code in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    pub pinned: bool,
    /// The title the person gave a pinned item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_title: Option<String>,
    /// How many characters the whole text has.
    pub chars: u64,
    /// The first [`PREVIEW_CHARS`] characters, cleaned of control and invisible characters.
    pub preview: String,
}

/// One page of items.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    /// Pass it as `cursor` for the next page; nothing on the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// How many items matched, among the ones that may be shared at all.
    pub total: u64,
    /// The search ran out of its time or its work before it had looked at every item: there may
    /// be more matches than `total` says.
    #[serde(default)]
    pub incomplete: bool,
    /// The person's time zone (IANA name), the one to show the UTC times in. Empty from an app
    /// that does not tell it.
    #[serde(default)]
    pub time_zone: String,
}

/// One item's text, cut to the length asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryBody {
    pub id: u64,
    pub copied_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_app_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_title: Option<String>,
    /// How many characters the whole text has.
    pub chars: u64,
    /// The text, as it was copied, up to `max_chars` characters of it.
    pub text: String,
    /// The text was longer than `max_chars`: `text` is its start.
    pub truncated: bool,
    /// The text holds control, invisible or direction characters (it is not tidier than it looks).
    pub has_hidden_characters: bool,
    /// The person's time zone (IANA name); see [`HistoryPage::time_zone`].
    #[serde(default)]
    pub time_zone: String,
}

/// Why an item has no `source_app`: ClipCraft did not see which app the copy came from (the copy
/// was made by ClipCraft itself, when no app was in front, or before ClipCraft noted the app).
pub const SOURCE_UNKNOWN: &str = "unknown";
/// The app was seen but the system gave it no name.
pub const SOURCE_UNNAMED: &str = "unnamed";

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> HistorySearch {
        HistorySearch {
            query: None,
            mode: None,
            since: None,
            until: None,
            source_app: None,
            pinned: None,
            limit: DEFAULT_HISTORY_LIMIT,
            cursor: None,
        }
    }

    #[test]
    fn the_limits_of_a_search_are_checked() {
        assert!(base().check().is_ok());
        for limit in [0, MAX_HISTORY_LIMIT + 1] {
            assert!(HistorySearch { limit, ..base() }.check().is_err());
        }
        assert!(
            HistorySearch {
                limit: MAX_HISTORY_LIMIT,
                ..base()
            }
            .check()
            .is_ok()
        );
        let long = |n: usize| Some("x".repeat(n + 1));
        let bad = [
            HistorySearch {
                query: long(MAX_QUERY_CHARS),
                ..base()
            },
            HistorySearch {
                since: long(MAX_DATE_CHARS),
                ..base()
            },
            HistorySearch {
                until: long(MAX_DATE_CHARS),
                ..base()
            },
            HistorySearch {
                source_app: long(MAX_SOURCE_CHARS),
                ..base()
            },
            HistorySearch {
                cursor: long(MAX_CURSOR_CHARS),
                ..base()
            },
        ];
        for b in bad {
            assert!(b.check().is_err());
        }
    }

    #[test]
    fn max_chars_is_capped() {
        assert!(check_max_chars(1).is_ok());
        assert!(check_max_chars(MAX_GET_CHARS).is_ok());
        assert!(check_max_chars(0).is_err());
        assert!(check_max_chars(MAX_GET_CHARS + 1).is_err());
    }

    #[test]
    fn an_unknown_search_field_is_refused() {
        assert!(serde_json::from_str::<HistorySearch>(r#"{"limit":3,"extra":1}"#).is_err());
        let ok: HistorySearch = serde_json::from_str(r#"{"mode":"pattern"}"#).unwrap_or(base());
        assert_eq!(ok.mode, Some(HistoryMode::Pattern));
        assert_eq!(ok.limit, DEFAULT_HISTORY_LIMIT);
    }
}
