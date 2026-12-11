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
fn block_next_write(store: &Mutex<Store>) -> (mpsc::Receiver<Option<String>>, mpsc::Sender<()>) {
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
