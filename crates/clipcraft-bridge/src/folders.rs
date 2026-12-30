//! Where ClipCraft keeps its data on macOS, now that two editions can be installed (#512).
//!
//! * The Mac App Store edition is sandboxed: its data folder is always inside its container,
//!   `~/Library/Containers/br.com.zairon.clipcraft/Data/Library/Application Support/ClipCraft`.
//! * The website edition used `~/Library/Application Support/ClipCraft`. It now uses the store
//!   edition's folder too, once that container exists (macOS makes it the first time the store
//!   edition runs; the website edition never makes it) and either its own old folder holds no
//!   data, or its data was copied over (the old folder then holds [`COPIED_NOTE`] and is kept
//!   as it was, so an older ClipCraft still opens it; AGENTS.md, #512). Both editions are signed
//!   by the same team, which macOS lets open each other's containers.
//!
//! The app copies the data over at start (`apps/clipcraft/src/shared_folder.rs`); this module
//! only names the folders and says which one holds data, so the app and `clipcraft-cli` find
//! the same folder. Only paths and directory listings: nothing here creates, moves or deletes.

use std::path::{Path, PathBuf};

/// The Mac App Store edition's bundle id, which names its container. Never change it.
pub const STORE_BUNDLE_ID: &str = "br.com.zairon.clipcraft";

/// The lock file a running copy holds in its data folder (`apps/clipcraft/src/instance.rs`).
pub const LOCK_FILE: &str = "clipcraft.lock";

/// The note left in the website edition's old folder once its data was copied to the shared
/// folder (or the person chose the store edition's data): from then on the website edition uses
/// the shared folder. Never rename it: it is what says the copy was made.
pub const COPIED_NOTE: &str = "ClipCraft copied.txt";

/// Names in a data folder that are not the person's data: a folder that holds only these is
/// empty for the rules here.
const NOT_DATA: &[&str] = &[
    LOCK_FILE,
    COPIED_NOTE,
    crate::endpoint::SOCKET_FILE,
    crate::endpoint::PIPE_FILE,
    ".DS_Store",
];

/// Is `name` an entry of a data folder that belongs to the person (and is to be copied)?
pub fn is_data(name: &std::ffi::OsStr) -> bool {
    !NOT_DATA.iter().any(|n| name == std::ffi::OsStr::new(n))
}

/// The website edition's own folder, from the home folder.
pub fn website_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/ClipCraft")
}

/// The store edition's container (what macOS makes; holds `Data/`).
pub fn store_container(home: &Path) -> PathBuf {
    home.join("Library/Containers").join(STORE_BUNDLE_ID)
}

/// The store edition's data folder, shared by both editions.
pub fn shared_dir(home: &Path) -> PathBuf {
    store_container(home).join("Data/Library/Application Support/ClipCraft")
}

/// Has the store edition run on this Mac, so that its container is there?
pub fn store_container_exists(home: &Path) -> bool {
    store_container(home).join("Data").is_dir()
}

/// Does `dir` hold any of the person's data? A folder that isn't there, can't be listed, or
/// holds only a lock, socket or note, does not.
pub fn holds_data(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| is_data(&e.file_name()))
    })
}

/// Was the website edition's data copied to the shared folder (its old folder holds the note)?
pub fn was_copied(home: &Path) -> bool {
    website_dir(home).join(COPIED_NOTE).is_file()
}

/// The website edition's data folder on macOS: the shared folder once the store edition's
/// container is there and the old folder's data was copied over (or there never was any);
/// otherwise the old folder, as before.
pub fn website_data_dir(home: &Path) -> PathBuf {
    let own = website_dir(home);
    if store_container_exists(home) && (was_copied(home) || !holds_data(&own)) {
        shared_dir(home)
    } else {
        own
    }
}

#[cfg(test)]
mod tests;
