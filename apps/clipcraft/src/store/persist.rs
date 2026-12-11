//! Saving, from the store's side: the change counter, when a save is due, the snapshot a save takes (`begin_save`) and what its result changes (`finish_save`). The writing itself is `save.rs`.

use super::{Store, now_secs};
use crate::sync::LockExt;

/// One thing a save couldn't write.
#[derive(Debug, thiserror::Error)]
pub enum SaveFailure {
    #[error("history.db: {0}")]
    History(#[source] rusqlite::Error),
    #[error("{file}: {source}")]
    File {
        file: &'static str,
        source: std::io::Error,
    },
    /// One folder's file under `snippets/` (#273).
    #[error("{path}: {source}")]
    Snippet {
        path: String,
        source: std::io::Error,
    },
    #[error("images/{id}.png: {source}")]
    Image { id: u64, source: image::ImageError },
    #[error("fingerprint.key: {0}")]
    Key(#[source] std::io::Error),
    /// The save thread panicked while writing (the next save tries again).
    #[error("the save stopped unexpectedly")]
    Panicked,
}

/// What [`Store::save`] couldn't write. The store stays dirty, so the next save tries again.
#[derive(Debug, thiserror::Error)]
#[error("{}", join_failures(.0))]
pub struct SaveError(pub Vec<SaveFailure>);

fn join_failures(f: &[SaveFailure]) -> String {
    f.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// After a save that failed, the next one waits this long (seconds), so a full disk isn't
/// written to twice a second.
pub const SAVE_RETRY_SECS: u64 = 5;

impl Store {
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.version += 1;
        self.note_kept_links();
    }

    /// Is a save due at `now`? When something changed, but not again within
    /// [`SAVE_RETRY_SECS`] of a save that failed.
    pub fn save_due(&self, now: u64) -> bool {
        self.dirty && now >= self.retry_at
    }

    /// Write what changed to disk, on this thread, with the store borrowed: tests and tools.
    /// The app saves through [`Store::save_in_background`] and [`crate::save::save_now`], which
    /// write with the store unlocked. What couldn't be written (a full disk, a read-only
    /// folder) is returned and kept in `save_error`, and the store stays dirty, so the next
    /// save tries all of it again. A file that couldn't be read at start is never written
    /// (see `unreadable`).
    pub fn save(&mut self) -> Result<(), SaveError> {
        match self.begin_save() {
            Some(job) => {
                let out = job.run();
                self.finish_save(out)
            }
            None => Ok(()),
        }
    }

    /// If a save is due ([`Store::save_due`]), hand a snapshot to the save thread, which writes
    /// it with the store unlocked; a failure ends up in `save_error`. Cheap: the caller may hold
    /// the lock. Without a save thread (not started, or couldn't be), saves in place.
    pub fn save_in_background(&mut self, now: u64) {
        if !self.save_due(now) {
            return;
        }
        match self.saver.clone() {
            Some(saver) => {
                if let Some(job) = self.begin_save() {
                    saver.submit(job);
                }
            }
            None => {
                let _ = self.save();
            }
        }
    }

    /// Step 1 of a save (see `save.rs`): a snapshot of everything that goes to disk, numbered
    /// after every earlier one. The store counts as saved from here (`dirty` is false) until
    /// [`Store::finish_save`] says otherwise; a change meanwhile marks it dirty again. None
    /// without a data folder (a memory-only store): nothing to write.
    pub fn begin_save(&mut self) -> Option<crate::save::SaveJob> {
        use crate::save::JsonFile;
        // A hidden item keeps no formatting (#220), whichever way it became hidden.
        for c in self.clips.iter_mut().filter(|c| c.sensitive.is_some()) {
            c.rich = None;
        }
        let Some(dir) = self.data_dir.clone() else {
            self.dirty = false;
            return None;
        };
        self.dirty = false;
        self.save_seq += 1;
        let mut files = Vec::new();
        if self.snippets_in_files {
            if self.may_write("snippets/") {
                files.push(JsonFile::SnippetFiles(crate::folder_tree::for_disk(
                    &self.folders,
                )));
            }
        } else if self.may_write("snippets.json") {
            files.push(JsonFile::Snippets(crate::folder_tree::for_disk(
                &self.folders,
            )));
        }
        if self.may_write("settings.json") {
            // The old `ignore_patterns` key is written from the "Don't save" rules, so an older
            // ClipCraft reading the file still does not save what it did not save before (#367).
            let mut settings = self.settings.clone();
            settings.sync_ignore_patterns();
            files.push(JsonFile::Settings(Box::new(settings)));
        }
        // Only names and dates; the values are in the system's secure store.
        if self.may_write("secrets.json") {
            files.push(JsonFile::Secrets(self.secrets.clone()));
        }
        Some(crate::save::SaveJob {
            seq: self.save_seq,
            dir,
            disk: self.disk.clone(),
            // Sensitive items live in memory only and are never written to disk.
            clips: self
                .clips
                .iter()
                .filter(|c| c.sensitive.is_none())
                .cloned()
                .collect(),
            next_id: self.next_id,
            files,
            images: self
                .image_ops
                .iter()
                .map(|(id, (change, op))| (*id, *change, op.clone()))
                .collect(),
            key: self.fp_key.filter(|_| self.unsaved_key),
            scrub: (self.scrub_change, self.scrub),
        })
    }

    /// Have the next save remove at least `how` of what was deleted from history.db's files
    /// (see [`crate::db::Scrub`]), with the store unlocked like the rest of the save.
    pub(crate) fn request_scrub(&mut self, how: crate::db::Scrub) {
        self.scrub = self.scrub.max(how);
        self.scrub_change += 1;
        self.dirty = true;
    }

    /// The scrub still waiting for a save (tests).
    #[cfg(test)]
    pub(crate) fn pending_scrub(&self) -> crate::db::Scrub {
        self.scrub
    }

    /// Step 3 of a save: take what [`crate::save::SaveJob::run`] did. A superseded job wrote
    /// nothing, and the newer one reports instead. A result older than one already taken
    /// still says which pictures and key are on disk, but not whether saving works: the newer
    /// result said that (so an old failure can't show the toast after a newer save worked).
    pub fn finish_save(&mut self, out: crate::save::SaveOutcome) -> Result<(), SaveError> {
        if out.superseded {
            return Ok(());
        }
        let stale = out.seq < self.finished_seq;
        self.finished_seq = self.finished_seq.max(out.seq);
        if out
            .scrubbed
            .is_some_and(|change| change == self.scrub_change)
        {
            self.scrub = crate::db::Scrub::None;
        }
        for (id, change) in out.images_done {
            // Unless the picture was asked for again since (put back, or deleted).
            if self.image_ops.get(&id).is_some_and(|(c, _)| *c == change) {
                self.image_ops.remove(&id);
            }
        }
        if let Some((key, written)) = out.key
            && self.unsaved_key
            && self.fp_key == Some(key)
        {
            self.unsaved_key = false;
            // Written now: fingerprints made with it may be saved from here on.
            // Otherwise the file holds another key now, and it stays this session's.
            self.fp_key_session_only = !written;
        }
        if stale {
            return Ok(());
        }
        self.saved(out.failed)
    }

    /// No save taken before now writes anything (a factory reset starts over); the store is
    /// marked dirty, so the next save writes what it holds now. Waits for a save being written.
    pub(crate) fn drop_pending_saves(&mut self) {
        self.disk.lock_or_recover().skip_up_to(self.save_seq);
        self.dirty = true;
    }

    /// Record how a save went: done, or what failed (logged once, kept for the toast). On
    /// success `dirty` is left as it is: a change made while writing still needs a save.
    fn saved(&mut self, failed: Vec<SaveFailure>) -> Result<(), SaveError> {
        if failed.is_empty() {
            if self.save_error.take().is_some() {
                eprintln!("saved again after the failure above");
            }
            self.retry_at = 0;
            return Ok(());
        }
        let e = SaveError(failed);
        let text = e.to_string();
        if self.save_error.as_deref() != Some(text.as_str()) {
            eprintln!("could not save: {text}; will try again");
        }
        self.save_error = Some(text);
        self.dirty = true;
        self.retry_at = now_secs() + SAVE_RETRY_SECS;
        Err(e)
    }
}
