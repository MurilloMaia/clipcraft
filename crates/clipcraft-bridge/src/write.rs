//! What the MCP server says to the app to save, change and delete snippets (#316, #362), and the
//! app's answer: `snippet_create`, `snippets_create`, `snippet_update`, `snippet_from_history`
//! and `snippet_delete`.
//!
//! Plain data with its serde and the limits of its fields, like [`crate::ai`]. Whether a caller
//! may write, whether the person must say yes first, and what a folder path means are the app's
//! (`ai_bridge/writes.rs`). The answer holds ids and a folder path only, never the text that was
//! written.

use crate::ai::LimitError;
use serde::{Deserialize, Serialize};

/// The longest title, in characters.
pub const MAX_TITLE_CHARS: usize = 200;
/// The longest description, in characters.
pub const MAX_DESCRIPTION_CHARS: usize = 500;
/// The longest snippet text, in characters.
pub const MAX_CONTENT_CHARS: usize = 50_000;
/// The longest folder path, in characters ("Folder" or "Folder/Sub-folder").
pub const MAX_FOLDER_CHARS: usize = 200;
/// The longest language tag, in characters (the app knows the real ones).
pub const MAX_LANG_CHARS: usize = 16;
/// What `lang` says to take the language off: show the snippet as plain text.
pub const LANG_PLAIN: &str = "plain";

fn too_long(name: &str, max: usize, unit: &str) -> LimitError {
    LimitError(format!("`{name}` is longer than {max} {unit}"))
}

fn check_len(name: &str, value: &str, max: usize) -> Result<(), LimitError> {
    if value.chars().count() > max {
        return Err(too_long(name, max, "characters"));
    }
    Ok(())
}

fn check_optional(name: &str, value: Option<&String>, max: usize) -> Result<(), LimitError> {
    value.map_or(Ok(()), |v| check_len(name, v, max))
}

/// `snippet_create`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetCreate {
    pub title: String,
    pub content: String,
    /// A folder: its id, or its path ("Support" or "Support/Mail"). A folder that is not there
    /// is made, if the grant allows it (it does). Nothing: the folder ClipCraft saves to when
    /// the person makes a snippet without choosing one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A language tag (`py`, `sh`, ...) to show it as code; `plain` or nothing for plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

impl SnippetCreate {
    /// The limits of the fields; the error says which one is wrong.
    pub fn check(&self) -> Result<(), LimitError> {
        if self.title.trim().is_empty() {
            return Err(LimitError("`title` is empty".into()));
        }
        if self.content.trim().is_empty() {
            return Err(LimitError("`content` is empty".into()));
        }
        check_len("title", &self.title, MAX_TITLE_CHARS)?;
        check_len("content", &self.content, MAX_CONTENT_CHARS)?;
        check_optional("folder", self.folder.as_ref(), MAX_FOLDER_CHARS)?;
        check_optional(
            "description",
            self.description.as_ref(),
            MAX_DESCRIPTION_CHARS,
        )?;
        check_optional("lang", self.lang.as_ref(), MAX_LANG_CHARS)
    }
}

/// `snippets_create` takes at most this many items (#380).
pub const MAX_SNIPPETS_CREATE_ITEMS: usize = 50;
/// All the `content` of one `snippets_create` together, in characters: fifty full-size snippets
/// would not fit one request, and the person is asked about what the batch holds.
pub const MAX_SNIPPETS_CREATE_CHARS: usize = 500_000;

/// `snippets_create`'s parameters (#380): several snippets in one call, saved all or none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetsCreate {
    /// The snippets, in order; each is what `snippet_create` takes.
    pub items: Vec<SnippetCreate>,
}

impl SnippetsCreate {
    /// From 1 to [`MAX_SNIPPETS_CREATE_ITEMS`] items, each within the limits of `snippet_create`;
    /// the error names the item (counting from 0) and the field that is wrong.
    pub fn check(&self) -> Result<(), LimitError> {
        if self.items.is_empty() || self.items.len() > MAX_SNIPPETS_CREATE_ITEMS {
            return Err(LimitError(format!(
                "`items` has from 1 to {MAX_SNIPPETS_CREATE_ITEMS} items"
            )));
        }
        let mut chars = 0usize;
        for (i, item) in self.items.iter().enumerate() {
            item.check()
                .map_err(|e| LimitError(format!("items[{i}]: {}", e.0)))?;
            chars = chars.saturating_add(item.content.chars().count());
        }
        if chars > MAX_SNIPPETS_CREATE_CHARS {
            return Err(LimitError(format!(
                "the `content` of all the items together is longer than {MAX_SNIPPETS_CREATE_CHARS} characters; send fewer items"
            )));
        }
        Ok(())
    }
}

