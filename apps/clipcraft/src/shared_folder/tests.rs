use super::*;
use std::collections::BTreeMap;

/// A fresh home folder of this test's own, removed when it is dropped. Every test works only
/// in one of these, never in the real home folder.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "clipcraft-shared-folder-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn own(&self) -> PathBuf {
        folders::website_dir(&self.0)
    }
    fn shared(&self) -> PathBuf {
        folders::shared_dir(&self.0)
    }
    /// The store edition has run (macOS made its container).
    fn with_store(self) -> Self {
        std::fs::create_dir_all(folders::store_container(&self.0).join("Data")).unwrap();
        self
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn put(dir: &Path, name: &str, text: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(name), text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Every file under `dir` with its contents, leaving out the note and the lock (the only two
/// things the copy may add to the old folder).
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = path.strip_prefix(root).unwrap().to_path_buf();
            if rel == Path::new(folders::COPIED_NOTE) || rel == Path::new(folders::LOCK_FILE) {
                continue;
            }
            if path.is_dir() {
                out.insert(rel.join(""), Vec::new());
                walk(root, &path, out);
            } else {
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// A website edition's folder with files and a sub-folder.
fn website_data(home: &Home) {
    put(&home.own(), "settings.json", "web");
    put(&home.own(), "history.db", "web-db");
    put(&home.own().join("images"), "a.png", "png");
}

const STAMP: &str = "2026-12-30 12.00.00";

fn never_asked() -> Choice {
    panic!("asked although only one edition has data")
}

fn idle(_: &Path) -> bool {
    false
}

/// No store container: nothing is copied, and the old folder stays as it was.
#[test]
fn without_the_store_edition_nothing_is_copied() {
    let home = Home::new("none");
    website_data(&home);
    let before = snapshot(&home.own());
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "n").unwrap(),
        Outcome::Nothing
    );
    assert_eq!(snapshot(&home.own()), before);
    assert!(!home.shared().exists());
}

/// Only the website edition has data: all of it is copied (files and folders), the old folder
/// is unchanged apart from the note, the folder rule then picks the shared folder, and a second
/// start copies nothing again.
#[test]
fn the_website_data_is_copied_and_the_old_folder_kept() {
    let home = Home::new("copy").with_store();
    website_data(&home);
    let before = snapshot(&home.own());
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "copied").unwrap(),
        Outcome::Copied
    );
    assert_eq!(snapshot(&home.own()), before);
    assert_eq!(snapshot(&home.shared()), before);
    assert_eq!(read(&home.own().join(folders::COPIED_NOTE)), "copied\n");
    assert!(!home.shared().parent().unwrap().join(COPYING).exists());
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
    // What an older copy saves afterwards stays in the old folder: never copied again.
    put(&home.own(), "settings.json", "web-later");
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "copied").unwrap(),
        Outcome::Nothing
    );
    assert_eq!(read(&home.shared().join("settings.json")), "web");
}

/// Both have data and the person uses this edition's: the store edition's data is kept in a
/// dated folder inside the shared folder, the website edition's is copied, and the old folder
/// is unchanged.
#[test]
fn using_the_website_data_keeps_the_store_data_aside() {
    let home = Home::new("web").with_store();
    website_data(&home);
    put(&home.shared(), "settings.json", "store");
    put(&home.shared(), "extra.json", "store-only");
    let before = snapshot(&home.own());
    let out = settle(&home.0, STAMP, idle, || Choice::Website, "n").unwrap();
    let aside = home.shared().join(format!("{STORE_ASIDE} {STAMP}"));
    assert_eq!(out, Outcome::KeptWebsite(aside.clone()));
    assert_eq!(snapshot(&home.own()), before);
    assert_eq!(read(&home.shared().join("settings.json")), "web");
    assert_eq!(read(&home.shared().join("images/a.png")), "png");
    assert!(!home.shared().join("extra.json").exists());
    assert_eq!(read(&aside.join("settings.json")), "store");
    assert_eq!(read(&aside.join("extra.json")), "store-only");
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
}

/// Both have data and the person uses the store edition's: nothing is copied or moved, the
/// note says the shared folder is used, and both folders stay as they were.
#[test]
fn using_the_store_data_changes_no_data() {
    let home = Home::new("store").with_store();
    website_data(&home);
    put(&home.shared(), "settings.json", "store");
    let own_before = snapshot(&home.own());
    let shared_before = snapshot(&home.shared());
    assert_eq!(
        settle(&home.0, STAMP, idle, || Choice::Store, "n").unwrap(),
        Outcome::KeptStore
    );
    assert_eq!(snapshot(&home.own()), own_before);
    assert_eq!(snapshot(&home.shared()), shared_before);
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
}

