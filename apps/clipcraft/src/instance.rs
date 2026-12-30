//! One ClipCraft per data folder (#512). Before the history, settings or vault are opened, the
//! app takes an exclusive lock on `clipcraft.lock` in its data folder. A second copy that finds
//! the lock held says so and quits without writing anything, so two copies never write
//! `history.db` and `settings.json` at the same time. The system frees the lock when the
//! process ends, so a copy that crashed or was killed never leaves the folder locked.
//!
//! The lock file holds nothing and is never read. A folder where locks don't work (some network
//! file systems) logs the error and starts as before, rather than refusing to start.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// The lock file's name in the data folder. Never rename it: copies of different versions must
/// find the same file.
pub(crate) const LOCK_FILE: &str = clipcraft_bridge::folders::LOCK_FILE;

/// The held lock: dropping it (or the process ending) frees the folder.
#[derive(Debug)]
pub(crate) struct InstanceLock {
    _file: File,
}

#[derive(Debug)]
pub(crate) enum LockError {
    /// Another running ClipCraft holds the folder.
    Held,
    /// The lock file could not be made or locked.
    Io(std::io::Error),
}

impl From<std::io::Error> for LockError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Take the lock on `dir` (made owner-only if it is new).
pub(crate) fn take(dir: &Path) -> Result<InstanceLock, LockError> {
    crate::private::dir(dir)?;
    let path = dir.join(LOCK_FILE);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    let _ = crate::private::file(&path);
    match file.try_lock() {
        Ok(()) => Ok(InstanceLock { _file: file }),
        Err(TryLockError::WouldBlock) => Err(LockError::Held),
        Err(TryLockError::Error(e)) => Err(LockError::Io(e)),
    }
}

/// What `main` does with the data folder before the window: `Some(lock)` to keep while the app
/// runs, `None` to start without one. Another copy holding the folder ends this process after
/// telling the person.
pub(crate) fn take_or_quit(dir: Option<&Path>) -> Option<InstanceLock> {
    let dir = dir?;
    match take(dir) {
        Ok(lock) => Some(lock),
        Err(LockError::Held) => {
            eprintln!(
                "ClipCraft: another copy is already open on {}",
                dir.display()
            );
            tell_already_open();
            std::process::exit(0);
        }
        Err(LockError::Io(e)) => {
            eprintln!(
                "ClipCraft: the data folder could not be locked ({e}); starting without the lock"
            );
            None
        }
    }
}

/// A system message box, since this copy has no window yet.
fn tell_already_open() {
    use crate::i18n::{set_language, system_language, t};
    set_language(system_language());
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title(t("ClipCraft is already open"))
        .set_description(t("Another copy of ClipCraft is already running with the same data. Use that one: it is in the menu bar or the notification area."))
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests;
