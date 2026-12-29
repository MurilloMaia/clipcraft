//! The folders the person picks and ClipCraft keeps using after a restart: the backup folder
//! and the screenshot folder. The sandboxed Mac App Store edition (#475) can only reach them
//! again through a security-scoped bookmark, kept in the settings next to the folder's path.
//! The other editions need no bookmark and store none.

#[cfg(any(feature = "app-store", test))]
use crate::store::Settings;
#[cfg(any(feature = "app-store", test))]
use base64::Engine as _;
#[cfg(any(feature = "app-store", test))]
use base64::engine::general_purpose::STANDARD;
use std::path::Path;
#[cfg(any(feature = "app-store", test))]
use std::path::PathBuf;

/// The bookmark to keep for `folder`. Empty in the editions that need none, and when macOS
/// refuses one (the folder then has to be picked again after a restart).
pub(crate) fn bookmark(folder: &Path) -> String {
    #[cfg(feature = "app-store")]
    {
        crate::platform::folder_bookmark(folder)
            .map(|data| STANDARD.encode(data))
            .unwrap_or_default()
    }
    #[cfg(not(feature = "app-store"))]
    {
        let _ = folder;
        String::new()
    }
}

/// At startup: open the folders the bookmarks name. True when a path or a bookmark changed (a
/// folder that moved), so the settings have to be saved.
#[cfg(feature = "app-store")]
pub(crate) fn reopen(settings: &mut Settings) -> bool {
    reopen_with(settings, crate::platform::open_folder_bookmark, bookmark)
}

/// [`reopen`] with the system calls given: `open` returns where a bookmark's folder is now and
/// whether the bookmark is out of date; `make` makes a new one.
#[cfg(any(feature = "app-store", test))]
fn reopen_with(
    settings: &mut Settings,
    open: impl Fn(&[u8]) -> Option<(PathBuf, bool)>,
    make: impl Fn(&Path) -> String,
) -> bool {
    let backup = reopen_one(
        &mut settings.backup_folder,
        &mut settings.backup_folder_bookmark,
        &open,
        &make,
    );
    let screenshots = reopen_one(
        &mut settings.screenshot_folder,
        &mut settings.screenshot_folder_bookmark,
        &open,
        &make,
    );
    backup || screenshots
}

/// A folder that can't be opened (deleted, or on a disk that is not there) keeps its path and
/// bookmark: the next start tries again.
#[cfg(any(feature = "app-store", test))]
fn reopen_one(
    path: &mut String,
    mark: &mut String,
    open: &impl Fn(&[u8]) -> Option<(PathBuf, bool)>,
    make: &impl Fn(&Path) -> String,
) -> bool {
    let Ok(data) = STANDARD.decode(mark.as_bytes()) else {
        return false;
    };
    if data.is_empty() {
        return false;
    }
    let Some((found, stale)) = open(&data) else {
        return false;
    };
    let mut changed = false;
    if stale {
        let fresh = make(&found);
        if !fresh.is_empty() {
            *mark = fresh;
            changed = true;
        }
    }
    let found = found.to_string_lossy().into_owned();
    if found != *path {
        *path = found;
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests;
