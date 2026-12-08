//! Snippets on disk: one JSON file per folder (#273). The format, the file names, the plan,
//! saving and the move from `snippets.json` are in `clipcraft_snippets::files` (read its
//! documentation for the rules); this module is what that crate asks the app for: private
//! folders and files, the write that survives a crash, setting an unreadable file aside, the
//! hash and the clock (`AppFiles`), and the four calls the rest of the app makes.
//!
//! The calls that change the data folder (`save`, `migrate`, `copy_pictures`) are only here, so
//! the practice-mode scan (`practice.rs`) lists them by name.

use crate::store::{now_secs, read_or_set_aside};
use clipcraft_model::Folder;
use clipcraft_snippets::files::Host;
use std::path::Path;

pub use clipcraft_snippets::files::{DIR, LEGACY, Loaded, MigrateError, Migrated, State, assemble};

/// What `clipcraft_snippets::files` asks of the app.
struct AppFiles;

impl Host for AppFiles {
    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        crate::private::dir(dir)
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        #[cfg(test)]
        if let Some(left) = tests::FAIL_AFTER.get() {
            if left == 0 {
                return Err(std::io::Error::other("disk full (test)"));
            }
            tests::FAIL_AFTER.set(Some(left - 1));
        }
        crate::save::write_atomic(path, bytes)
    }

    fn read_or_set_aside(
        &self,
        dir: &Path,
        name: &str,
        parse: &mut dyn FnMut(&[u8]) -> bool,
    ) -> std::io::Result<bool> {
        read_or_set_aside(dir, name, |b| parse(b).then_some(())).map(|read| read.is_some())
    }

    fn content_hash(&self, bytes: &[u8]) -> u64 {
        crate::save::content_hash(bytes)
    }

    fn now_secs(&self) -> u64 {
        now_secs()
    }
}

/// Read every folder file under `dir/snippets`. Ok(None): there is no such folder. Err: it is
/// there but can't be read at all.
pub fn load(dir: &Path) -> std::io::Result<Option<Loaded>> {
    clipcraft_snippets::files::load(dir, &AppFiles)
}

/// Bring the files in `root` in step with `folders` (see `clipcraft_snippets::files::save`).
/// Returns what couldn't be done as (file, why).
pub fn save(root: &Path, folders: &[Folder], state: &mut State) -> Vec<(String, std::io::Error)> {
    clipcraft_snippets::files::save(root, folders, state, &AppFiles)
}

/// Move `folders` (as loaded from `snippets.json`) to `dir/snippets` (see
/// `clipcraft_snippets::files::migrate`). Err: nothing was changed, and `snippets.json` is
/// still the file to use.
pub fn migrate(dir: &Path, folders: &[Folder]) -> Result<Migrated, MigrateError> {
    clipcraft_snippets::files::migrate(dir, folders, &AppFiles)
}

/// Pictures of snippets that got a new id (a copied file): copy `images/<old>.png`.
pub fn copy_pictures(dir: &Path, ids: &[(u64, u64)]) {
    clipcraft_snippets::files::copy_pictures(dir, ids);
}

#[cfg(test)]
mod tests;
