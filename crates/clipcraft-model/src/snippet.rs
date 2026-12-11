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
mod tests;
