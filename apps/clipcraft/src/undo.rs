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
mod tests {
    use super::*;
    use crate::store::{ClipData, Sensitive};

    fn three() -> Store {
        let mut s = Store::empty(None);
        s.add_text("one".into());
        s.add_text("two".into());
        s.add_text("three".into());
        s
    }

    fn texts(s: &Store) -> Vec<&str> {
        s.clips.iter().filter_map(|c| c.text()).collect()
    }

    #[test]
    fn a_deleted_item_comes_back_in_its_place_with_its_pin() {
        let mut s = three();
        assert_eq!(texts(&s), ["three", "two", "one"]);
        let id = s.clips[1].id;
        s.clips[1].pinned = true;
        s.clips[1].uses = 4;
        let d = s.take_clip(id).unwrap();
        assert_eq!(texts(&s), ["three", "one"]);
        assert!(s.restore_clip(d));
        assert_eq!(texts(&s), ["three", "two", "one"]);
        let c = &s.clips[1];
        assert_eq!(c.id, id);
        assert!(c.pinned);
        assert_eq!(c.uses, 4);
        assert!(s.dirty);
    }

    #[test]
    fn the_last_item_comes_back_at_the_end_even_if_the_list_shrank() {
        let mut s = three();
        let last = s.clips[2].id;
        let d = s.take_clip(last).unwrap();
        let first = s.clips[0].id;
        s.remove(first);
        assert!(s.restore_clip(d));
        assert_eq!(texts(&s), ["two", "one"]);
    }

    #[test]
    fn a_temporary_item_keeps_its_timer() {
        let mut s = three();
        s.clips[0].sensitive = Some(Sensitive::Manual);
        s.clips[0].expires_at = Some(12345);
        let id = s.clips[0].id;
        let d = s.take_clip(id).unwrap();
        assert!(s.restore_clip(d));
        assert_eq!(s.clips[0].sensitive, Some(Sensitive::Manual));
        assert_eq!(s.clips[0].expires_at, Some(12345));
    }

    #[test]
    fn copied_again_meanwhile_does_not_leave_two() {
        let mut s = three();
        let id = s.clips[2].id; // "one"
        s.clips[2].pinned = true;
        let d = s.take_clip(id).unwrap();
        s.add_text("one".into()); // copied again: a new item at the top
        assert_eq!(texts(&s), ["one", "three", "two"]);
        assert!(s.restore_clip(d));
        assert_eq!(texts(&s), ["three", "two", "one"]);
        assert_eq!(s.clips[2].id, id);
        assert!(s.clips[2].pinned);
    }

    #[test]
    fn duplicates_the_person_keeps_stay_when_one_copy_comes_back() {
        let mut s = Store::empty(None);
        s.settings.save_duplicates = true;
        s.settings.replace_duplicate = false;
        s.add_text("same".into());
        s.add_text("same".into());
        s.add_text("same".into());
        assert_eq!(s.clips.len(), 3);
        s.clips[2].pinned = true;
        let pinned = s.clips[2].id;
        let id = s.clips[0].id;
        let d = s.take_clip(id).unwrap();
        assert!(s.restore_clip(d));
        assert_eq!(s.clips.len(), 3);
        assert_eq!(s.clips[0].id, id);
        assert!(s.clips.iter().any(|c| c.id == pinned && c.pinned));
    }

