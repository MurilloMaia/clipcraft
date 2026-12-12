//! Undo for deletions. Deleting a history item or a snippet keeps it in memory for a few
//! seconds, while a "Deleted · Undo" toast shows. Restoring puts it back exactly as it was:
//! same place in the list, pin state, picture, and for a snippet its folder and shortcut.

use crate::store::{Clip, Folder, Snippet, Store};
use std::sync::Arc;

/// How long the "Deleted · Undo" toast stays (seconds).
pub const UNDO_SECS: f64 = 5.0;

type Picture = Arc<(usize, usize, Vec<u8>)>;

/// A history item that was just deleted.
pub struct DeletedClip {
    clip: Clip,
    /// Where it was in the history.
    index: usize,
    picture: Option<Picture>,
    /// The store's next id when it was deleted: an item with this id or a later one was made
    /// after the deletion.
    after: u64,
}

/// A snippet that was just deleted.
pub struct DeletedSnippet {
    snippet: Snippet,
    /// Its folder (without the snippets), in case the folder is gone by the time of the undo.
    folder: Folder,
    folder_index: usize,
    /// Where it was in its folder.
    index: usize,
    picture: Option<Picture>,
}

impl DeletedClip {
    pub fn id(&self) -> u64 {
        self.clip.id
    }
}

impl DeletedSnippet {
    pub fn id(&self) -> u64 {
        self.snippet.id
    }
    pub fn folder_id(&self) -> u64 {
        self.folder.id
    }
    /// Did it have its own global shortcut? (The shortcuts must be registered again.)
    pub fn has_hotkey(&self) -> bool {
        !self.snippet.hotkey.trim().is_empty()
    }
}

pub enum Deleted {
    Clip(DeletedClip),
    /// Several history items deleted together (#223), in the order they were taken.
    Clips(Vec<DeletedClip>),
    Snippet(DeletedSnippet),
    /// Several snippets deleted together (#248), in the order they were taken.
    Snippets(Vec<DeletedSnippet>),
    /// Snippets moved inside their folder or to another one (#249): not a deletion, but the
    /// same one Undo, ⌘Z and toast.
    Moved(crate::reorder::MovedSnippets),
    /// Pinned items put in another order (#228).
    MovedPins(crate::pins::MovedPins),
    /// A text item's text changed by "Edit text…" (#228): Undo brings the old text back.
    Edited(crate::pins::EditedClip),
    /// A snippet an AI tool made or changed (#316): Undo takes it back.
    Ai(crate::ai_bridge::AiChange),
    /// A snippet copied by Duplicate (#402): Undo takes the copy away.
    Duplicated(crate::duplicate::Duplicated),
}

impl Deleted {
    /// What the "Undo" toast says.
    pub fn label(&self) -> String {
        match self {
            Deleted::Snippets(all) => crate::i18n::tf("{} snippets deleted", &[&all.len()]),
            Deleted::Clips(all) => crate::i18n::tf("{} items deleted", &[&all.len()]),
            Deleted::Moved(m) if m.count > 1 => crate::i18n::tf("Moved {} snippets", &[&m.count]),
            Deleted::Moved(m) => crate::i18n::tf("Moved “{}”", &[&m.title]),
            Deleted::MovedPins(m) if m.count > 1 => crate::i18n::tf("Moved {} pins", &[&m.count]),
            Deleted::MovedPins(m) => crate::i18n::tf("Moved “{}”", &[&m.title]),
            Deleted::Edited(e) if e.made_temporary => {
                crate::i18n::t("Text changed. It looks private, so it is now temporary.")
                    .to_string()
            }
            Deleted::Edited(_) => crate::i18n::t("Text changed").to_string(),
            Deleted::Duplicated(d) => crate::i18n::tf("Duplicated “{}”", &[&d.title]),
            Deleted::Ai(change) if change.count() > 1 => {
                crate::i18n::tf("{} changes by an AI tool", &[&change.count()])
            }
            Deleted::Ai(change) if change.is_delete() && change.deleted_snippets() > 1 => {
                crate::i18n::tf("{} snippets deleted", &[&change.deleted_snippets()])
            }
            Deleted::Ai(change) if change.is_delete() => crate::i18n::t("Deleted").to_string(),
            Deleted::Ai(change) if change.is_new() => {
                crate::i18n::t("Snippet added by an AI tool").to_string()
            }
            Deleted::Ai(change) if change.added().is_some() => {
                let n = change.added().unwrap_or(0);
                crate::i18n::tn(
                    n,
                    "{} snippet added by an AI tool",
                    "{} snippets added by an AI tool",
                )
            }
            Deleted::Ai(change) if change.is_import() => {
                crate::i18n::t("Snippets imported by an AI tool").to_string()
            }
            Deleted::Ai(_) => crate::i18n::t("Snippet changed by an AI tool").to_string(),
            _ => crate::i18n::t("Deleted").to_string(),
        }
    }
}

/// The last deletion, while it can still be undone.
pub struct Undo {
    pub deleted: Deleted,
    /// `ctx.input(|i| i.time)` when the offer ends.
    pub until: f64,
    /// `Store::clears` at the time of the deletion.
    clears: u64,
}

impl Undo {
    pub fn new(deleted: Deleted, now: f64, store: &Store) -> Self {
        Self {
            deleted,
            until: now + UNDO_SECS,
            clears: store.clears,
        }
    }

    /// Can it still be undone at `now`? Not after its time, and never once the history was
    /// cleared since ("This can't be undone." must hold).
    pub fn open(&self, now: f64, store: &Store) -> bool {
        now < self.until && store.clears == self.clears
    }
}

impl Store {
    /// Delete several history items and hand them back in the order given, so one Undo restores
    /// them all (#223). Ids that are not items are skipped.
    pub fn take_clips(&mut self, ids: &[u64]) -> Vec<DeletedClip> {
        ids.iter().filter_map(|id| self.take_clip(*id)).collect()
    }

