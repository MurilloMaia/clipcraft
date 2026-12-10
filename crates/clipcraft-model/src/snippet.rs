//! Snippets and the folders that hold them: what `snippets/<folder>.json` files and exports
//! contain.

use crate::Lang;
use serde::{Deserialize, Serialize};

/// The `kind` of an [`Origin`] that an AI tool made through the MCP server (#316).
pub const ORIGIN_AI: &str = "ai";

/// Who made a snippet, when it was not the person (#316). Written only for a snippet an AI tool
/// made; a snippet the person made has none, so a file from before this field reads and is
/// written back byte for byte. Every field but `kind` reads as empty when missing, and a value
/// that is not an object reads as no origin at all (see `lenient_origin`): a file with a field a
/// newer build adds is never refused for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// `"ai"` today. Another word is kept as it is and treated as not made by an AI tool.
    #[serde(default)]
    pub kind: String,
    /// The name the person gave the tool when they paired it (what Settings → AI tools shows).
    #[serde(default)]
    pub client: String,
    /// ClipCraft's id of that paired tool (`c1`, never reused), so the tool's own snippets can be
    /// told from another tool's that has the same name. Empty when not known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub client_id: String,
    /// When it was made (seconds since 1970).
    #[serde(default)]
    pub at: u64,
    /// The person changed the snippet's text since. The origin stays (it is still where it came
    /// from); this says the words are no longer only the tool's.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edited: bool,
}

impl Origin {
    /// A snippet that the paired tool `client_id`, called `client`, made at `at`.
    pub fn ai(client: &str, client_id: &str, at: u64) -> Self {
        Self {
            kind: ORIGIN_AI.to_string(),
            client: client.to_string(),
            client_id: client_id.to_string(),
            at,
            edited: false,
        }
    }

    /// Was it made by an AI tool?
    pub fn is_ai(&self) -> bool {
        self.kind == ORIGIN_AI
    }
}

/// An `origin` read leniently: anything that is not an object with the fields above is no origin,
/// so a snippet is never lost for a field it carries.
pub fn lenient_origin<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Origin>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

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
    #[serde(default, deserialize_with = "crate::lenient_lang")]
    pub lang: Option<Lang>,
    /// What this snippet is for (optional). The quick pop-up shows it in a side panel after
    /// the selection rests on the snippet for a moment.
    #[serde(default)]
    pub description: String,
    /// Who made it, when it was an AI tool (#316). Left out of the file for a snippet the person
    /// made.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_origin"
    )]
    pub origin: Option<Origin>,
}

impl Snippet {
    /// Was it made by an AI tool?
    pub fn made_by_ai(&self) -> bool {
        self.origin.as_ref().is_some_and(Origin::is_ai)
    }

    /// The person changed its text: a snippet an AI tool made says so from now on. Nothing for
    /// any other snippet.
    pub fn mark_edited(&mut self) {
        if let Some(o) = self.origin.as_mut() {
            o.edited = true;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// False: the person keeps this folder, its sub-folders and their snippets away from AI
    /// tools (#360, docs/specs/sensitive-text-rules.md section 5). Over the MCP server such a
    /// folder does not exist, its name included. Written only when false, so a file that never
    /// uses it is written back byte for byte, and read as true when missing, so every older
    /// file keeps sharing as it did. Any value that is not a boolean reads as kept away.
    #[serde(
        default = "shared",
        skip_serializing_if = "is_true",
        deserialize_with = "lenient_shared"
    )]
    pub share_with_ai: bool,
    /// Who made the folder, when an AI tool did (#360): a folder a tool created by naming a path
    /// that was not there. Written only when set and read leniently, as `Snippet::origin` is; an
    /// older ClipCraft ignores it. The person's own folders have none, and renaming a folder
    /// clears it (the name is then the person's).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_origin"
    )]
    pub origin: Option<Origin>,
    /// Kept away from AI tools by a tool's own deletion of it (#362, #368): it stayed, kept away,
    /// only because it holds what does not exist for the tool (a kept sub-folder, or snippets a
    /// rule hides by their title or description). For the tool the folder went, so it is not
    /// counted as a folder the person keeps away unless it holds a snippet a tool could count
    /// (the no-oracle rule, D7). Written only when true; an older ClipCraft ignores it. The
    /// person's own choice to share or keep the folder clears it, and so does Undo.
    #[serde(
        default,
        skip_serializing_if = "is_false",
        deserialize_with = "lenient_flag"
    )]
    pub kept_by_deletion: bool,
}

