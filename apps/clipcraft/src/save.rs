//! Saving without holding the store lock (#126).
//!
//! A save has three steps:
//! 1. [`Store::begin_save`], under the store lock: a snapshot of what goes to disk (cheap
//!    clones: the history without its temporary items, the snippets, settings and secret names,
//!    the pictures still to write or delete, a fingerprint key still to write), numbered with
//!    the next save number.
//! 2. [`SaveJob::run`], with the store unlocked: the writes, under the [`Disk`] lock only.
//! 3. [`Store::finish_save`], under the store lock again: what the writes did (`save_error`,
//!    `dirty`, the retry time, which pictures are on disk now).
//!
//! The [`Saver`] thread runs step 2 for the UI tick and the clipboard watcher. `store::save_now`
//! runs all three on the calling thread (the final save on quit, a factory reset), and
//! `Store::save` runs them with the store already borrowed (tests, tools).
//!
//! **Order.** Save numbers only grow, and [`Disk`] remembers the newest one it has written. A
//! job whose number isn't newer is skipped ("superseded"): a newer snapshot has everything an
//! older one had, so an older one is never written over a newer one. The saver keeps only the
//! newest job waiting, for the same reason.
//!
//! **Lock order:** store, then disk, then the saver's slot. Nothing takes the store lock while it
//! holds the disk lock or the slot (see ARCHITECTURE.md, "Threads and locking").

use crate::store::{Clip, Folder, SaveError, SaveFailure, Settings, Store};
use crate::sync::LockExt;
use eframe::egui;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

/// A picture kept in memory: (width, height, RGBA bytes).
pub type Picture = Arc<(usize, usize, Vec<u8>)>;

/// What a save still has to do with `images/<id>.png`.
#[derive(Clone)]
pub enum ImageOp {
    Write(Picture),
    Delete,
}

/// The files on disk, and what is known about them. Behind its own lock, held only while
/// writing: the store stays free meanwhile.
#[derive(Default)]
pub struct Disk {
    /// The history database (None in memory-only stores, or if it couldn't be opened).
    pub db: Option<crate::db::HistoryDb>,
    /// The newest save number written (or set aside by [`Store::drop_pending_saves`]).
    last_seq: u64,
    /// File name → hash of the bytes last written to it, to skip a file that didn't change.
    /// In memory only, so `DefaultHasher` is fine.
    written: HashMap<&'static str, u64>,
    /// Picture id → change number written by a job whose result the store hasn't taken yet,
    /// so the next job (which still lists it) doesn't write it again.
    images_done: HashMap<u64, u64>,
    /// The folder files in `snippets/` (#273): which file each folder has, to write only what
    /// changed and to move or remove files without touching any other.
    pub(crate) snippet_files: crate::snippet_files::State,
    /// Tests only: runs while a job holds the disk lock, before it writes anything.
    #[cfg(test)]
    pub hook: Option<Box<dyn FnMut() + Send>>,
}

impl Disk {
    /// No job numbered `seq` or lower will write anything.
    pub(crate) fn skip_up_to(&mut self, seq: u64) {
        self.last_seq = self.last_seq.max(seq);
    }
}

/// One of the three JSON files, as it was when the snapshot was taken.
pub(crate) enum JsonFile {
    Snippets(Vec<Folder>),
    /// The folders, written as one file each under `snippets/` (#273).
    SnippetFiles(Vec<Folder>),
    Settings(Box<Settings>),
    Secrets(Vec<crate::secrets::SecretMeta>),
}

impl JsonFile {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            JsonFile::Snippets(_) => "snippets.json",
            JsonFile::SnippetFiles(_) => "snippets/",
            JsonFile::Settings(_) => "settings.json",
            JsonFile::Secrets(_) => "secrets.json",
        }
    }

    fn bytes(&self) -> serde_json::Result<Vec<u8>> {
        match self {
            JsonFile::Snippets(v) | JsonFile::SnippetFiles(v) => serde_json::to_vec_pretty(v),
            JsonFile::Settings(v) => serde_json::to_vec_pretty(v),
            JsonFile::Secrets(v) => serde_json::to_vec_pretty(v),
        }
    }
}

/// A snapshot of what goes to disk (see the module comment), made by [`Store::begin_save`].
pub struct SaveJob {
    pub(crate) seq: u64,
    pub(crate) dir: PathBuf,
    pub(crate) disk: Arc<Mutex<Disk>>,
    /// The history (temporary items left out) and the next id.
    pub(crate) clips: Vec<Clip>,
    pub(crate) next_id: u64,
    /// Only the files that may be written (see `Store::unreadable`).
    pub(crate) files: Vec<JsonFile>,
    /// (picture id, change number, what to do).
    pub(crate) images: Vec<(u64, u64, ImageOp)>,
    /// A fingerprint key still to write (`KeyOrigin::Unsaved`).
    pub(crate) key: Option<crate::secrets::FpKey>,
    /// (request number, what) to remove from history.db's files after writing the rows.
    pub(crate) scrub: (u64, crate::db::Scrub),
}

