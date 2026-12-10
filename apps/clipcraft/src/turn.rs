//! What a History item becomes when its turn comes (#386).
//!
//! An item pasted from a snippet points to it (#373), and using it alone acts as the snippet as
//! it is now: its fields are asked, `{date}`, `{time}`, `{clipboard}` and `{selection}` are
//! filled then. Pasting several items together and pasting them one by one do the same for each
//! such item at its turn, through the functions here, so the three cannot drift: which
//! snippet an item stands for (`Store::linked_text_snippet`), what it needs before it can be
//! filled in ([`needs`]) and how it is filled in ([`expand`]). An item whose snippet is gone is
//! plain text and goes as stored.

use crate::store::{self, Store};
use crate::sync::LockExt;

/// The text snippet a History item stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Linked {
    pub(crate) id: u64,
    pub(crate) content: String,
}

/// What a snippet's text needs before it can be filled in.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Needs {
    /// The `{ask:Label}` fields, each once.
    pub(crate) asks: Vec<String>,
    /// It uses `{selection}`, which is read from the app in front.
    pub(crate) selection: bool,
}

/// What `content` needs.
pub(crate) fn needs(content: &str) -> Needs {
    Needs {
        asks: crate::placeholders::asks(content),
        selection: crate::placeholders::uses_selection(content),
    }
}

/// The fields of all of `contents`, each label once, in order.
pub(crate) fn asks_of<'a>(contents: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for c in contents {
        for l in crate::placeholders::asks(c) {
            if !labels.contains(&l) {
                labels.push(l);
            }
        }
    }
    labels
}

/// `content` filled in with the clipboard, the selection and the answers, at this moment.
pub(crate) fn expand(
    content: &str,
    clipboard: Option<&str>,
    selection: Option<&str>,
    answers: &[(String, String)],
) -> crate::placeholders::Expanded {
    crate::placeholders::expand(
        content,
        &crate::placeholders::Env {
            clipboard,
            selection,
            now: store::local_datetime(store::now_secs()),
            answers,
        },
    )
}

impl Store {
    /// The text snippet History item `clip` stands for, if it is a text item that points to a
    /// snippet that still exists and is not a picture. Anything else goes as stored.
    pub(crate) fn linked_text_snippet(&self, clip: u64) -> Option<Linked> {
        let c = self.clips.iter().find(|c| c.id == clip)?;
        c.text()?;
        let sn = self.linked_snippet(c)?;
        sn.image.is_none().then(|| Linked {
            id: sn.id,
            content: sn.content.clone(),
        })
    }

    /// Count a use of the snippet History item `clip` stands for, as using the snippet does.
    pub(crate) fn count_linked_use(&mut self, clip: u64) {
        let Some(l) = self.linked_text_snippet(clip) else {
            return;
        };
        self.count_snippet_use(l.id);
    }

    /// Count a use of snippet `id`.
    pub(crate) fn count_snippet_use(&mut self, id: u64) {
        for f in &mut self.folders {
            if let Some(sn) = f.snippets.iter_mut().find(|x| x.id == id) {
                sn.uses += 1;
            }
        }
        self.dirty = true;
    }
}

impl crate::app::ShelfApp {
    /// The linked snippet of a History item, with the store locked just for this.
    pub(crate) fn linked_text_of(&self, clip: u64) -> Option<Linked> {
        self.store.lock_or_recover().linked_text_snippet(clip)
    }
}
