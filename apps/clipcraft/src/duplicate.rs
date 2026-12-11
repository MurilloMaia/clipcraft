//! Duplicate a snippet (#402): a copy in the same folder, right after the original, that the
//! person can edit straight away. The rules sit on the `Store` and in one pure function for the
//! title, so they are tested without drawing anything.

use crate::i18n::tf;
use crate::store::{Snippet, Store, now_secs};

/// The snippet a duplication made, kept for the Undo toast: Undo takes the copy away again.
#[derive(Clone, Debug)]
pub struct Duplicated {
    id: u64,
    /// The copy's title, for the toast ("Duplicated “Greeting (copy)”").
    pub title: String,
}

impl Duplicated {
    /// The copy's id.
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// The title of a copy of `title`: "<title> (copy)", then "<title> (copy 2)", "(copy 3)" and so
/// on, the first one `taken` does not name. An empty title stays empty (the list shows
/// "Untitled" for both).
pub fn copy_title(title: &str, taken: impl Fn(&str) -> bool) -> String {
    let base = title.trim();
    if base.is_empty() {
        return String::new();
    }
    let first = tf("{} (copy)", &[&base]);
    if !taken(&first) {
        return first;
    }
    (2_u32..)
        .map(|n| tf("{} (copy {})", &[&base, &n]))
        .find(|candidate| !taken(candidate))
        .unwrap_or(first)
}

impl Store {
    /// Copy snippet `id` into its own folder, right after it. The copy has the title, text,
    /// description, language and picture of the original, a title that says it is a copy, and
    /// nothing of what belongs to one snippet alone: no shortcut (two snippets cannot share
    /// one), fresh created date, no uses, no "made by an AI tool" mark. It sits in the same
    /// folder, so it follows that folder's rules (kept from AI tools included). `None` when
    /// there is no such snippet, or its picture can't be read.
    pub fn duplicate_snippet(&mut self, id: u64) -> Option<Duplicated> {
        let (fi, at) = self.folders.iter().enumerate().find_map(|(fi, f)| {
            f.snippets
                .iter()
                .position(|s| s.id == id)
                .map(|at| (fi, at))
        })?;
        let original = self.folders[fi].snippets[at].clone();
        let picture = if original.image.is_some() {
            Some(self.image(id)?)
        } else {
            None
        };
        let title = copy_title(&original.title, |candidate| {
            self.folders[fi]
                .snippets
                .iter()
                .any(|s| s.title.trim() == candidate)
        });
        let new_id = self.new_id();
        if let Some(p) = picture {
            self.put_image(new_id, p);
        }
        let copy = Snippet {
            id: new_id,
            title: title.clone(),
            hotkey: String::new(),
            created: now_secs(),
            uses: 0,
            origin: None,
            ..original
        };
        self.folders[fi].snippets.insert(at + 1, copy);
        self.touch();
        Some(Duplicated { id: new_id, title })
    }

    /// Undo a duplication: take the copy away (and its picture). False when it is gone already.
    pub fn undo_duplicate(&mut self, d: &Duplicated) -> bool {
        if self.snippet(d.id).is_none() {
            return false;
        }
        self.remove_snippet(d.id);
        true
    }
}

#[cfg(test)]
mod tests;
