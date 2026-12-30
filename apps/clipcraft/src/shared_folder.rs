//! The website edition on macOS moves its data into the folder it shares with the Mac App
//! Store edition (#512, `clipcraft_bridge::folders`). It runs in `main`, before the data folder
//! is locked and loaded, only for the real folders (never with `CLIPCRAFT_DATA_DIR`, never in a
//! `--screenshot` run).
//!
//! Nothing is ever deleted or replaced:
//! * Only the website edition's folder holds data: its entries move into the shared folder, and
//!   a note is left in the old folder.
//! * Both hold data: the person chooses which to keep. The other set moves into a dated folder
//!   inside the shared folder, from which it can still be imported. "Ask me later" changes
//!   nothing and asks again at the next start.
//! * A move that fails half way puts back what it had moved, and the app keeps its own folder.
//! * Either folder held by a running copy: nothing happens until the next start.

use clipcraft_bridge::folders;
use std::io;
use std::path::{Path, PathBuf};

/// The folder (inside the shared one) that keeps the website edition's data the person did not
/// choose, followed by the date and time.
pub(crate) const WEBSITE_ASIDE: &str = "From the website edition";
/// The same for the store edition's data.
pub(crate) const STORE_ASIDE: &str = "From the App Store edition";

/// The person's answer when both editions have data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Keep the website edition's data (this copy's).
    Website,
    /// Keep the store edition's data.
    Store,
    /// Decide at the next start.
    Later,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Nothing to move: the store edition never ran, or the data already moved.
    Nothing,
    /// The website edition's data moved into the shared folder, which had none.
    Moved,
    /// Both had data; the website edition's is kept, the store edition's is in this folder.
    KeptWebsite(PathBuf),
    /// Both had data; the store edition's is kept, the website edition's is in this folder.
    KeptStore(PathBuf),
    /// Both had data, and the person will decide at the next start.
    Later,
    /// A running copy holds one of the folders.
    Busy,
}

/// Move the website edition's data under `home` if it is time to. `stamp` dates a folder put
/// aside, `ask` is asked only when both editions have data, and `note` is written in the old
/// folder once its data has gone.
pub(crate) fn settle(
    home: &Path,
    stamp: &str,
    ask: impl FnOnce() -> Choice,
    note: &str,
) -> io::Result<Outcome> {
    let own = folders::website_dir(home);
    if !folders::store_container_exists(home) || !folders::holds_data(&own) {
        return Ok(Outcome::Nothing);
    }
    let shared = folders::shared_dir(home);
    // Held until the move is done: no copy of either edition opens a folder half moved.
    let _own_lock = match crate::instance::take(&own) {
        Ok(l) => l,
        Err(crate::instance::LockError::Held) => return Ok(Outcome::Busy),
        Err(crate::instance::LockError::Io(e)) => return Err(e),
    };
    let _shared_lock = match crate::instance::take(&shared) {
        Ok(l) => l,
        Err(crate::instance::LockError::Held) => return Ok(Outcome::Busy),
        Err(crate::instance::LockError::Io(e)) => return Err(e),
    };
    if !folders::holds_data(&shared) {
        move_entries(&own, &shared)?;
        leave_note(&own, note);
        return Ok(Outcome::Moved);
    }
    match ask() {
        Choice::Later => Ok(Outcome::Later),
        Choice::Store => {
            let aside = shared.join(format!("{WEBSITE_ASIDE} {stamp}"));
            move_entries(&own, &aside)?;
            leave_note(&own, note);
            Ok(Outcome::KeptStore(aside))
        }
        Choice::Website => {
            let aside = shared.join(format!("{STORE_ASIDE} {stamp}"));
            move_entries(&shared, &aside)?;
            if let Err(e) = move_entries(&own, &shared) {
                // Put the store edition's data back where it was.
                move_entries(&aside, &shared)?;
                let _ = std::fs::remove_dir(&aside);
                return Err(e);
            }
            leave_note(&own, note);
            Ok(Outcome::KeptWebsite(aside))
        }
    }
}

/// Move every data entry of `src` into `dst` (made if needed; it may sit inside `src`, and is
/// then left out). All or nothing: a name already in `dst`, or a move that fails, puts back the
/// entries moved so far and returns the error.
pub(crate) fn move_entries(src: &Path, dst: &Path) -> io::Result<()> {
    let inside = dst.parent() == Some(src);
    let mut names = Vec::new();
    for entry in std::fs::read_dir(src)? {
        let name = entry?.file_name();
        if !folders::is_data(&name) || (inside && Some(name.as_os_str()) == dst.file_name()) {
            continue;
        }
        names.push(name);
    }
    crate::private::dir(dst)?;
    let mut moved = Vec::new();
    for name in names {
        let to = dst.join(&name);
        let result = if std::fs::symlink_metadata(&to).is_ok() {
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} is already there", to.display()),
            ))
        } else {
            std::fs::rename(src.join(&name), &to)
        };
        if let Err(e) = result {
            for back in moved.iter().rev() {
                let _ = std::fs::rename(dst.join(back), src.join(back));
            }
            return Err(e);
        }
        moved.push(name);
    }
    Ok(())
}

/// A note in the old folder that says where the data went. Best effort: the move is done
/// whether or not it can be written.
fn leave_note(own: &Path, note: &str) {
    let _ = std::fs::write(own.join(folders::MOVED_NOTE), format!("{note}\n"));
}

/// What `main` runs on macOS (website edition) before it locks the data folder.
#[cfg(all(target_os = "macos", not(feature = "app-store")))]
pub(crate) fn run_at_start() {
    use crate::i18n::{set_language, system_language, t, tf};
    let Some(home) = dirs::home_dir() else {
        return;
    };
    set_language(system_language());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let stamp = clipcraft_model::dates::local_datetime(now).map_or_else(
        || now.to_string(),
        |d| d.strftime("%Y-%m-%d %H.%M.%S").to_string(),
    );
    let shared = folders::shared_dir(&home);
    let note = tf(
        "ClipCraft's data moved to the folder it shares with the Mac App Store edition: {}",
        &[&shared.display()],
    );
    match settle(&home, &stamp, ask, &note) {
        Ok(outcome) => {
            if outcome != Outcome::Nothing {
                eprintln!("ClipCraft: the shared data folder: {outcome:?}");
            }
        }
        Err(e) => {
            eprintln!(
                "ClipCraft: the data could not be moved to {}: {e}",
                shared.display()
            );
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(t("ClipCraft couldn't move its data"))
                .set_description(tf(
                    "ClipCraft couldn't move its data to the folder it shares with the Mac App Store edition ({}). Nothing was deleted, and it keeps using its own folder for now.",
                    &[&e],
                ))
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }
}

/// Which data to keep when both editions have some: a system dialog, as there is no window yet.
#[cfg(all(target_os = "macos", not(feature = "app-store")))]
fn ask() -> Choice {
    use crate::i18n::t;
    let website = t("This edition's data").to_string();
    let store = t("The App Store edition's data").to_string();
    let later = t("Ask me later").to_string();
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title(t("ClipCraft has data from two editions"))
        .set_description(t(
            "This Mac has ClipCraft data from the website edition and from the Mac App Store edition. From now on both editions use one folder. Which data do you want to keep? The other data is not deleted: it is put in a folder of its own inside the data folder.",
        ))
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            website.clone(),
            store.clone(),
            later,
        ))
        .show();
    match answer {
        rfd::MessageDialogResult::Custom(s) if s == website => Choice::Website,
        rfd::MessageDialogResult::Custom(s) if s == store => Choice::Store,
        _ => Choice::Later,
    }
}

#[cfg(test)]
mod tests;
