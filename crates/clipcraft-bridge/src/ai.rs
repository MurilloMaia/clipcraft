//! What the MCP server (`clipcraft-cli mcp`, #315) says to the running app besides the control
//! commands: who it is ([`Credentials`]), the pairing handshake, and the read-only snippet and
//! status requests with their answers.
//!
//! These are plain data with their serde. They carry no policy: whether a caller may ask is the
//! app's [`crate::auth::Authorizer`], and what the answer holds is the app's. Text that comes
//! from a snippet or the clipboard is only ever in the fields named `content`, `text`,
//! `preview` and `title`, so the MCP side can wrap those fields as untrusted data and nothing
//! else (docs/dev/mcp.md, "Prompt injection").

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The longest client id and token, in characters. A token ClipCraft makes is 64 hex digits.
pub const MAX_CREDENTIAL_CHARS: usize = 128;
/// How many `{ask:Label}` answers a render takes, and the longest label and value (characters).
pub const MAX_ANSWERS: usize = 20;
pub const MAX_ANSWER_LABEL_CHARS: usize = 100;
pub const MAX_ANSWER_VALUE_CHARS: usize = 10_000;
/// The most snippets one list page holds, and what a page holds when `limit` is left out.
pub const MAX_LIST_LIMIT: u32 = 50;
pub const DEFAULT_LIST_LIMIT: u32 = 20;
/// The longest search text, folder name and cursor, in characters.
pub const MAX_QUERY_CHARS: usize = 200;
pub const MAX_CURSOR_CHARS: usize = 64;
/// The longest claim code, in characters (the pairing handshake, see [`crate::protocol::Command::AiPair`]).
pub const MAX_CLAIM_CHARS: usize = 128;

/// What an MCP client proves with every request: the id ClipCraft gave it at approval, and the
/// token made then (docs/dev/mcp.md decision 1; the app keeps only a hash of the token). `Debug`
/// never shows the token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    pub client_id: String,
    pub token: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("client_id", &self.client_id)
            .field("token", &"<hidden>")
            .finish()
    }
}

/// Is `s` a short word with no space or control character (an id, a token, a claim code)?
fn plain_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= MAX_CREDENTIAL_CHARS
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
}

impl Credentials {
    /// Both parts are present and are plain words: what may be compared and written to a log.
    pub fn is_valid(&self) -> bool {
        plain_word(&self.client_id) && plain_word(&self.token)
    }
}

/// `snippets_list`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListParams {
    /// A folder: its id (`folder_id` of an earlier answer) or its name, "Folder" or
    /// "Folder/Sub-folder". Nothing: every folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Text that must be in the title, the description or the text of the snippet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// How many to return, 1 to [`MAX_LIST_LIMIT`].
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// What an earlier answer's `next_cursor` said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

fn default_limit() -> u32 {
    DEFAULT_LIST_LIMIT
}

/// A field over its limit: the message says which one.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct LimitError(pub String);

impl ListParams {
    /// The limits of the fields; the error says which one is wrong.
    pub fn check(&self) -> Result<(), LimitError> {
        if !(1..=MAX_LIST_LIMIT).contains(&self.limit) {
            return Err(LimitError(format!("`limit` is from 1 to {MAX_LIST_LIMIT}")));
        }
        for (name, value, max) in [
            ("folder", &self.folder, MAX_QUERY_CHARS),
            ("query", &self.query, MAX_QUERY_CHARS),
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

/// `snippet_render`'s answers to the `{ask:Label}` fields: label to value, sorted by label.
pub type Answers = BTreeMap<String, String>;

/// The limits of an `answers` object; the error says which one is wrong.
pub fn check_answers(answers: &Answers) -> Result<(), LimitError> {
    if answers.len() > MAX_ANSWERS {
        return Err(LimitError(format!("at most {MAX_ANSWERS} answers")));
    }
    for (label, value) in answers {
        if label.chars().count() > MAX_ANSWER_LABEL_CHARS {
            return Err(LimitError(format!(
                "a label is longer than {MAX_ANSWER_LABEL_CHARS} characters"
            )));
        }
        if value.chars().count() > MAX_ANSWER_VALUE_CHARS {
            return Err(LimitError(format!(
                "an answer is longer than {MAX_ANSWER_VALUE_CHARS} characters"
            )));
        }
    }
    Ok(())
}

/// One snippet in a list. `title`, `description` and `preview` are the person's text, cleaned of
/// control, hidden and direction characters and cut short.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetItem {
    pub id: u64,
    pub title: String,
    pub folder_id: u64,
    /// "Folder" or "Folder/Sub-folder", the form `folder` takes in `snippet_create` and
    /// `snippet_update`; empty for a snippet in no folder.
    pub folder_path: String,
    /// The same as a list, one name a level: `["Folder", "Sub-folder"]`; empty for no folder. A
    /// name with a "/" in it is only unambiguous here (use `folder_id` to name that folder).
    #[serde(default)]
    pub folder: Vec<String>,
    pub description: String,
    /// The language it is shown as code in, if any (`rust`, `sh`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    pub uses: u32,
    /// The `{ask:Label}` labels the snippet needs answers for.
    pub placeholders: Vec<String>,
    pub preview: String,
}

/// One page of snippets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetPage {
    pub items: Vec<SnippetItem>,
    /// Pass it as `cursor` for the next page; nothing on the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// How many snippets matched in all.
    pub total: u64,
}

/// One snippet, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetBody {
    pub id: u64,
    pub title: String,
    /// The text as saved, placeholders and all.
    pub content: String,
    pub description: String,
    /// "Folder" or "Folder/Sub-folder"; see [`SnippetItem::folder_path`].
    pub folder_path: String,
    /// The path as a list; see [`SnippetItem::folder`].
    #[serde(default)]
    pub folder: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// The `{ask:Label}` labels, in the order they first appear.
    pub asks: Vec<String>,
    /// The text holds control, hidden or direction characters (an agent should not trust it
    /// more for looking tidy).
    pub has_hidden_characters: bool,
    /// The rules that kept the text back (#360): then `content` is a marker, not the text, and
    /// `asks` is empty. Names only, never what matched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withheld: Vec<String>,
}