/// `snippet_update`'s parameters: the fields to change; what is left out stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetUpdate {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A language tag, or `plain` to take it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Move it to this folder (an id or a path, made if it is not there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

impl SnippetUpdate {
    /// At least one field to change, and the limits of the fields.
    pub fn check(&self) -> Result<(), LimitError> {
        if self.title.is_none()
            && self.content.is_none()
            && self.description.is_none()
            && self.lang.is_none()
            && self.folder.is_none()
        {
            return Err(LimitError(
                "give at least one of `title`, `content`, `description`, `lang` and `folder`"
                    .into(),
            ));
        }
        if self.title.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(LimitError("`title` is empty".into()));
        }
        if self.content.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(LimitError("`content` is empty".into()));
        }
        check_optional("title", self.title.as_ref(), MAX_TITLE_CHARS)?;
        check_optional("content", self.content.as_ref(), MAX_CONTENT_CHARS)?;
        check_optional("folder", self.folder.as_ref(), MAX_FOLDER_CHARS)?;
        check_optional(
            "description",
            self.description.as_ref(),
            MAX_DESCRIPTION_CHARS,
        )?;
        check_optional("lang", self.lang.as_ref(), MAX_LANG_CHARS)
    }
}

/// `snippet_from_history`'s parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetFromHistory {
    /// The history item's id.
    pub clip_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Nothing: the first line of the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl SnippetFromHistory {
    /// The limits of the fields; the error says which one is wrong.
    pub fn check(&self) -> Result<(), LimitError> {
        if self.title.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(LimitError("`title` is empty".into()));
        }
        check_optional("title", self.title.as_ref(), MAX_TITLE_CHARS)?;
        check_optional("folder", self.folder.as_ref(), MAX_FOLDER_CHARS)
    }
}

/// `snippet_delete` takes at most this many ids.
pub const MAX_SNIPPET_DELETE_IDS: usize = 50;

/// `snippet_delete`'s parameters (#362): snippets by id, or a folder with what is in it. Exactly
/// one of the two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetDelete {
    /// The snippets' ids, from `snippets_list`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<u64>,
    /// A folder: its id, or its path ("Support" or "Support/Mail"). It goes with its snippets
    /// and sub-folders, when the tool may see all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

impl SnippetDelete {
    /// Ids or a folder, not both, within the limits.
    pub fn check(&self) -> Result<(), LimitError> {
        let folder = self
            .folder
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty());
        match (self.ids.is_empty(), folder) {
            (true, None) => Err(LimitError("give `ids` or `folder`".into())),
            (false, Some(_)) => Err(LimitError("give `ids` or `folder`, not both".into())),
            (false, None) if self.ids.len() > MAX_SNIPPET_DELETE_IDS => Err(LimitError(format!(
                "`ids` has from 1 to {MAX_SNIPPET_DELETE_IDS} ids"
            ))),
            _ => check_optional("folder", self.folder.as_ref(), MAX_FOLDER_CHARS),
        }
    }
}

/// What `snippet_delete` did: counts only, never a title or a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetsDeleted {
    /// Snippets deleted; the person can undo it for a few seconds.
    pub snippets: u32,
    /// Folders deleted with them (a folder goes only when everything in it goes).
    pub folders: u32,
}

/// What `snippets_create` did (#380): one [`Saved`] per item, in the order given, and how many
/// folders were made in all. Ids and where, never the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetsSaved {
    pub items: Vec<Saved>,
    pub created_folders: u32,
}

