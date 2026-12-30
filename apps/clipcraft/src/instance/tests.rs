use super::*;
use std::path::PathBuf;

/// A fresh folder of this test's own, removed when it is dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("clipcraft-instance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A second lock on the same folder is refused while the first is held, and allowed again
/// once it is dropped: two copies never open one folder, and a copy that ended never leaves
/// it locked.
#[test]
fn second_lock_is_refused_until_the_first_ends() {
    let dir = Scratch::new("second");
    let first = take(dir.path()).unwrap();
    assert!(matches!(take(dir.path()), Err(LockError::Held)));
    drop(first);
    assert!(take(dir.path()).is_ok());
}

/// Locks on different folders don't interfere (each test and each edition's own folder).
#[test]
fn different_folders_are_independent() {
    let a = Scratch::new("a");
    let b = Scratch::new("b");
    let _la = take(a.path()).unwrap();
    assert!(take(b.path()).is_ok());
}

/// The lock never changes what is in the folder: a lock file left by an earlier copy (with
/// any content) is reused, not truncated or replaced.
#[test]
fn an_existing_lock_file_is_kept() {
    let dir = Scratch::new("kept");
    std::fs::write(dir.path().join(LOCK_FILE), b"left").unwrap();
    let lock = take(dir.path()).unwrap();
    // (Windows locks are mandatory: read it once the lock is gone.)
    drop(lock);
    assert_eq!(std::fs::read(dir.path().join(LOCK_FILE)).unwrap(), b"left");
}

/// A folder that isn't there yet (a first start) is made.
#[test]
fn a_new_folder_is_made() {
    let dir = Scratch::new("new");
    let data = dir.path().join("ClipCraft");
    assert!(take(&data).is_ok());
    assert!(data.join(LOCK_FILE).is_file());
}
