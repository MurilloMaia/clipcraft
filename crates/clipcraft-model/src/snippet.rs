//! Snippets and the folders that hold them: what `snippets/<folder>.json` files and exports
//! contain.

use crate::Lang;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snippet {
    pub id: u64,
    pub title: String,
    pub content: String,
    /// A picture snippet: its size (the picture itself is saved next to the history's).
    #[serde(default)]
    pub image: Option<(usize, usize)>,
    /// A global shortcut that pastes this snippet straight away (may be empty).
    #[serde(default)]
    pub hotkey: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub uses: u32,
    /// Shown as code in this language (None: plain text).
    #[serde(default)]
    pub lang: Option<Lang>,
    /// What this snippet is for (optional). The quick pop-up shows it in a side panel after
    /// the selection rests on the snippet for a moment.
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub snippets: Vec<Snippet>,
    /// A global shortcut that opens the quick pop-up with just this folder (may be empty).
    #[serde(default)]
    pub hotkey: String,
    /// The top-level folder this one is inside (None: a top-level folder). The tree is kept in
    /// flat order in the file; see `folder_tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    /// The one folder that holds the snippets that are in no folder ("No folder").
    #[serde(default, skip_serializing_if = "is_false")]
    pub loose: bool,
    /// Its sub-folders are folded away in the sidebar.
    #[serde(default, skip_serializing_if = "is_false")]
    pub collapsed: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A snippets file from before folders in folders (#229) reads, and is written back without
    /// any of the tree's fields; a folder that uses them writes them.
    #[test]
    fn the_trees_fields_are_written_only_when_used() {
        let old = r#"[{"id":1,"name":"Replies","enabled":true,"snippets":[
            {"id":2,"title":"Thanks","content":"Thank you","image":null,"hotkey":"","created":5,"uses":3,"lang":null,"description":""}
        ],"hotkey":"Ctrl+Alt+R"}]"#;
        let folders: Vec<Folder> = serde_json::from_str(old).unwrap();
        assert_eq!(
            (folders[0].parent, folders[0].loose, folders[0].collapsed),
            (None, false, false)
        );
        let written = serde_json::to_string(&folders).unwrap();
        for key in ["parent", "loose", "collapsed"] {
            assert!(!written.contains(key), "{key} in {written}");
        }
        assert!(written.contains(r#""hotkey":"Ctrl+Alt+R""#));

        let sub = Folder {
            id: 9,
            parent: Some(1),
            loose: true,
            collapsed: true,
            ..Folder::default()
        };
        let written = serde_json::to_string(&sub).unwrap();
        assert!(
            written.contains(r#""parent":1,"loose":true,"collapsed":true"#),
            "{written}"
        );
        let back: Folder = serde_json::from_str(&written).unwrap();
        assert_eq!(
            (back.parent, back.loose, back.collapsed),
            (Some(1), true, true)
        );
    }

    /// Only a snippet's title and content are required; everything added later reads as empty.
    #[test]
    fn a_snippet_needs_only_its_title_and_content() {
        let s: Snippet = serde_json::from_str(r#"{"id":4,"title":"Min","content":"c"}"#).unwrap();
        assert_eq!((s.image, s.uses, s.created, s.lang), (None, 0, 0, None));
        assert!(s.hotkey.is_empty() && s.description.is_empty());
        let back: Snippet = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(
            (back.id, back.title, back.content),
            (4, "Min".into(), "c".into())
        );
    }
}