/// "Ask me later" changes nothing: no note, both folders as they were, the old folder in use.
#[test]
fn later_changes_nothing() {
    let home = Home::new("later").with_store();
    website_data(&home);
    put(&home.shared(), "settings.json", "store");
    let own_before = snapshot(&home.own());
    let shared_before = snapshot(&home.shared());
    assert_eq!(
        settle(&home.0, STAMP, idle, || Choice::Later, "n").unwrap(),
        Outcome::Later
    );
    assert_eq!(snapshot(&home.own()), own_before);
    assert_eq!(snapshot(&home.shared()), shared_before);
    assert!(!home.own().join(folders::COPIED_NOTE).exists());
    assert_eq!(folders::website_data_dir(&home.0), home.own());
}

/// A running copy on either folder (a new one's lock, or an older one's control channel):
/// nothing is copied and nobody is asked.
#[test]
fn a_running_copy_stops_the_copy() {
    let home = Home::new("busy").with_store();
    website_data(&home);
    let lock = crate::instance::take(&home.shared()).unwrap();
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "n").unwrap(),
        Outcome::Busy
    );
    drop(lock);
    let lock = crate::instance::take(&home.own()).unwrap();
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "n").unwrap(),
        Outcome::Busy
    );
    drop(lock);
    let own = home.own();
    let older = |d: &Path| d == own;
    assert_eq!(
        settle(&home.0, STAMP, older, never_asked, "n").unwrap(),
        Outcome::Busy
    );
    assert!(!home.own().join(folders::COPIED_NOTE).exists());
    assert!(!folders::holds_data(&home.shared()));
}

/// A copy that fails half way (here a symbolic link, which is refused) leaves nothing in the
/// shared folder, no temporary folder and no note, and the old folder unchanged.
#[cfg(unix)]
#[test]
fn a_failed_copy_changes_nothing() {
    let home = Home::new("fail").with_store();
    website_data(&home);
    std::os::unix::fs::symlink("/etc/hosts", home.own().join("zz-link")).unwrap();
    let before = snapshot(&home.own());
    assert!(settle(&home.0, STAMP, idle, never_asked, "n").is_err());
    assert_eq!(snapshot(&home.own()), before);
    assert!(!folders::holds_data(&home.shared()));
    assert!(!home.shared().parent().unwrap().join(COPYING).exists());
    assert!(!home.own().join(folders::COPIED_NOTE).exists());
    assert_eq!(folders::website_data_dir(&home.0), home.own());
}

/// The same failure after the person chose this edition's data puts the store edition's data
/// back where it was.
#[cfg(unix)]
#[test]
fn a_failed_copy_puts_the_store_data_back() {
    let home = Home::new("failweb").with_store();
    website_data(&home);
    std::os::unix::fs::symlink("/etc/hosts", home.own().join("zz-link")).unwrap();
    put(&home.shared(), "settings.json", "store");
    let shared_before = snapshot(&home.shared());
    assert!(settle(&home.0, STAMP, idle, || Choice::Website, "n").is_err());
    assert_eq!(snapshot(&home.shared()), shared_before);
}

/// A temporary folder left by a start that was stopped half way is replaced, not mixed in.
#[test]
fn a_leftover_temporary_copy_is_not_mixed_in() {
    let home = Home::new("leftover").with_store();
    website_data(&home);
    put(
        &home.shared().parent().unwrap().join(COPYING),
        "stale.json",
        "old",
    );
    assert_eq!(
        settle(&home.0, STAMP, idle, never_asked, "n").unwrap(),
        Outcome::Copied
    );
    assert!(!home.shared().join("stale.json").exists());
    assert_eq!(read(&home.shared().join("settings.json")), "web");
}

/// A lock, a stale socket and a note are not data: they are not copied.
#[test]
fn what_is_not_data_is_not_copied() {
    let home = Home::new("notdata");
    let src = home.0.join("src");
    let dst = home.0.join("dst");
    put(&src, folders::LOCK_FILE, "");
    put(&src, "settings.json", "s");
    copy_into(&src, &dst).unwrap();
    assert!(src.join(folders::LOCK_FILE).exists());
    assert!(!dst.join(folders::LOCK_FILE).exists());
    assert_eq!(read(&dst.join("settings.json")), "s");
}

/// The person is told whenever the shared folder is used from now on, and only then.
#[test]
fn the_person_is_told_exactly_when_the_folder_changes() {
    assert!(Outcome::Copied.switched());
    assert!(Outcome::KeptWebsite(PathBuf::new()).switched());
    assert!(Outcome::KeptStore.switched());
    for o in [Outcome::Nothing, Outcome::Later, Outcome::Busy] {
        assert!(!o.switched());
    }
}