    /// Put items deleted together back, each at its place: the last one taken first, so every
    /// place is the one it had. Returns how many came back.
    pub fn restore_clips(&mut self, all: Vec<DeletedClip>) -> usize {
        all.into_iter()
            .rev()
            .map(|d| self.restore_clip(d))
            .filter(|ok| *ok)
            .count()
    }

    /// Delete a history item and hand it back, so it can be restored.
    pub fn take_clip(&mut self, id: u64) -> Option<DeletedClip> {
        let index = self.clips.iter().position(|c| c.id == id)?;
        let clip = self.clips[index].clone();
        // Load the picture before `remove` drops it from memory and disk.
        let picture = if clip.is_image() {
            self.image(id)
        } else {
            None
        };
        self.remove(id);
        Some(DeletedClip {
            clip,
            index,
            picture,
            after: self.next_id,
        })
    }

    /// Put a deleted history item back where it was. Returns false if it can't come back
    /// (it is already there, or the secret it named was deleted meanwhile).
    pub fn restore_clip(&mut self, d: DeletedClip) -> bool {
        let DeletedClip {
            clip,
            index,
            picture,
            after,
        } = d;
        if self.clips.iter().any(|c| c.id == clip.id) {
            return false;
        }
        if let Some(sid) = clip.secret_id()
            && !self.secrets.iter().any(|x| x.id == sid)
        {
            return false;
        }
        // Copied again in the meantime: when the history keeps one copy of each thing, the
        // restored item takes the place of the copy made since it was deleted. Only such a copy:
        // an item that was there before (the person's own twin, a pinned or named one) always
        // stays, so Undo never removes more than it brings back. `remove` also deletes a
        // picture's file.
        if !self.keeps_duplicates(&clip) {
            let again: Vec<u64> = self
                .clips
                .iter()
                .filter(|c| c.hash == clip.hash && c.id >= after && !c.pinned && c.name.is_none())
                .map(|c| c.id)
                .collect();
            for id in again {
                self.remove(id);
            }
        }
        if let Some(p) = picture {
            self.put_picture(clip.id, p);
        }
        // Back at the same position in the list. Copies made meanwhile sit above it, so it can
        // end up one or two places lower than among the items it was next to; that's fine.
        let id = clip.id;
        let at = index.min(self.clips.len());
        self.clips.insert(at, clip);
        self.trim();
        self.touch();
        self.clips.iter().any(|c| c.id == id)
    }

    /// Would the history hold this item twice? Only text, and only with "Save duplicates" on and
    /// "Move a repeated copy to the top" off. Pictures and secret entries are never doubled.
    fn keeps_duplicates(&self, clip: &Clip) -> bool {
        clip.text().is_some() && self.settings.save_duplicates && !self.settings.replace_duplicate
    }

    /// Delete a snippet and hand it back, so it can be restored.
    pub fn take_snippet(&mut self, id: u64) -> Option<DeletedSnippet> {
        // Its history items keep the kept mark of where it is now (#373).
        self.note_kept_links();
        let (folder_index, index) = self.folders.iter().enumerate().find_map(|(fi, f)| {
            f.snippets
                .iter()
                .position(|s| s.id == id)
                .map(|si| (fi, si))
        })?;
        let f = &self.folders[folder_index];
        let snippet = f.snippets[index].clone();
        let folder = Folder {
            snippets: Vec::new(),
            ..f.clone()
        };
        let picture = if snippet.image.is_some() {
            self.image(id)
        } else {
            None
        };
        self.remove_snippet(id);
        Some(DeletedSnippet {
            snippet,
            folder,
            folder_index,
            index,
            picture,
        })
    }

    /// Delete several snippets and hand them back, so one Undo restores them all. Ids that are
    /// not snippets are skipped.
    pub fn take_snippets(&mut self, ids: &[u64]) -> Vec<DeletedSnippet> {
        ids.iter().filter_map(|id| self.take_snippet(*id)).collect()
    }

    /// Put snippets deleted together back, each in its folder at its place: the last one taken
    /// first, so every place is the one it had. Returns how many came back.
    pub fn restore_snippets(&mut self, all: Vec<DeletedSnippet>) -> usize {
        all.into_iter()
            .rev()
            .map(|d| self.restore_snippet(d))
            .filter(|ok| *ok)
            .count()
    }

    /// Put a deleted snippet back in its folder, at its place, with its shortcut. If the folder
    /// was deleted meanwhile, it comes back too.
    pub fn restore_snippet(&mut self, d: DeletedSnippet) -> bool {
        let DeletedSnippet {
            snippet,
            folder,
            folder_index,
            index,
            picture,
        } = d;
        if self.snippet(snippet.id).is_some() {
            return false;
        }
        let fi = match self.folders.iter().position(|f| f.id == folder.id) {
            Some(fi) => fi,
            None => {
                let at = folder_index.min(self.folders.len());
                let id = folder.id;
                self.folders.insert(at, folder);
                // Back in the tree (a sub-folder whose folder is gone too goes to the top).
                crate::folder_tree::repair(&mut self.folders);
                self.folders.iter().position(|f| f.id == id).unwrap_or(at)
            }
        };
        if let Some(p) = picture {
            self.put_picture(snippet.id, p);
        }
        let list = &mut self.folders[fi].snippets;
        let at = index.min(list.len());
        list.insert(at, snippet);
        self.touch();
        true
    }

    /// Keep a picture in memory and write it back to disk (by the next save, if it can't be
    /// written now).
    fn put_picture(&mut self, id: u64, p: Picture) {
        self.put_image(id, p);
    }
}

#[cfg(test)]
mod tests;