/// A snippet filled in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rendered {
    pub text: String,
    /// How many characters of `text` come after the `{cursor}` mark; nothing without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chars_after_cursor: Option<u64>,
    /// What could not be filled: an `{ask:Label}` with no answer (the label), and `clipboard`
    /// when the clipboard was left as written (this client may not read it, or it holds nothing
    /// that may be shared).
    pub unfilled: Vec<String>,
    pub has_hidden_characters: bool,
}

/// The scopes a paired client holds right now, by name (`control`, `snippets:read`, ...), in the
/// order of [`crate::protocol::Scope::ALL`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantList {
    /// The name ClipCraft shows for the client.
    pub client: String,
    pub scopes: Vec<String>,
}

/// Where a pairing request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairState {
    /// The person has not answered yet.
    Pending,
    /// Approved: `client_id` and `token` are in the answer (once: the app keeps no copy of the
    /// token itself after a few minutes).
    Approved,
    Denied,
    Expired,
    /// Never asked, forgotten, or the claim code is not the one that asked.
    Unknown,
}

/// The answer to `ai_pair_status`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairStatus {
    pub state: PairState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl std::fmt::Debug for PairStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PairStatus")
            .field("state", &self.state)
            .field("client_id", &self.client_id)
            .field("token", &self.token.as_ref().map(|_| "<hidden>"))
            .finish()
    }
}

impl PairStatus {
    pub fn of(state: PairState) -> Self {
        Self {
            state,
            client_id: None,
            token: None,
        }
    }

    pub fn approved(client_id: String, token: String) -> Self {
        Self {
            state: PairState::Approved,
            client_id: Some(client_id),
            token: Some(token),
        }
    }
}

/// A claim code is a plain word (see [`Credentials::is_valid`]) of at most [`MAX_CLAIM_CHARS`].
pub fn claim_is_valid(claim: &str) -> bool {
    plain_word(claim) && claim.chars().count() <= MAX_CLAIM_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_never_shows_in_debug_output() {
        let c = Credentials {
            client_id: "c1".into(),
            token: "sekrit-token".into(),
        };
        assert!(!format!("{c:?}").contains("sekrit"));
        let s = PairStatus::approved("c1".into(), "sekrit-token".into());
        assert!(!format!("{s:?}").contains("sekrit"));
    }

    #[test]
    fn credentials_are_short_plain_words() {
        let ok = |id: &str, token: &str| {
            Credentials {
                client_id: id.into(),
                token: token.into(),
            }
            .is_valid()
        };
        assert!(ok("c1", &"a".repeat(64)));
        assert!(!ok("", "t"));
        assert!(!ok("c1", ""));
        assert!(!ok("c 1", "t"));
        assert!(!ok("c1", "t\n"));
        assert!(!ok("c1", &"a".repeat(MAX_CREDENTIAL_CHARS + 1)));
    }

    #[test]
    fn list_limits_are_checked() {
        let base = ListParams {
            folder: None,
            query: None,
            limit: 20,
            cursor: None,
        };
        assert!(base.check().is_ok());
        for limit in [0, MAX_LIST_LIMIT + 1] {
            assert!(
                ListParams {
                    limit,
                    ..base.clone()
                }
                .check()
                .is_err()
            );
        }
        assert!(
            ListParams {
                limit: MAX_LIST_LIMIT,
                ..base.clone()
            }
            .check()
            .is_ok()
        );
        let long = Some("x".repeat(MAX_QUERY_CHARS + 1));
        assert!(
            ListParams {
                query: long.clone(),
                ..base.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            ListParams {
                folder: long,
                ..base.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            ListParams {
                cursor: Some("x".repeat(MAX_CURSOR_CHARS + 1)),
                ..base
            }
            .check()
            .is_err()
        );
    }

    #[test]
    fn answers_are_limited() {
        let mut a = Answers::new();
        assert!(check_answers(&a).is_ok());
        a.insert("Name".into(), "x".repeat(MAX_ANSWER_VALUE_CHARS));
        assert!(check_answers(&a).is_ok());
        a.insert("Name".into(), "x".repeat(MAX_ANSWER_VALUE_CHARS + 1));
        assert!(check_answers(&a).is_err());
        let many: Answers = (0..=MAX_ANSWERS)
            .map(|i| (i.to_string(), String::new()))
            .collect();
        assert!(check_answers(&many).is_err());
    }
}