/// What a write did: ids and where, never the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// The snippet's id.
    pub id: u64,
    pub folder_id: u64,
    /// "Folder" or "Folder/Sub-folder": the form `folder` takes in the write tools.
    pub folder_path: String,
    /// The same as a list, one name a level (unambiguous even for a name with a "/" in it).
    #[serde(default)]
    pub folder: Vec<String>,
    /// How many folders had to be made for it (0, 1 or 2).
    pub created_folders: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create() -> SnippetCreate {
        SnippetCreate {
            title: "Deploy".into(),
            content: "kubectl rollout status".into(),
            folder: None,
            description: None,
            lang: None,
        }
    }

    #[test]
    fn a_create_needs_a_title_and_text_within_the_limits() {
        assert!(create().check().is_ok());
        let long = |n: usize| "x".repeat(n);
        for bad in [
            SnippetCreate {
                title: "  ".into(),
                ..create()
            },
            SnippetCreate {
                content: "\n ".into(),
                ..create()
            },
            SnippetCreate {
                title: long(MAX_TITLE_CHARS + 1),
                ..create()
            },
            SnippetCreate {
                content: long(MAX_CONTENT_CHARS + 1),
                ..create()
            },
            SnippetCreate {
                folder: Some(long(MAX_FOLDER_CHARS + 1)),
                ..create()
            },
            SnippetCreate {
                description: Some(long(MAX_DESCRIPTION_CHARS + 1)),
                ..create()
            },
            SnippetCreate {
                lang: Some(long(MAX_LANG_CHARS + 1)),
                ..create()
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        let at_the_limit = SnippetCreate {
            title: long(MAX_TITLE_CHARS),
            content: long(MAX_CONTENT_CHARS),
            ..create()
        };
        assert!(at_the_limit.check().is_ok());
    }

    #[test]
    fn a_batch_create_has_from_one_to_fifty_items_that_each_pass_the_single_checks() {
        let batch = |n: usize| SnippetsCreate {
            items: vec![create(); n],
        };
        assert!(batch(1).check().is_ok());
        assert!(batch(MAX_SNIPPETS_CREATE_ITEMS).check().is_ok());
        assert!(batch(0).check().is_err(), "nothing to save");
        assert!(batch(MAX_SNIPPETS_CREATE_ITEMS + 1).check().is_err());
        // An item that is wrong is named by its index, counting from 0.
        let mut items = vec![create(); 3];
        items[2].title = " ".into();
        let e = SnippetsCreate { items }.check().unwrap_err();
        assert!(e.0.starts_with("items[2]: "), "{}", e.0);
        // The texts together stay within one request.
        let big = SnippetCreate {
            content: "x".repeat(MAX_CONTENT_CHARS),
            ..create()
        };
        let many = SnippetsCreate {
            items: vec![big; MAX_SNIPPETS_CREATE_ITEMS],
        };
        assert!(many.check().is_err());
        assert!(serde_json::from_str::<SnippetsCreate>(r#"{"items":[],"x":1}"#).is_err());
        assert!(serde_json::from_str::<SnippetsCreate>(r#"{"items":[{"title":"a"}]}"#).is_err());
    }

    #[test]
    fn an_update_names_something_to_change() {
        let none = SnippetUpdate {
            id: 1,
            title: None,
            content: None,
            description: None,
            lang: None,
            folder: None,
        };
        assert!(none.check().is_err());
        for one in [
            SnippetUpdate {
                title: Some("T".into()),
                ..none.clone()
            },
            SnippetUpdate {
                lang: Some(LANG_PLAIN.into()),
                ..none.clone()
            },
            SnippetUpdate {
                description: Some(String::new()),
                ..none.clone()
            },
            SnippetUpdate {
                folder: Some("A/B".into()),
                ..none.clone()
            },
        ] {
            assert!(one.check().is_ok(), "{one:?}");
        }
        // A title or text cannot be taken away, a description can.
        assert!(
            SnippetUpdate {
                title: Some(" ".into()),
                ..none.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            SnippetUpdate {
                content: Some(String::new()),
                ..none
            }
            .check()
            .is_err()
        );
    }

    #[test]
    fn a_delete_names_ids_or_a_folder_within_the_limits() {
        let ids = |n: usize| SnippetDelete {
            ids: (1..=n as u64).collect(),
            folder: None,
        };
        let folder = |f: &str| SnippetDelete {
            ids: Vec::new(),
            folder: Some(f.into()),
        };
        assert!(ids(1).check().is_ok());
        assert!(ids(MAX_SNIPPET_DELETE_IDS).check().is_ok());
        assert!(ids(MAX_SNIPPET_DELETE_IDS + 1).check().is_err());
        assert!(ids(0).check().is_err(), "nothing named");
        assert!(folder("Support/Mail").check().is_ok());
        assert!(
            folder("  ").check().is_err(),
            "a blank folder names nothing"
        );
        assert!(folder(&"x".repeat(MAX_FOLDER_CHARS + 1)).check().is_err());
        let both = SnippetDelete {
            ids: vec![1],
            folder: Some("A".into()),
        };
        assert!(both.check().is_err(), "ids or a folder, never both");
        assert!(serde_json::from_str::<SnippetDelete>(r#"{"ids":[1],"all":true}"#).is_err());
        assert!(serde_json::from_str::<SnippetDelete>(r#"{"ids":["1"]}"#).is_err());
    }

    #[test]
    fn from_history_limits_and_unknown_fields() {
        let ok = SnippetFromHistory {
            clip_id: 3,
            folder: Some("Notes".into()),
            title: Some("T".into()),
        };
        assert!(ok.check().is_ok());
        assert!(
            SnippetFromHistory {
                title: Some(String::new()),
                ..ok.clone()
            }
            .check()
            .is_err()
        );
        assert!(serde_json::from_str::<SnippetFromHistory>(r#"{"clip_id":1,"text":"x"}"#).is_err());
        assert!(
            serde_json::from_str::<SnippetCreate>(r#"{"title":"a","content":"b","x":1}"#).is_err()
        );
    }
}
