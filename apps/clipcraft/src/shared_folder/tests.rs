use super::*;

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

const STAMP: &str = "2026-12-30 12.00.00";

fn never_asked() -> Choice {
    panic!("asked although only one edition has data")
}

/// No store container: nothing moves, whatever the website edition holds.
#[test]
fn without_the_store_edition_nothing_moves() {
    let home = Home::new("none");
    put(&home.own(), "settings.json", "web");
    assert_eq!(
        settle(&home.0, STAMP, never_asked, "n").unwrap(),
        Outcome::Nothing
    );
    assert_eq!(read(&home.own().join("settings.json")), "web");
}

/// Only the website edition has data: it all moves into the shared folder (files and
/// folders), a note is left, and the folder rule then picks the shared folder.
#[test]
fn the_website_data_moves_into_an_empty_shared_folder() {
    let home = Home::new("move").with_store();
    put(&home.own(), "settings.json", "web");
    put(&home.own().join("backups"), "b.json", "backup");
    assert_eq!(
        settle(&home.0, STAMP, never_asked, "moved").unwrap(),
        Outcome::Moved
    );
    assert_eq!(read(&home.shared().join("settings.json")), "web");
    assert_eq!(read(&home.shared().join("backups/b.json")), "backup");
    assert!(!home.own().join("settings.json").exists());
    assert_eq!(read(&home.own().join(folders::MOVED_NOTE)), "moved\n");
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
    // A second start has nothing left to move.
    assert_eq!(
        settle(&home.0, STAMP, never_asked, "moved").unwrap(),
        Outcome::Nothing
    );
}

/// Both have data and the person keeps this edition's: the store edition's data is kept in a
/// dated folder inside the shared folder, not deleted.
#[test]
fn keeping_the_website_data_puts_the_store_data_aside() {
    let home = Home::new("web").with_store();
    put(&home.own(), "settings.json", "web");
    put(&home.shared(), "settings.json", "store");
    put(&home.shared(), "history.db", "store-db");
    let out = settle(&home.0, STAMP, || Choice::Website, "n").unwrap();
    let aside = home.shared().join(format!("{STORE_ASIDE} {STAMP}"));
    assert_eq!(out, Outcome::KeptWebsite(aside.clone()));
    assert_eq!(read(&home.shared().join("settings.json")), "web");
    assert!(!home.shared().join("history.db").exists());
    assert_eq!(read(&aside.join("settings.json")), "store");
    assert_eq!(read(&aside.join("history.db")), "store-db");
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
}

/// Both have data and the person keeps the store edition's: the website edition's data is kept
/// in a dated folder inside the shared folder, and the store edition's stays as it was.
#[test]
fn keeping_the_store_data_puts_the_website_data_aside() {
    let home = Home::new("store").with_store();
    put(&home.own(), "settings.json", "web");
    put(&home.shared(), "settings.json", "store");
    let out = settle(&home.0, STAMP, || Choice::Store, "n").unwrap();
    let aside = home.shared().join(format!("{WEBSITE_ASIDE} {STAMP}"));
    assert_eq!(out, Outcome::KeptStore(aside.clone()));
    assert_eq!(read(&home.shared().join("settings.json")), "store");
    assert_eq!(read(&aside.join("settings.json")), "web");
    assert_eq!(folders::website_data_dir(&home.0), home.shared());
}

/// "Ask me later" changes nothing: both folders keep their data and the website edition keeps
/// its own folder.
#[test]
fn later_changes_nothing() {
    let home = Home::new("later").with_store();
    put(&home.own(), "settings.json", "web");
    put(&home.shared(), "settings.json", "store");
    assert_eq!(
        settle(&home.0, STAMP, || Choice::Later, "n").unwrap(),
        Outcome::Later
    );
    assert_eq!(read(&home.own().join("settings.json")), "web");
    assert_eq!(read(&home.shared().join("settings.json")), "store");
    assert!(!home.own().join(folders::MOVED_NOTE).exists());
    assert_eq!(folders::website_data_dir(&home.0), home.own());
}

/// A running copy on either folder: nothing moves, and nobody is asked.
#[test]
fn a_running_copy_stops_the_move() {
    let home = Home::new("busy").with_store();
    put(&home.own(), "settings.json", "web");
    let lock = crate::instance::take(&home.shared()).unwrap();
    assert_eq!(
        settle(&home.0, STAMP, never_asked, "n").unwrap(),
        Outcome::Busy
    );
    assert_eq!(read(&home.own().join("settings.json")), "web");
    drop(lock);
    let lock = crate::instance::take(&home.own()).unwrap();
    assert_eq!(
        settle(&home.0, STAMP, never_asked, "n").unwrap(),
        Outcome::Busy
    );
    drop(lock);
}

/// A move that meets a name already there puts back what it moved: all or nothing.
#[test]
fn a_failed_move_puts_everything_back() {
    let home = Home::new("fail");
    let src = home.0.join("src");
    let dst = home.0.join("dst");
    put(&src, "a.json", "a");
    put(&src, "b.json", "b");
    put(&dst, "b.json", "already");
    assert!(move_entries(&src, &dst).is_err());
    assert_eq!(read(&src.join("a.json")), "a");
    assert_eq!(read(&src.join("b.json")), "b");
    assert_eq!(read(&dst.join("b.json")), "already");
    assert!(!dst.join("a.json").exists());
}

/// A lock, a stale socket and a note are not data: they stay where they are.
#[test]
fn what_is_not_data_stays() {
    let home = Home::new("notdata");
    let src = home.0.join("src");
    let dst = home.0.join("dst");
    put(&src, folders::LOCK_FILE, "");
    put(&src, "settings.json", "s");
    move_entries(&src, &dst).unwrap();
    assert!(src.join(folders::LOCK_FILE).exists());
    assert!(!dst.join(folders::LOCK_FILE).exists());
    assert!(dst.join("settings.json").exists());
}
