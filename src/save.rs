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
        // Mark the files on disk, to see which ones a save rewrites: the settings, the secrets
        // and each folder's file under snippets/ (#273).
        let folder_files: Vec<String> = std::fs::read_dir(dir.join("snippets"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(folder_files.len() >= 2, "{folder_files:?}");
        for f in ["settings.json", "secrets.json"] {
            std::fs::write(dir.join(f), b"marker").unwrap();
        }
        for f in &folder_files {
            std::fs::write(dir.join("snippets").join(f), b"marker").unwrap();
        }
        // (A file that moved is no longer where it was: not marked.)
        let marked = |f: &str| std::fs::read(dir.join(f)).is_ok_and(|b| b == b"marker");
        s.add_text("history only".into());
        s.save().unwrap();
        assert!(marked("settings.json") && marked("secrets.json"));
        assert!(
            folder_files
                .iter()
                .all(|f| marked(&format!("snippets/{f}")))
        );
        // (The first folder is "No folder", which isn't written while nothing is in it.)
        let first = s.folders.iter().position(|f| !f.loose).unwrap();
        s.folders[first].name = "Renamed".into();
        s.save().unwrap();
        assert!(!marked("snippets/Renamed.json"), "the snippets changed");
        let untouched = folder_files
            .iter()
            .filter(|f| marked(&format!("snippets/{f}")))
            .count();
        assert_eq!(untouched, folder_files.len() - 1, "only that folder's file");
        assert!(marked("settings.json") && marked("secrets.json"));
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// PR #142 review (blocking): `save_now`'s snapshot is skipped as superseded when a newer
    /// one got the disk first, and that newer write may have failed. `save_now` then writes a
    /// fresh snapshot instead of reporting success with the state at quit not on disk.
    #[test]
    fn the_final_save_is_written_even_when_a_newer_failed_write_superseded_it() {
        let (dir, store) = store_in("quit-superseded");
        store
            .lock_or_recover()
            .add_text("copied before quitting".into());
        // A newer snapshot than the one `save_now` is about to take has had the disk, and its
        // write failed (as the steps below show, nothing of it reached the disk).
        {
            let s = store.lock_or_recover();
            s.disk.lock_or_recover().skip_up_to(s.save_seq + 1);
        }
        assert!(texts(&reload(&dir)).is_empty());
        save_now(&store).unwrap();
        assert_eq!(texts(&reload(&dir)), ["copied before quitting"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same, in the order the reviewer saw it happen, through `save_now` itself: quit comes
    /// while a save is being written (the disk lock held), so `save_now` takes its snapshot and
    /// waits. Meanwhile the watcher takes a newer snapshot, which gets the disk first and whose
    /// write fails (nothing of it reaches the disk). `save_now`'s own snapshot is then skipped
    /// as superseded; it must take a fresh one and write it, not return Ok with nothing written.
    /// Deterministic: only the `save_now` thread waits for the disk lock.
    #[test]
    fn the_final_save_superseded_while_it_waits_for_the_disk_writes_a_fresh_snapshot() {
        let (dir, store) = store_in("rev-quit-superseded");
        let disk = store.lock_or_recover().disk.clone();
        store
            .lock_or_recover()
            .add_text("copied before quitting".into());
        let held = disk.lock_or_recover();
        let before = store.lock_or_recover().save_seq;
        let quit = {
            let store = store.clone();
            std::thread::spawn(move || save_now(&store))
        };
        let until = Instant::now() + Duration::from_secs(10);
        while store.lock_or_recover().save_seq == before {
            assert!(Instant::now() < until, "save_now never took its snapshot");
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut held = held;
        {
            let mut s = store.lock_or_recover();
            s.add_text("watcher copy".into());
            let watcher_job = s.begin_save().unwrap();
            assert_eq!(watcher_job.seq, before + 2, "newer than save_now's");
            // It had the disk, and its write failed before writing anything.
            held.skip_up_to(watcher_job.seq);
        }
        drop(held);
        quit.join().unwrap().unwrap();
        assert_eq!(
            store.lock_or_recover().save_seq,
            before + 3,
            "save_now took a fresh snapshot"
        );
        assert_eq!(
            texts(&reload(&dir)),
            ["watcher copy", "copied before quitting"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reviewer repro with real threads: `save_now` (as in `before_quit`) racing the save
    /// thread for the disk lock, every write on the save thread failing. `save_now` must never
    /// return Ok with its own state missing from disk.
    #[test]
    fn the_final_save_racing_a_failing_save_thread_is_never_lost() {
        let mut hits = 0;
        let tries = 20;
        for n in 0..tries {
            let (dir, store) = store_in(&format!("rev-quit-race-{n}"));
            let disk = store.lock_or_recover().disk.clone();
            disk.lock_or_recover().hook = Some(Box::new(|| {
                if std::thread::current().name() == Some("store-save") {
                    panic!("write failed on the save thread");
                }
            }));
            Saver::spawn(store.clone(), None);
            store
                .lock_or_recover()
                .add_text("copied before quitting".into());
            // A write in progress (the disk lock held), as when quit comes mid-save.
            let held = disk.lock_or_recover();
            let q = {
                let store = store.clone();
                std::thread::spawn(move || save_now(&store))
            };
            let until = Instant::now() + Duration::from_secs(10);
            while store.lock_or_recover().dirty {
                assert!(Instant::now() < until, "save_now never took its snapshot");
                std::thread::sleep(Duration::from_millis(1));
            }
            {
                let mut s = store.lock_or_recover();
                s.add_text("watcher copy".into());
                s.save_in_background(0);
            }
            std::thread::sleep(Duration::from_millis(20));
            drop(held);
            let res = q.join().unwrap();
            let on_disk = texts(&reload(&dir));
            if res.is_ok() && !on_disk.contains(&"copied before quitting".to_string()) {
                hits += 1;
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        assert_eq!(hits, 0, "save_now returned Ok with its state missing");
    }

    /// Reviewer repro, free-running: the watcher saves in the background over and over (every
    /// background write fails) while `save_now` runs 1,500 times. Slow, so run by hand:
    /// `cargo test --release free_running -- --ignored`.
    #[test]
    #[ignore = "slow stress test, run by hand"]
    fn the_final_save_racing_a_free_running_watcher_is_never_lost() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let (dir, store) = store_in("rev-quit-free");
        store.lock_or_recover().settings.max_history = 50;
        let disk = store.lock_or_recover().disk.clone();
        disk.lock_or_recover().hook = Some(Box::new(|| {
            if std::thread::current().name() == Some("store-save") {
                panic!("write failed on the save thread");
            }
        }));
        Saver::spawn(store.clone(), None);
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = {
            let store = store.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut i = 0;
                while !stop.load(Ordering::Relaxed) {
                    let mut s = store.lock_or_recover();
                    s.add_text(format!("watcher copy {i}"));
                    s.save_in_background(u64::MAX);
                    drop(s);
                    i += 1;
                    std::thread::yield_now();
                }
            })
        };
        let tries = 1500;
        let mut hits = 0;
        for n in 0..tries {
            let marker = format!("before quit {n}");
            {
                // Pinned, so the watcher's copies can't push it out of the 50-item history.
                let mut s = store.lock_or_recover();
                s.add_text(marker.clone());
                s.clips[0].pinned = true;
                s.touch();
            }
            if save_now(&store).is_ok() {
                let _d = disk.lock_or_recover();
                let db = rusqlite::Connection::open(dir.join("history.db")).unwrap();
                let found: i64 = db
                    .query_row(
                        "SELECT count(*) FROM clips WHERE text = ?1",
                        [&marker],
                        |r| r.get(0),
                    )
                    .unwrap();
                if found == 0 {
                    hits += 1;
                }
            }
        }
        stop.store(true, Ordering::Relaxed);
        watcher.join().unwrap();
        eprintln!("free-running: Ok with the state missing in {hits}/{tries} calls");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(hits, 0);
    }

    /// PR #142 review: a failure from an older save, recorded after a newer one worked, shows
    /// no error (everything is saved).
    #[test]
    fn an_old_failure_recorded_late_shows_no_error() {
        let (dir, store) = store_in("save-stale-failure");
        let mut s = store.lock_or_recover();
        s.add_text("one".into());
        let old = s.begin_save().unwrap();
        s.add_text("two".into());
        let new = s.begin_save().unwrap();
        s.disk
            .lock_or_recover()
            .db
            .as_ref()
            .unwrap()
            .fail_writes(true);
        let old_out = old.run();
        s.disk
            .lock_or_recover()
            .db
            .as_ref()
            .unwrap()
            .fail_writes(false);
        assert!(!old_out.failed.is_empty(), "the old one failed");
        let new_out = new.run();
        s.finish_save(new_out).unwrap();
        s.finish_save(old_out).unwrap();
        assert!(s.save_error.is_none());
        assert!(!s.dirty);
        drop(s);
        assert_eq!(texts(&reload(&dir)), ["two", "one"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// PR #142 review: a snapshot taken before "Set the old history aside…" never writes into
    /// the new history.db.
    #[test]
    fn a_snapshot_from_before_a_set_aside_writes_nothing() {
        let dir = crate::store::tests::test_dir("save-set-aside");
        std::fs::write(dir.join("history.db"), [7u8; 4096]).unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(s.history_can_be_set_aside());
        s.add_text("kept".into());
        let old = s.begin_save().unwrap();
        s.set_history_aside(12345).unwrap();
        assert!(old.run().superseded);
        s.save().unwrap();
        assert_eq!(texts(&reload(&dir)), ["kept"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The reviewer's stress test (PR #142), run by hand:
    // `STRESS_ROUNDS=50 cargo test --release reviewer_stress -- --ignored --nocapture`.
    // Four threads change the store at random (texts, pictures, delete and undo, pins, names,
    // settings, snippets) and save in the background; history.db writes fail on and off, the
    // save thread panics in about one write in eight, and a watchdog checks that nothing on
    // disk goes back. At the end: save_now, reload, and disk must equal memory.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn snapshot_of(s: &Store) -> Vec<(u64, String, bool, Option<String>)> {
        s.clips
            .iter()
            .filter(|c| c.sensitive.is_none())
            .map(|c| {
                (
                    c.id,
                    c.text()
                        .map(str::to_owned)
                        .unwrap_or_else(|| "<img>".into()),
                    c.pinned,
                    c.name.clone(),
                )
            })
            .collect()
    }

    fn stress_round(seed: u64) {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        let name = format!("stress-{seed}");
        let (dir, store) = store_in(&name);
        store.lock_or_recover().settings.max_history = 60;
        let stop = Arc::new(AtomicBool::new(false));
        let panics = Arc::new(AtomicU64::new(0));
        {
            let disk = store.lock_or_recover().disk.clone();
            let mut r = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
            let panics = panics.clone();
            disk.lock_or_recover().hook = Some(Box::new(move || {
                if std::thread::current().name() == Some("store-save") && r.below(8) == 0 {
                    panics.fetch_add(1, Ordering::Relaxed);
                    panic!("injected panic while writing");
                }
                if r.below(4) == 0 {
                    std::thread::sleep(Duration::from_micros(r.below(3000)));
                }
            }));
        }
        Saver::spawn(store.clone(), None);
        let injector = {
            let disk = store.lock_or_recover().disk.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut r = Rng(seed.wrapping_mul(31) | 1);
                while !stop.load(Ordering::Relaxed) {
                    if let Some(db) = &disk.lock_or_recover().db {
                        db.fail_writes(r.below(3) == 0);
                    }
                    std::thread::sleep(Duration::from_micros(200 + r.below(2000)));
                }
                if let Some(db) = &disk.lock_or_recover().db {
                    db.fail_writes(false);
                }
            })
        };
        let watchdog = {
            let disk = store.lock_or_recover().disk.clone();
            let stop = stop.clone();
            let dir = dir.clone();
            std::thread::spawn(move || {
                let mut last_marker = 0u64;
                let mut last_next = 0u64;
                let mut checks = 0u64;
                while !stop.load(Ordering::Relaxed) {
                    {
                        let _d = disk.lock_or_recover();
                        if let Ok(b) = std::fs::read(dir.join("settings.json"))
                            && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b)
                            && let Some(m) = v
                                .get("sensitive_ttl_secs")
                                .and_then(serde_json::Value::as_u64)
                        {
                            assert!(
                                m >= last_marker,
                                "settings.json went back: {m} < {last_marker}"
                            );
                            last_marker = m;
                        }
                        if let Ok(c) = rusqlite::Connection::open_with_flags(
                            dir.join("history.db"),
                            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                        ) && let Ok(v) =
                            c.query_row("SELECT value FROM meta WHERE key = 'next_id'", [], |r| {
                                r.get::<_, String>(0)
                            })
                        {
                            let n: u64 = v.parse().unwrap();
                            assert!(
                                n >= last_next,
                                "history.db next_id went back: {n} < {last_next}"
                            );
                            last_next = n;
                        }
                        checks += 1;
                    }
                    std::thread::sleep(Duration::from_micros(100));
                }
                checks
            })
        };
        let workers: Vec<_> = (0..4)
            .map(|t| {
                let store = store.clone();
                std::thread::spawn(move || {
                    let mut r = Rng(seed.wrapping_add(t * 7919 + 1) | 1);
                    for i in 0..1500u64 {
                        let mut s = store.lock_or_recover();
                        match r.below(10) {
                            0..=3 => {
                                s.add_text(format!(
                                    "note from worker {t} number {i} kind {}",
                                    r.below(1000)
                                ));
                            }
                            4 => {
                                let px = vec![(i % 255) as u8; 4 * 4 * 4];
                                s.add_image(4, 4, px, (t << 40) | (i << 8) | 7);
                            }
                            5 => {
                                if !s.clips.is_empty() {
                                    let k = r.below(s.clips.len() as u64) as usize;
                                    let id = s.clips[k].id;
                                    let pic = s.image(id);
                                    let clip = s.clips[k].clone();
                                    s.remove(id);
                                    if r.below(2) == 0 {
                                        if let Some(p) = pic {
                                            s.put_image(id, p);
                                        }
                                        s.clips.insert(0, clip);
                                        s.touch();
                                    }
                                }
                            }
                            6 => {
                                if !s.clips.is_empty() {
                                    let k = r.below(s.clips.len() as u64) as usize;
                                    s.clips[k].pinned = !s.clips[k].pinned;
                                    s.touch();
                                }
                            }
                            7 => {
                                s.settings.sensitive_ttl_secs += 1;
                                s.touch();
                            }
                            8 => {
                                if !s.clips.is_empty() {
                                    let k = r.below(s.clips.len() as u64) as usize;
                                    let id = s.clips[k].id;
                                    s.rename_clip(id, &format!("n{i}"));
                                }
                            }
                            _ => {
                                s.folders[0].name = format!("F{}", r.below(5));
                                s.touch();
                            }
                        }
                        if r.below(3) == 0 {
                            let now = crate::store::now_secs() + r.below(2) * 10;
                            s.save_in_background(now);
                        }
                        drop(s);
                        if r.below(5) == 0 {
                            std::thread::sleep(Duration::from_micros(r.below(500)));
                        }
                    }
                })
            })
            .collect();
        for w in workers {
            w.join().unwrap();
        }
        stop.store(true, Ordering::Relaxed);
        injector.join().unwrap();
        let checks = watchdog.join().unwrap();
        // Quit.
        save_now(&store).unwrap();
        let s = store.lock_or_recover();
        assert!(s.save_error.is_none(), "{:?}", s.save_error);
        let mine = snapshot_of(&s);
        let back = reload(&dir);
        assert_eq!(snapshot_of(&back), mine, "disk == memory (seed {seed})");
        assert_eq!(
            back.settings.sensitive_ttl_secs,
            s.settings.sensitive_ttl_secs
        );
        assert_eq!(back.folders[0].name, s.folders[0].name);
        let want: std::collections::BTreeSet<u64> = s
            .clips
            .iter()
            .filter(|c| c.is_image())
            .map(|c| c.id)
            .collect();
        let have: std::collections::BTreeSet<u64> = std::fs::read_dir(dir.join("images"))
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().to_str()?.strip_suffix(".png")?.parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(have, want, "picture files (seed {seed})");
        for id in &want {
            let img = image::open(dir.join("images").join(format!("{id}.png"))).unwrap();
            assert_eq!((img.width(), img.height()), (4, 4));
        }
        eprintln!(
            "STRESS seed {seed}: {} items, {} pictures, {} injected panics, {} watchdog checks, {} saves",
            mine.len(),
            want.len(),
            panics.load(Ordering::Relaxed),
            checks,
            s.finished_seq
        );
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "stress test, run by hand"]
    fn reviewer_stress_saves() {
        let base: u64 = std::env::var("STRESS_SEED")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let rounds: u64 = std::env::var("STRESS_ROUNDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5);
        for k in 0..rounds {
            stress_round(base * 1000 + k);
        }
    }
}