/// What a [`SaveJob`] did, for [`Store::finish_save`].
pub struct SaveOutcome {
    pub(crate) seq: u64,
    /// A newer save had already written: this one wrote nothing.
    pub(crate) superseded: bool,
    pub(crate) failed: Vec<SaveFailure>,
    /// (picture id, change number) now on disk (written, or deleted).
    pub(crate) images_done: Vec<(u64, u64)>,
    /// The key and whether it was written (false: the file holds a key by then, or can't be
    /// read, and was left alone).
    pub(crate) key: Option<(crate::secrets::FpKey, bool)>,
    /// The scrub request number this save carried out (None: none was asked, or it couldn't
    /// be done yet and the next save tries again).
    pub(crate) scrubbed: Option<u64>,
}

impl SaveJob {
    /// Write the snapshot, holding only the disk lock. Every write is tried, whatever failed
    /// before it.
    pub fn run(self) -> SaveOutcome {
        let SaveJob {
            seq,
            dir,
            disk,
            clips,
            next_id,
            files,
            images,
            key,
            scrub,
        } = self;
        let mut out = SaveOutcome {
            seq,
            superseded: false,
            failed: Vec::new(),
            images_done: Vec::new(),
            key: None,
            scrubbed: None,
        };
        let mut disk = disk.lock_or_recover();
        if seq <= disk.last_seq {
            out.superseded = true;
            return out;
        }
        disk.last_seq = seq;
        #[cfg(test)]
        if let Some(hook) = &mut disk.hook {
            hook();
        }
        // If the folder can't be made, the writes below say why. Only its owner may open it.
        let _ = crate::private::dir(&dir);
        // Pictures first, so a row in history.db never names a picture that isn't written yet.
        let listed: std::collections::HashSet<u64> = images.iter().map(|(id, _, _)| *id).collect();
        disk.images_done.retain(|id, _| listed.contains(id));
        for (id, change, op) in images {
            if disk.images_done.get(&id) == Some(&change) {
                out.images_done.push((id, change));
                continue;
            }
            let path = dir.join("images").join(format!("{id}.png"));
            let done = match op {
                ImageOp::Write(img) => match write_png(&path, &img) {
                    Ok(()) => true,
                    Err(source) => {
                        out.failed.push(SaveFailure::Image { id, source });
                        false
                    }
                },
                ImageOp::Delete => {
                    // Gone already is fine; any other failure leaves a stray file, as before.
                    if let Err(e) = std::fs::remove_file(&path)
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        eprintln!("images/{id}.png couldn't be deleted: {e}");
                    }
                    true
                }
            };
            if done {
                disk.images_done.insert(id, change);
                out.images_done.push((id, change));
            }
        }
        // Sensitive items were left out of `clips`. Without a database (history.db unreadable,
        // or couldn't be made) the history stays in memory: no history.json is written in its
        // place, as that would be taken into an empty database later as if it were old history.
        let synced = match &mut disk.db {
            Some(db) => match db.sync(&clips, next_id) {
                Ok(_) => true,
                Err(e) => {
                    out.failed.push(SaveFailure::History(e));
                    false
                }
            },
            None => true,
        };
        // Then what was deleted is removed from the files too (`Store::request_scrub`): here,
        // on the save thread, since a VACUUM takes a moment. A failure is only logged; the
        // request stays and the next save tries again.
        let (change, how) = scrub;
        if synced && how != crate::db::Scrub::None {
            match disk.db.as_mut().map(|db| db.scrub(how)) {
                None | Some(Ok(true)) => out.scrubbed = Some(change),
                Some(Ok(false)) => eprintln!("history.db's log is in use; emptied by a later save"),
                Some(Err(e)) => eprintln!("history.db couldn't be tidied ({e}); will try again"),
            }
        }
        for f in files {
            let file = f.name();
            if let JsonFile::SnippetFiles(folders) = &f {
                let root = dir.join(crate::snippet_files::DIR);
                for (path, source) in
                    crate::snippet_files::save(&root, folders, &mut disk.snippet_files)
                {
                    out.failed.push(SaveFailure::Snippet { path, source });
                }
                continue;
            }
            let r = f.bytes().map_err(std::io::Error::from).and_then(|bytes| {
                let h = content_hash(&bytes);
                if disk.written.get(file) == Some(&h) {
                    return Ok(());
                }
                disk.written.remove(file);
                write_atomic(&dir.join(file), &bytes)?;
                disk.written.insert(file, h);
                Ok(())
            });
            if let Err(source) = r {
                out.failed.push(SaveFailure::File { file, source });
            }
        }
        if let Some(k) = key {
            match crate::secrets::save_fingerprint_key(&dir, &k) {
                Ok(written) => out.key = Some((k, written)),
                Err(e) => out.failed.push(SaveFailure::Key(e)),
            }
        }
        out
    }
}

