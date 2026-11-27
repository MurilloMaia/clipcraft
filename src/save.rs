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
    Settings(Box<Settings>),
    Secrets(Vec<crate::secrets::SecretMeta>),
}

impl JsonFile {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            JsonFile::Snippets(_) => "snippets.json",
            JsonFile::Settings(_) => "settings.json",
            JsonFile::Secrets(_) => "secrets.json",
        }
    }

    fn bytes(&self) -> serde_json::Result<Vec<u8>> {
        match self {
            JsonFile::Snippets(v) => serde_json::to_vec_pretty(v),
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
        } = self;
        let mut out = SaveOutcome {
            seq,
            superseded: false,
            failed: Vec::new(),
            images_done: Vec::new(),
            key: None,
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
        // If the folder can't be made, the writes below say why.
        let _ = std::fs::create_dir_all(&dir);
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
        if let Some(db) = &mut disk.db
            && let Err(e) = db.sync(&clips, next_id)
        {
            out.failed.push(SaveFailure::History(e));
        }
        for f in files {
            let file = f.name();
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

fn content_hash(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Write `bytes` to `path`: into `path.tmp` first, synced to the disk, then renamed over
/// `path`, so a crash or a power cut leaves the old file or the new one, never a part or an
/// empty one. On failure `path` is as it was.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

fn write_png(path: &Path, img: &Picture) -> Result<(), image::ImageError> {
    let Some(buf) = image::RgbaImage::from_raw(img.0 as u32, img.1 as u32, img.2.clone()) else {
        return Ok(());
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    buf.save(path)
}

/// Save now on this thread, without holding the store lock while writing: the final save on
/// quit, and a factory reset. A save the [`Saver`] is writing meanwhile finishes first (the
/// disk lock), and one still waiting is skipped as older. Saves even when nothing is marked
/// changed, since a background save may have taken the changes and not be written yet.
pub fn save_now(store: &Mutex<Store>) -> Result<(), SaveError> {
    let Some(job) = store.lock_or_recover().begin_save() else {
        return Ok(());
    };
    let out = job.run();
    store.lock_or_recover().finish_save(out)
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
                        });
                    let _ = thread_store.lock_or_recover().finish_save(out);
                    if let Some(ctx) = &ctx {
                        ctx.request_repaint();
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
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// A store on a fresh folder, as the app loads it, with secrets in memory.
    fn store_in(name: &str) -> (PathBuf, Arc<Mutex<Store>>) {
        let dir = crate::store::tests::test_dir(name);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        (dir, Arc::new(Mutex::new(s)))
    }

    /// What a new start would find on disk.
    fn reload(dir: &Path) -> Store {
        Store::load_from(Some(dir.to_path_buf()))
    }

    fn texts(s: &Store) -> Vec<String> {
        s.clips
            .iter()
            .filter_map(|c| c.text().map(str::to_owned))
            .collect()
    }

    /// Wait (at most 10 s) until the store has taken the result of save `seq`.
    fn wait_finished(store: &Mutex<Store>, seq: u64) {
        let until = Instant::now() + Duration::from_secs(10);
        while store.lock_or_recover().finished_seq < seq {
            assert!(Instant::now() < until, "save {seq} never finished");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Make the next job wait inside the disk lock until `go` gets a message; `entered` gets the
    /// name of the thread writing once it is waiting. Later jobs pass straight through.
    fn block_next_write(
        store: &Mutex<Store>,
    ) -> (mpsc::Receiver<Option<String>>, mpsc::Sender<()>) {
        let (entered_tx, entered) = mpsc::channel();
        let (go, go_rx) = mpsc::channel::<()>();
        let mut once = Some((entered_tx, go_rx));
        let disk = store.lock_or_recover().disk.clone();
        disk.lock_or_recover().hook = Some(Box::new(move || {
            if let Some((entered, go)) = once.take() {
                let _ = entered.send(std::thread::current().name().map(str::to_owned));
                let _ = go.recv_timeout(Duration::from_secs(10));
            }
        }));
        (entered, go)
    }

    /// #126: a thread that panics while holding the store lock no longer takes the app down:
    /// later locks work, and the save (the final one too) still writes what the store holds.
    #[test]
    fn the_store_keeps_working_and_saving_after_a_panic_while_locked() {
        let (dir, store) = store_in("save-after-poison");
        let s2 = store.clone();
        let r = std::thread::spawn(move || {
            let mut s = s2.lock_or_recover();
            s.add_text("copied just before".into());
            panic!("an odd clipboard payload");
        })
        .join();
        assert!(r.is_err());
        assert!(store.is_poisoned());
        store.lock_or_recover().add_text("copied after".into());
        assert!(!store.is_poisoned());
        save_now(&store).unwrap();
        assert_eq!(texts(&reload(&dir)), ["copied after", "copied just before"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #126: the save thread writes with the store unlocked: while a write is held up, the
    /// store can be locked and changed, and that change is saved by the next save.
    #[test]
    fn a_background_save_does_not_hold_the_store_lock() {
        let (dir, store) = store_in("save-unlocked");
        let (entered, go) = block_next_write(&store);
        Saver::spawn(store.clone(), None);
        {
            let mut s = store.lock_or_recover();
            s.add_text("first".into());
            s.save_in_background(crate::store::now_secs());
            assert!(!s.dirty, "taken by the save thread");
        }
        let writer = entered.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(
            writer.as_deref(),
            Some("store-save"),
            "written on the save thread"
        );
        // The writer is inside the disk lock now. The store is free.
        let mut s = store
            .try_lock()
            .expect("the store is unlocked while saving");
        s.add_text("while writing".into());
        assert!(s.dirty);
        drop(s);
        go.send(()).unwrap();
        wait_finished(&store, 1);
        {
            let s = store.lock_or_recover();
            assert!(s.save_error.is_none());
            assert!(s.dirty, "the change made while writing still needs a save");
        }
        assert_eq!(texts(&reload(&dir)), ["first"], "the snapshot was written");
        store
            .lock_or_recover()
            .save_in_background(crate::store::now_secs());
        wait_finished(&store, 2);
        assert_eq!(texts(&reload(&dir)), ["while writing", "first"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #126: a snapshot taken earlier never overwrites a newer one, whichever runs last.
    #[test]
    fn an_older_snapshot_never_overwrites_a_newer_one() {
        let (dir, store) = store_in("save-order");
        let mut s = store.lock_or_recover();
        s.add_text("one".into());
        let old = s.begin_save().unwrap();
        s.add_text("two".into());
        s.settings.max_history = 77;
        let new = s.begin_save().unwrap();
        let new_out = new.run();
        let old_out = old.run();
        assert!(!new_out.superseded);
        assert!(old_out.superseded, "the older one wrote nothing");
        s.finish_save(new_out).unwrap();
        s.finish_save(old_out).unwrap();
        drop(s);
        let back = reload(&dir);
        assert_eq!(texts(&back), ["two", "one"]);
        assert_eq!(back.settings.max_history, 77);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #126: the save thread keeps the newest job waiting, never an older one handed in late.
    #[test]
    fn the_saver_keeps_the_newest_job_waiting() {
        let (dir, store) = store_in("save-slot");
        let (entered, go) = block_next_write(&store);
        let saver = Saver::spawn(store.clone(), None);
        store.lock_or_recover().touch();
        store.lock_or_recover().save_in_background(0);
        entered.recv_timeout(Duration::from_secs(10)).unwrap();
        // Job 1 is being written. Job 2 is taken first but handed in after job 3.
        let (two, three) = {
            let mut s = store.lock_or_recover();
            s.add_text("two".into());
            let two = s.begin_save().unwrap();
            s.add_text("three".into());
            (two, s.begin_save().unwrap())
        };
        saver.submit(three);
        saver.submit(two);
        assert_eq!(
            saver.inner.slot.lock_or_recover().as_ref().map(|j| j.seq),
            Some(3)
        );
        go.send(()).unwrap();
        wait_finished(&store, 3);
        assert_eq!(texts(&reload(&dir)), ["three", "two"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #126: many changes from two threads, saved in the background as they come: what ends
    /// up on disk is the last state, in order, with nothing lost.
    #[test]
    fn rapid_changes_from_two_threads_are_all_saved_in_order() {
        let (dir, store) = store_in("save-rapid");
        store.lock_or_recover().settings.max_history = 1000;
        Saver::spawn(store.clone(), None);
        let other = {
            let store = store.clone();
            std::thread::spawn(move || {
                for i in 0..100 {
                    let mut s = store.lock_or_recover();
                    s.add_text(format!("watcher {i}"));
                    s.save_in_background(0);
                }
            })
        };
        for i in 0..100 {
            let mut s = store.lock_or_recover();
            s.add_text(format!("ui {i}"));
            s.save_in_background(0);
        }
        other.join().unwrap();
        // As on quit: the last state, whatever the save thread is doing.
        save_now(&store).unwrap();
        let mine = texts(&store.lock_or_recover());
        assert_eq!(mine.len(), 200);
        assert_eq!(texts(&reload(&dir)), mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #126: quitting while the save thread is still writing: `before_quit` returns only once
    /// the store as it is at quit is on disk.
    #[test]
    fn the_final_save_on_quit_writes_the_last_changes() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = crate::app::ShelfApp::new(
            &cc,
            Some(std::env::temp_dir().join("clipcraft-test-never-written.png")),
            false,
        );
        let (dir, store) = store_in("save-on-quit");
        app.store = store.clone();
        app.screenshot = None;
        let (entered, go) = block_next_write(&store);
        Saver::spawn(store.clone(), None);
        {
            let mut s = store.lock_or_recover();
            s.add_text("saved in the background".into());
            s.save_in_background(0);
        }
        entered.recv_timeout(Duration::from_secs(10)).unwrap();
        store
            .lock_or_recover()
            .add_text("copied right before quitting".into());
        // Let the held-up write go a little later, while `before_quit` waits for the disk.
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            go.send(()).unwrap();
        });
        app.before_quit();
        assert_eq!(
            texts(&reload(&dir)),
            ["copied right before quitting", "saved in the background"]
        );
        release.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #141 review: a JSON file whose content didn't change since it was last written is not
    /// written again; one that changed is.
    #[test]
    fn unchanged_json_files_are_not_written_again() {
        let (dir, store) = store_in("save-skip-unchanged");
        let mut s = store.lock_or_recover();
        s.save().unwrap();
        // Mark the files on disk, to see which ones a save rewrites.
        for f in ["snippets.json", "settings.json", "secrets.json"] {
            std::fs::write(dir.join(f), b"marker").unwrap();
        }
        let marked = |f: &str| std::fs::read(dir.join(f)).unwrap() == b"marker";
        s.add_text("history only".into());
        s.save().unwrap();
        assert!(marked("snippets.json") && marked("settings.json") && marked("secrets.json"));
        s.folders[0].name = "Renamed".into();
        s.save().unwrap();
        assert!(!marked("snippets.json"), "the snippets changed");
        assert!(marked("settings.json") && marked("secrets.json"));
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
