use super::*;

/// A fresh home folder of this test's own, removed when it is dropped.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("clipcraft-folders-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// With no store container, the website edition keeps its own folder, data or not.
#[test]
fn without_the_store_edition_the_own_folder_stays() {
    let home = Home::new("no-store");
    assert_eq!(website_data_dir(&home.0), website_dir(&home.0));
    std::fs::create_dir_all(website_dir(&home.0)).unwrap();
    std::fs::write(website_dir(&home.0).join("settings.json"), "{}").unwrap();
    assert_eq!(website_data_dir(&home.0), website_dir(&home.0));
}

/// Once the store edition ran, a website edition with no data of its own uses the shared
/// folder; one whose old folder still holds data keeps it until the data was copied.
#[test]
fn the_shared_folder_only_once_the_own_one_is_empty() {
    let home = Home::new("store");
    std::fs::create_dir_all(store_container(&home.0).join("Data")).unwrap();
    assert_eq!(website_data_dir(&home.0), shared_dir(&home.0));
    let own = website_dir(&home.0);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("history.db"), "x").unwrap();
    assert_eq!(website_data_dir(&home.0), own);
    // Once copied, the old folder keeps its data and the note says the shared folder is used.
    std::fs::write(own.join(COPIED_NOTE), "").unwrap();
    assert!(was_copied(&home.0));
    assert_eq!(website_data_dir(&home.0), shared_dir(&home.0));
    // With no data left, a lock, a stale socket or a .DS_Store is not data either.
    std::fs::remove_file(own.join("history.db")).unwrap();
    std::fs::remove_file(own.join(COPIED_NOTE)).unwrap();
    for name in [LOCK_FILE, crate::endpoint::SOCKET_FILE, ".DS_Store"] {
        std::fs::write(own.join(name), "").unwrap();
    }
    assert_eq!(website_data_dir(&home.0), shared_dir(&home.0));
}

/// The website edition never takes a container folder it would have to make itself: an
/// empty `Containers/<id>` with no `Data` (not made by macOS) does not count.
#[test]
fn a_container_without_data_does_not_count() {
    let home = Home::new("half");
    std::fs::create_dir_all(store_container(&home.0)).unwrap();
    assert!(!store_container_exists(&home.0));
    assert_eq!(website_data_dir(&home.0), website_dir(&home.0));
}

/// Any other entry, a file or a folder, is data.
#[test]
fn anything_else_is_data() {
    let home = Home::new("data");
    let dir = home.0.join("d");
    assert!(!holds_data(&dir));
    std::fs::create_dir_all(dir.join("backups")).unwrap();
    assert!(holds_data(&dir));
}