pub(crate) fn content_hash(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Write `bytes` to `path`: into `path.tmp` first, synced to the disk, then renamed over
/// `path`, so a crash or a power cut leaves the old file or the new one, never a part or an
/// empty one. On failure `path` is as it was. Only its owner may read it (Unix: 0600).
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut f = crate::private::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

fn write_png(path: &Path, img: &Picture) -> Result<(), image::ImageError> {
    use std::io::Write;
    let Some(buf) = image::RgbaImage::from_raw(img.0 as u32, img.1 as u32, img.2.clone()) else {
        return Ok(());
    };
    if let Some(dir) = path.parent() {
        crate::private::dir(dir)?;
    }
    // Owner-only from the start (Unix: 0600), like the other files in the data folder.
    let mut f = std::io::BufWriter::new(crate::private::create(path)?);
    buf.write_to(&mut f, image::ImageFormat::Png)?;
    f.flush()?;
    Ok(())
}

/// Save now on this thread, without holding the store lock while writing: the final save on
/// quit, and a factory reset. A save the [`Saver`] is writing meanwhile finishes first (the
/// disk lock), and one still waiting is skipped as older. Saves even when nothing is marked
/// changed, since a background save may have taken the changes and not be written yet.
///
/// Returns only once what the store holds was written by this call (Ok) or failed to be (Err).
/// If a newer snapshot got the disk first, this one is skipped as superseded; that newer write
/// may have failed (or panicked), so a fresh snapshot is taken and written instead of
/// trusting it. Each new snapshot is numbered above every one taken so far, so this ends as
/// soon as no other thread takes one in between.
pub fn save_now(store: &Mutex<Store>) -> Result<(), SaveError> {
    loop {
        let Some(job) = store.lock_or_recover().begin_save() else {
            return Ok(());
        };
        let out = job.run();
        if !out.superseded {
            return store.lock_or_recover().finish_save(out);
        }
    }
}

/// The background save thread (`store-save`). The UI tick and the clipboard watcher hand it a
/// snapshot under the store lock ([`Store::save_in_background`]); it writes with the store
/// unlocked, then takes the store lock to record how it went.
#[derive(Clone)]
pub struct Saver {
    inner: Arc<SaverInner>,
}

struct SaverInner {
    /// The newest job not started yet (an older one waiting is dropped for a newer one).
    slot: Mutex<Option<SaveJob>>,
    wake: Condvar,
}

impl Saver {
    /// Start the thread, and hand the store its handle. `ctx` is woken after each save, so a
    /// failure is shown (and a hidden window doesn't need to draw for it).
    pub fn spawn(store: Arc<Mutex<Store>>, ctx: Option<egui::Context>) -> Saver {
        let saver = Saver {
            inner: Arc::new(SaverInner {
                slot: Mutex::new(None),
                wake: Condvar::new(),
            }),
        };
        let inner = saver.inner.clone();
        let thread_store = store.clone();
        let spawned = std::thread::Builder::new()
            .name("store-save".into())
            .spawn(move || {
                loop {
                    let job = {
                        let mut slot = inner.slot.lock_or_recover();
                        loop {
                            if let Some(job) = slot.take() {
                                break job;
                            }
                            slot = inner
                                .wake
                                .wait(slot)
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                        }
                    };
                    let seq = job.seq;
                    // A panic while writing must not end the thread (the next save would never
                    // run); it is a failed save, tried again like any other.
                    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run()))
                        .unwrap_or_else(|_| SaveOutcome {
                            seq,
                            superseded: false,
                            failed: vec![SaveFailure::Panicked],
                            images_done: Vec::new(),
                            key: None,
                            scrubbed: None,
                        });
                    // Nor a panic while recording the result: the thread must keep saving.
                    let recorded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let _ = thread_store.lock_or_recover().finish_save(out);
                        if let Some(ctx) = &ctx {
                            ctx.request_repaint();
                        }
                    }));
                    if recorded.is_err() {
                        eprintln!("the save thread hit a problem recording a save; going on");
                    }
                }
            });
        match spawned {
            Ok(_) => store.lock_or_recover().saver = Some(saver.clone()),
            // Without the thread the store keeps saving on the calling thread, as before.
            Err(e) => eprintln!("couldn't start the save thread ({e}); saving in place"),
        }
        saver
    }

    /// Queue `job`, unless a newer one is waiting already. Only the slot is locked (briefly).
    pub(crate) fn submit(&self, job: SaveJob) {
        let mut slot = self.inner.slot.lock_or_recover();
        if slot.as_ref().is_none_or(|waiting| waiting.seq < job.seq) {
            *slot = Some(job);
            self.inner.wake.notify_one();
        }
    }
}

#[cfg(test)]
mod tests;