impl Folder {
    /// Was it created by an AI tool?
    pub fn made_by_ai(&self) -> bool {
        self.origin.as_ref().is_some_and(Origin::is_ai)
    }
}

impl Default for Folder {
    /// A folder with nothing set. It is shared with AI tools unless the person says otherwise,
    /// so a derived `Default` (which would read false) is not used.
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            enabled: false,
            snippets: Vec::new(),
            hotkey: String::new(),
            parent: None,
            loose: false,
            collapsed: false,
            share_with_ai: true,
            origin: None,
            kept_by_deletion: false,
        }
    }
}

fn shared() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

/// `share_with_ai` read leniently: a boolean as it is, anything else (a richer value a newer
/// build might write) as **kept away**, so the file still loads and the privacy choice errs on
/// the side of not sharing.
pub fn lenient_shared<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or(false))
}

/// A flag read leniently: a boolean as it is, anything else as false, so a value this build
/// cannot read never costs the folder.
pub fn lenient_flag<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or(false))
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

    /// #360: `share_with_ai` is written only when the folder is kept away from AI tools, so a
    /// file from before (or one that never uses it) is written back byte for byte; it reads as
    /// shared when missing, a boolean as it is, and anything else as kept away.
    #[test]
    fn share_with_ai_is_written_only_when_false() {
        let old =
            r#"[{"id":1,"name":"Replies","enabled":true,"snippets":[],"hotkey":"Ctrl+Alt+R"}]"#;
        let folders: Vec<Folder> = serde_json::from_str(old).unwrap();
        assert!(folders[0].share_with_ai);
        assert!(Folder::default().share_with_ai);
        let written = serde_json::to_string(&folders).unwrap();
        assert!(!written.contains("share_with_ai"), "{written}");
        assert_eq!(serde_json::to_string(&folders).unwrap(), written);

        let kept = Folder {
            share_with_ai: false,
            ..folders[0].clone()
        };
        let written = serde_json::to_string(&kept).unwrap();
        assert!(written.contains(r#""share_with_ai":false"#), "{written}");
        let back: Folder = serde_json::from_str(&written).unwrap();
        assert!(!back.share_with_ai);

        for (value, shared) in [
            ("true", true),
            ("false", false),
            (r#""no""#, false),
            ("0", false),
            (r#"{"mode":"later"}"#, false),
            ("null", false),
        ] {
            let text = format!(
                r#"{{"id":1,"name":"F","enabled":true,"snippets":[],"share_with_ai":{value}}}"#
            );
            let f: Folder = serde_json::from_str(&text).unwrap();
            assert_eq!(f.share_with_ai, shared, "{value}");
        }
    }

    /// #368: `kept_by_deletion` is written only when set, survives a round trip, is false in a
    /// file from before, and a value this build cannot read never costs the folder.
    #[test]
    fn kept_by_deletion_is_written_only_when_set() {
        let old = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"hotkey":""}"#;
        let f: Folder = serde_json::from_str(old).unwrap();
        assert!(!f.kept_by_deletion);
        assert!(
            !serde_json::to_string(&f)
                .unwrap()
                .contains("kept_by_deletion")
        );
        let marked = Folder {
            kept_by_deletion: true,
            ..f
        };
        let back: Folder = serde_json::from_str(&serde_json::to_string(&marked).unwrap()).unwrap();
        assert!(back.kept_by_deletion);
        for value in [r#""yes""#, "1", "null", "{}"] {
            let text = format!(
                r#"{{"id":1,"name":"F","enabled":true,"snippets":[],"kept_by_deletion":{value}}}"#
            );
            let f: Folder = serde_json::from_str(&text).unwrap();
            assert!(!f.kept_by_deletion, "{value}");
        }
    }

    /// #360: a folder's `origin` is written only for a folder an AI tool made, survives a round
    /// trip, and a value this build cannot read never costs the folder.
    #[test]
    fn a_folders_origin_is_written_only_when_set() {
        let old = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"hotkey":""}"#;
        let f: Folder = serde_json::from_str(old).unwrap();
        assert!(f.origin.is_none() && !f.made_by_ai());
        assert!(!serde_json::to_string(&f).unwrap().contains("origin"));
        let made = Folder {
            origin: Some(Origin::ai("Claude Desktop", "c2", 1_700_000_000)),
            ..f
        };
        let back: Folder = serde_json::from_str(&serde_json::to_string(&made).unwrap()).unwrap();
        assert!(back.made_by_ai());
        assert_eq!(back.origin.unwrap().client_id, "c2");
        let odd = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"origin":"later"}"#;
        let f: Folder = serde_json::from_str(odd).unwrap();
        assert!(f.origin.is_none());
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

    /// A snippet file from before `origin` reads, and is written back with no `origin`; one an AI
    /// tool made keeps its origin through a round trip; an origin a newer build wrote differently
    /// never loses the snippet.
    #[test]
    fn origin_is_written_only_for_a_snippet_an_ai_tool_made() {
        let old = r#"{"id":4,"title":"Min","content":"c","image":null,"hotkey":"","created":5,"uses":3,"lang":null,"description":""}"#;
        let s: Snippet = serde_json::from_str(old).unwrap();
        assert!(s.origin.is_none() && !s.made_by_ai());
        assert_eq!(serde_json::to_string(&s).unwrap(), old);

        let ai = Snippet {
            origin: Some(Origin::ai("Claude Desktop", "c2", 1_700_000_000)),
            ..s
        };
        let written = serde_json::to_string(&ai).unwrap();
        assert!(
            written.ends_with(
                r#""origin":{"kind":"ai","client":"Claude Desktop","client_id":"c2","at":1700000000}}"#
            ),
            "{written}"
        );
        let back: Snippet = serde_json::from_str(&written).unwrap();
        assert_eq!(back.origin, ai.origin);
        assert!(back.made_by_ai());

        // The person's edit is remembered, and only on a snippet that has an origin.
        let mut back = back;
        back.mark_edited();
        assert!(
            serde_json::to_string(&back)
                .unwrap()
                .contains(r#""edited":true"#)
        );
        let mut plain: Snippet = serde_json::from_str(old).unwrap();
        plain.mark_edited();
        assert!(plain.origin.is_none());
    }

    #[test]
    fn an_origin_this_build_cannot_read_never_loses_the_snippet() {
        for bad in ["5", r#""ai""#, "[1]", r#"{"kind":7}"#, "null"] {
            let json = format!(r#"{{"id":4,"title":"T","content":"c","origin":{bad}}}"#);
            let s: Snippet = serde_json::from_str(&json).unwrap();
            assert_eq!((s.id, s.title.as_str()), (4, "T"), "{bad}");
            assert!(s.origin.is_none(), "{bad}");
        }
        // A kind this build does not know is kept, and is not an AI tool; extra fields are fine.
        let s: Snippet = serde_json::from_str(
            r#"{"id":4,"title":"T","content":"c","origin":{"kind":"import","client":"x","at":3,"new":true}}"#,
        )
        .unwrap();
        let o = s.origin.as_ref().unwrap();
        assert_eq!((o.kind.as_str(), o.at), ("import", 3));
        assert!(!s.made_by_ai());
    }
}
