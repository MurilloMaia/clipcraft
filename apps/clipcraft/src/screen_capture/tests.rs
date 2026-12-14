use super::*;
use crate::store::ClipData;
use std::cell::Cell;

const SHOT: &str = "Screenshot 2026-12-14 at 10.20.30.png";

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn temp_folder(tag: &str) -> PathBuf {
    let d = crate::store::tests::test_dir(tag);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A small PNG of one colour, so two files of the same colour are the same picture.
fn write_png(path: &Path, shade: u8) {
    image::RgbaImage::from_pixel(4, 3, image::Rgba([shade, 20, 30, 255]))
        .save_with_format(path, image::ImageFormat::Png)
        .unwrap();
}

fn store_with(dir: &Path, on: bool) -> Mutex<Store> {
    let mut s = Store::load_from(Some(dir.to_path_buf()));
    s.vault = crate::secrets::Vault::memory(Default::default());
    s.settings.watch_screenshots = on;
    Mutex::new(s)
}

fn images(store: &Mutex<Store>) -> usize {
    store
        .lock()
        .unwrap()
        .clips
        .iter()
        .filter(|c| matches!(c.data, ClipData::Image { .. }))
        .count()
}

/// The switch is found on a minute ago and the files are looked at in a few seconds, so a file
/// made now is newer than the switch and old enough to be settled.
fn switch_found(store: &Mutex<Store>, tracker: &mut Tracker, folder: &Path) {
    let past = SystemTime::now() - secs(60);
    assert!(!poll_store(
        store,
        tracker,
        true,
        || folder.to_path_buf(),
        past
    ));
}

fn look(store: &Mutex<Store>, tracker: &mut Tracker, folder: &Path) -> bool {
    let later = SystemTime::now() + secs(5);
    poll_store(store, tracker, true, || folder.to_path_buf(), later)
}

// Unix only: the paths are macOS ones ("/Volumes/..." is not absolute on Windows). Screenshot files are watched only on macOS (#427).
#[cfg(unix)]
#[test]
fn the_location_is_the_preference_or_the_desktop() {
    let home = Path::new("/Users/me");
    let desktop = home.join("Desktop");
    assert_eq!(resolve_location(None, home), desktop);
    assert_eq!(resolve_location(Some(""), home), desktop);
    assert_eq!(resolve_location(Some("   "), home), desktop);
    // A relative path means nothing to the system: the Desktop.
    assert_eq!(resolve_location(Some("Shots"), home), desktop);
    assert_eq!(
        resolve_location(Some("/Volumes/Work/Shots"), home),
        PathBuf::from("/Volumes/Work/Shots")
    );
    assert_eq!(
        resolve_location(Some("~/Pictures/Shots"), home),
        home.join("Pictures/Shots")
    );
    assert_eq!(resolve_location(Some("~"), home), home);
}

#[test]
fn only_the_systems_screenshot_names_count() {
    for yes in [
        SHOT,
        "Screenshot 2026-12-14 at 9.05.01 AM.png",
        // The space before AM and PM is a narrow no-break space on recent systems.
        "Screenshot 2026-12-14 at 9.05.01\u{202f}PM.png",
        "Screenshot 2026-12-14 at 10.20.30 (2).png",
        "Bildschirmfoto 2026-12-14 um 10.20.30.png",
        "Captura de Tela 2026-12-14 às 10.20.30.png",
        "Screenshot 2026-12-14 at 10.20.30.PNG",
    ] {
        assert!(is_screenshot_name(yes), "{yes}");
    }
    for no in [
        // The name the system gives a file it is still writing.
        ".Screenshot 2026-12-14 at 10.20.30.png",
        "Screenshot 2026-12-14 at 10.20.30.jpg",
        "Screenshot 2026-12-14 at 10.20.30",
        "Screenshot.png",
        "photo.png",
        "2026-12-14 at 10.20.30.png",
        "Screenshot 2026-12-14.png",
        "Screenshot 2026-12-14at 10.20.30.png",
        "notes 2026-12-14 at ten.png",
        "",
    ] {
        assert!(!is_screenshot_name(no), "{no}");
    }
}

/// Off means nothing is watched: the folder is not even asked for, and what was learned while
/// it was on is forgotten.
#[test]
fn nothing_is_watched_while_it_is_off() {
    let dir = temp_folder("shots-off");
    write_png(&dir.join(SHOT), 1);
    let asked = Cell::new(0);
    let mut tracker = Tracker::default();
    let found = tracker.poll(
        false,
        || {
            asked.set(asked.get() + 1);
            dir.clone()
        },
        SystemTime::now() + secs(5),
    );
    assert!(found.is_empty());
    assert_eq!(asked.get(), 0, "the folder was looked at while off");
    assert!(tracker.since.is_none() && tracker.seen.is_empty());

    // On, then off again: the switch time is forgotten, so the next time on is a new switch.
    tracker.poll(true, || dir.clone(), SystemTime::now() - secs(60));
    assert!(tracker.since.is_some());
    tracker.poll(false, || dir.clone(), SystemTime::now());
    assert!(tracker.since.is_none() && tracker.looked.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_files_newer_than_the_switch_are_taken_and_only_once() {
    let dir = temp_folder("shots-newer");
    // A screenshot from before the switch; the switch is found on just after it.
    write_png(&dir.join("Screenshot 2020-01-01 at 8.00.00.png"), 9);
    let mut tracker = Tracker::default();
    std::thread::sleep(Duration::from_millis(50));
    let switched = SystemTime::now();
    assert!(tracker.poll(true, || dir.clone(), switched).is_empty());
    std::thread::sleep(Duration::from_millis(50));

    // A new one, a file that is not a screenshot name, and a hidden one being written.
    write_png(&dir.join("Screenshot 2099-01-01 at 8.00.00.png"), 1);
    write_png(&dir.join("holiday.png"), 2);
    write_png(&dir.join(".Screenshot 2099-01-01 at 8.00.01.png"), 3);
    let later = SystemTime::now() + secs(10);
    let found = tracker.poll(true, || dir.clone(), later);
    assert_eq!(
        found,
        vec![dir.join("Screenshot 2099-01-01 at 8.00.00.png")]
    );
    // Once, and the old one never.
    assert!(
        tracker
            .poll(true, || dir.clone(), later + secs(10))
            .is_empty()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_may_still_be_written_waits_for_the_next_look() {
    let dir = temp_folder("shots-settle");
    let mut tracker = Tracker::default();
    let past = SystemTime::now() - secs(60);
    tracker.poll(true, || dir.clone(), past);
    write_png(&dir.join(SHOT), 4);
    // Looked at the moment it was written: too fresh.
    assert!(
        tracker
            .poll(true, || dir.clone(), SystemTime::now())
            .is_empty()
    );
    // The folder did not change again, yet it is looked at once more.
    let found = tracker.poll(true, || dir.clone(), SystemTime::now() + secs(5));
    assert_eq!(found, vec![dir.join(SHOT)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_screenshot_becomes_one_picture_from_the_screenshot_tool() {
    let dir = temp_folder("shots-in");
    let store = store_with(&dir.join("data"), true);
    let mut tracker = Tracker::default();
    switch_found(&store, &mut tracker, &dir);
    write_png(&dir.join(SHOT), 5);
    assert!(look(&store, &mut tracker, &dir));
    assert_eq!(images(&store), 1);
    {
        let s = store.lock().unwrap();
        let src = s.clips[0].source.as_ref().unwrap();
        assert_eq!(src.name, "Screenshot");
        assert!(matches!(
            s.clips[0].data,
            ClipData::Image {
                width: 4,
                height: 3
            }
        ));
    }
    // The same file is not added again.
    assert!(!look(&store, &mut tracker, &dir));
    assert_eq!(images(&store), 1);
    // The file was only read.
    assert!(dir.join(SHOT).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_is_added_while_the_switch_is_off_or_the_system_is_not_supported() {
    let dir = temp_folder("shots-off-store");
    let store = store_with(&dir.join("data"), false);
    let mut tracker = Tracker::default();
    let asked = Cell::new(false);
    write_png(&dir.join(SHOT), 6);
    let later = SystemTime::now() + secs(5);
    assert!(!poll_store(
        &store,
        &mut tracker,
        true,
        || {
            asked.set(true);
            dir.clone()
        },
        later
    ));
    assert!(!asked.get());
    assert_eq!(images(&store), 0);

    // On in settings.json but not on this system, or with pictures not saved: still nothing.
    store.lock().unwrap().settings.watch_screenshots = true;
    assert!(!poll_store(
        &store,
        &mut tracker,
        false,
        || dir.clone(),
        later
    ));
    store.lock().unwrap().settings.save_images = false;
    assert!(!poll_store(
        &store,
        &mut tracker,
        true,
        || dir.clone(),
        later
    ));
    assert_eq!(images(&store), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The screenshot was also copied (⌃⇧⌘4 with a saved file, or the thumbnail menu): the same
/// pixels are one item, whichever arrives first, and the file does not count as a clipboard copy.
#[test]
fn a_screenshot_that_was_also_copied_is_one_item() {
    let dir = temp_folder("shots-dup");
    let store = store_with(&dir.join("data"), true);
    let mut tracker = Tracker::default();
    switch_found(&store, &mut tracker, &dir);
    write_png(&dir.join(SHOT), 7);
    let (w, h, rgba) = read_picture(&dir.join(SHOT)).unwrap();
    let hash = hash_image(w, h, &rgba);
    let clipboard = || arboard::ImageData {
        width: w,
        height: h,
        bytes: rgba.clone().into(),
    };

    // Copied first, then the file shows up.
    {
        let mut s = store.lock().unwrap();
        s.last_seen = 0;
        assert!(crate::monitor::note_image_copy(
            &mut s,
            clipboard(),
            hash,
            &Default::default(),
            None,
            None,
            false
        ));
    }
    look(&store, &mut tracker, &dir);
    assert_eq!(images(&store), 1);
    // The file did not touch what the clipboard watcher counts as seen.
    assert_eq!(store.lock().unwrap().last_seen, hash);

    // The file first, then the same picture on the clipboard.
    let dir2 = temp_folder("shots-dup2");
    let store2 = store_with(&dir2.join("data"), true);
    let mut tracker2 = Tracker::default();
    switch_found(&store2, &mut tracker2, &dir2);
    write_png(&dir2.join(SHOT), 7);
    assert!(look(&store2, &mut tracker2, &dir2));
    assert_eq!(store2.lock().unwrap().last_seen, 0);
    {
        let mut s = store2.lock().unwrap();
        crate::monitor::note_image_copy(
            &mut s,
            clipboard(),
            hash,
            &Default::default(),
            None,
            None,
            false,
        );
    }
    assert_eq!(images(&store2), 1);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

// Unix only: it relies on Unix file times; the feature only runs on macOS. Screenshot files are watched only on macOS (#427).
#[cfg(unix)]
#[test]
fn pause_and_exclusions_apply_and_ignore_next_is_not_used_up() {
    let dir = temp_folder("shots-rules");
    let store = store_with(&dir.join("data"), true);
    let mut tracker = Tracker::default();
    switch_found(&store, &mut tracker, &dir);

    // Paused: not added, and not taken up later either.
    store.lock().unwrap().paused = true;
    write_png(&dir.join(SHOT), 8);
    assert!(!look(&store, &mut tracker, &dir));
    assert_eq!(images(&store), 0);
    store.lock().unwrap().paused = false;

    // An exclusion of the screenshot tool.
    store
        .lock()
        .unwrap()
        .settings
        .excluded_apps
        .push(source_app());
    write_png(&dir.join("Screenshot 2026-12-14 at 10.20.31.png"), 9);
    assert!(!look(&store, &mut tracker, &dir));
    assert_eq!(images(&store), 0);
    store.lock().unwrap().settings.excluded_apps.clear();

    // "Ignore next copy" waits for a real copy.
    store.lock().unwrap().ignore_next = true;
    write_png(&dir.join("Screenshot 2026-12-14 at 10.20.32.png"), 10);
    assert!(look(&store, &mut tracker, &dir));
    assert!(store.lock().unwrap().ignore_next);
    assert_eq!(images(&store), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_a_png_is_left_alone() {
    let dir = temp_folder("shots-bad");
    let store = store_with(&dir.join("data"), true);
    let mut tracker = Tracker::default();
    switch_found(&store, &mut tracker, &dir);
    std::fs::write(dir.join(SHOT), b"not a picture").unwrap();
    assert!(!look(&store, &mut tracker, &dir));
    assert_eq!(images(&store), 0);
    assert!(dir.join(SHOT).exists());
    let _ = std::fs::remove_dir_all(&dir);
}