    #[test]
    fn a_picture_copied_again_meanwhile_leaves_no_file_behind() {
        let dir = std::env::temp_dir().join(format!("clipcraft-undo-dup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("images")).unwrap(); // as Store::load does
        let mut s = Store::empty(Some(dir.clone()));
        let rgba = vec![9u8; 2 * 2 * 4];
        assert!(s.add_image(2, 2, rgba.clone(), 42));
        let id = s.clips[0].id;
        let d = s.take_clip(id).unwrap();
        assert!(s.add_image(2, 2, rgba.clone(), 42)); // the same picture, copied again
        let again = s.clips[0].id;
        let again_file = s.image_path(again).unwrap();
        s.save().unwrap(); // pictures are written (and deleted) by a save
        assert!(again_file.exists());
        assert!(s.restore_clip(d));
        s.save().unwrap();
        assert_eq!(s.clips.len(), 1);
        assert_eq!(s.clips[0].id, id);
        assert!(
            !again_file.exists(),
            "the re-copy's picture file was left on disk"
        );
        assert!(s.image_path(id).unwrap().exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restoring_keeps_the_history_within_its_limit() {
        let mut s = three();
        s.settings.max_history = 3;
        let last = s.clips[2].id;
        let d = s.take_clip(last).unwrap();
        s.add_text("four".into());
        s.restore_clip(d);
        assert_eq!(s.clips.len(), 3);
    }

    /// Re-check of the 0.14.0 fixes: Undo of a deleted item never removes another item with the
    /// same text that was there before the deletion (the person's pinned and named twin of an AI
    /// tool's copy), with the default settings.
    #[test]
    fn undo_never_removes_an_older_twin() {
        let mut s = Store::empty(None);
        assert!(s.add_text("gate code 4521".into()));
        let mine = s.clips[0].id;
        s.clips[0].pinned = true;
        s.clips[0].name = Some("Gate".into());
        // A twin (as an AI tool's copy makes one), then the person deletes the twin.
        let twin = s.add_text_among("gate code 4521".into(), false, None, &|_| false);
        assert!(twin);
        let twin = s.clips[0].id;
        assert_ne!(twin, mine);
        let d = s.take_clip(twin).unwrap();
        assert!(s.restore_clip(d));
        assert!(
            s.clips.iter().any(|c| c.id == mine),
            "the person's item was removed"
        );
        assert!(s.clips.iter().any(|c| c.id == twin));
        // A copy made after the deletion is still replaced, as before.
        let d = s.take_clip(twin).unwrap();
        s.add_text_among("gate code 4521".into(), false, None, &|_| false);
        let since = s.clips[0].id;
        assert!(s.restore_clip(d));
        assert!(!s.clips.iter().any(|c| c.id == since));
        assert!(s.clips.iter().any(|c| c.id == mine));
    }

    #[test]
    fn restoring_twice_does_nothing() {
        let mut s = three();
        let id = s.clips[0].id;
        let d = s.take_clip(id).unwrap();
        let again = DeletedClip {
            clip: d.clip.clone(),
            index: d.index,
            picture: None,
            after: d.after,
        };
        assert!(s.restore_clip(d));
        assert!(!s.restore_clip(again));
        assert_eq!(s.clips.len(), 3);
        assert!(s.take_clip(999).is_none());
    }

    #[test]
    fn a_secret_entry_does_not_come_back_once_the_secret_is_gone() {
        let mut s = Store::empty(None);
        let sid = s.add_secret("Wi-Fi", "hunter2").unwrap();
        s.add_secret_ref(sid);
        let id = s
            .clips
            .iter()
            .find(|c| c.secret_id() == Some(sid))
            .unwrap()
            .id;
        let d = s.take_clip(id).unwrap();
        s.delete_secret(sid).unwrap();
        assert!(!s.restore_clip(d));
        assert!(s.clips.iter().all(|c| c.secret_id().is_none()));
    }

    #[test]
    fn a_picture_comes_back_with_its_pixels() {
        let dir = std::env::temp_dir().join(format!("clipcraft-undo-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Store::empty(Some(dir.clone()));
        let rgba = vec![255u8; 2 * 2 * 4];
        assert!(s.add_image(2, 2, rgba.clone(), 77));
        let id = s.clips[0].id;
        assert!(matches!(s.clips[0].data, ClipData::Image { .. }));
        let d = s.take_clip(id).unwrap();
        assert!(!s.images.contains_key(&id));
        assert!(s.restore_clip(d));
        assert_eq!(s.image(id).unwrap().2, rgba);
        // It is on disk again too, so it survives a restart.
        s.images.clear();
        assert_eq!(s.image(id).unwrap().2, rgba);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn with_snippets() -> (Store, u64, u64) {
        let mut s = Store::empty(None);
        let a = s.new_id();
        let b = s.new_id();
        s.folders.push(Folder {
            id: a,
            name: "A".into(),
            enabled: true,
            ..Default::default()
        });
        s.folders.push(Folder {
            id: b,
            name: "B".into(),
            enabled: false,
            hotkey: "CmdOrCtrl+Alt+B".into(),
            ..Default::default()
        });
        for title in ["x", "y", "z"] {
            s.add_text_snippet(Some(b), title, title);
        }
        (s, a, b)
    }

    fn titles(s: &Store, folder: u64) -> Vec<String> {
        s.folders
            .iter()
            .find(|f| f.id == folder)
            .unwrap()
            .snippets
            .iter()
            .map(|x| x.title.clone())
            .collect()
    }

    #[test]
    fn a_deleted_snippet_comes_back_in_its_folder_with_its_shortcut() {
        let (mut s, _, b) = with_snippets();
        let id = s.folders[1].snippets[1].id;
        s.snippet_mut(id).unwrap().hotkey = "CmdOrCtrl+Alt+Y".into();
        let d = s.take_snippet(id).unwrap();
        assert_eq!(titles(&s, b), ["x", "z"]);
        assert!(s.restore_snippet(d));
        assert_eq!(titles(&s, b), ["x", "y", "z"]);
        let (f, sn) = s.snippet(id).unwrap();
        assert_eq!(f.id, b);
        assert_eq!(sn.hotkey, "CmdOrCtrl+Alt+Y");
        assert!(!s.restore_snippet(DeletedSnippet {
            snippet: sn.clone(),
            folder: Folder::default(),
            folder_index: 0,
            index: 0,
            picture: None
        }));
    }

    /// #248: several snippets deleted together come back with one Undo, each in its folder at
    /// the place it had, whatever order they were picked in.
    #[test]
    fn snippets_deleted_together_come_back_in_their_places() {
        let (mut s, _, b) = with_snippets();
        let (x, y, z) = (
            s.folders[1].snippets[0].id,
            s.folders[1].snippets[1].id,
            s.folders[1].snippets[2].id,
        );
        s.snippet_mut(z).unwrap().hotkey = "CmdOrCtrl+Alt+Z".into();
        let all = s.take_snippets(&[z, x, 12345]);
        assert_eq!(all.len(), 2, "an id that is no snippet is skipped");
        assert_eq!(titles(&s, b), ["y"]);
        assert_eq!(s.restore_snippets(all), 2);
        assert_eq!(titles(&s, b), ["x", "y", "z"]);
        assert_eq!(s.snippet(z).unwrap().1.hotkey, "CmdOrCtrl+Alt+Z");
        let _ = y;
        // All of them, across folders.
        let a = s.folders[0].id;
        s.add_text_snippet(Some(a), "p", "p");
        let ids: Vec<u64> = s
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter().map(|x| x.id))
            .collect();
        let all = s.take_snippets(&ids);
        assert!(s.folders.iter().all(|f| f.snippets.is_empty()));
        assert_eq!(s.restore_snippets(all), 4);
        assert_eq!(titles(&s, a), ["p"]);
        assert_eq!(titles(&s, b), ["x", "y", "z"]);
    }

    #[test]
    fn a_snippet_whose_folder_went_away_brings_the_folder_back() {
        let (mut s, a, b) = with_snippets();
        let id = s.folders[1].snippets[0].id;
        let d = s.take_snippet(id).unwrap();
        s.folders.retain(|f| f.id != b);
        assert!(s.restore_snippet(d));
        let ids: Vec<u64> = s.folders.iter().map(|f| f.id).collect();
        assert_eq!(ids, [a, b]);
        let f = &s.folders[1];
        assert_eq!(
            (f.name.as_str(), f.enabled, f.hotkey.as_str()),
            ("B", false, "CmdOrCtrl+Alt+B")
        );
        assert_eq!(titles(&s, b), ["x"]);
    }

    #[test]
    fn the_offer_ends_after_five_seconds() {
        let mut s = three();
        let id = s.clips[0].id;
        let d = Deleted::Clip(s.take_clip(id).unwrap());
        let u = Undo::new(d, 100.0, &s);
        assert!(u.open(100.0, &s));
        assert!(u.open(104.9, &s));
        assert!(!u.open(105.0, &s));
    }

    #[test]
    fn nothing_comes_back_after_the_history_is_cleared() {
        // By hand ("Clear everything" / "Keep pinned"), on quit and in a factory reset.
        for keep_pinned in [false, true] {
            let mut s = three();
            let id = s.clips[0].id;
            let d = Deleted::Clip(s.take_clip(id).unwrap());
            let u = Undo::new(d, 0.0, &s);
            s.clear(keep_pinned);
            assert!(!u.open(1.0, &s));
        }
        // "Clear history periodically".
        let mut s = three();
        s.settings.clear_every = crate::store::ClearEvery::Hour;
        s.settings.last_auto_clear = 1_000;
        let id = s.clips[0].id;
        let d = Deleted::Clip(s.take_clip(id).unwrap());
        let u = Undo::new(d, 0.0, &s);
        assert!(u.open(1.0, &s));
        assert!(s.auto_clear_due(1_000 + 3_600));
        assert!(!u.open(1.0, &s));
    }
}
