//! The website edition on macOS copies its data into the folder it shares with the Mac App
//! Store edition (#512, `clipcraft_bridge::folders`). It runs in `main`, before the data folder
//! is locked and loaded, only for the real folders (never with `CLIPCRAFT_DATA_DIR`, never in a
//! `--screenshot` run).
//!
//! The rule (AGENTS.md): a change that puts data files in another folder copies, never moves.
//! * The old folder is never changed, apart from the note that says the copy was made, so an
//!   older ClipCraft, or a second copy still installed, keeps opening the data it had. What it
//!   saves afterwards stays there: the copy is made once, never repeated or merged, and the
//!   person is told so.
//! * The copy is made into a temporary folder next to the shared one and put in place only when
//!   it is complete. If it fails (a full disk, a file that can't be read), the temporary copy is
//!   removed, nothing else has changed, and the website edition keeps its old folder.
//! * Both folders hold data: the person chooses which to use. The store edition's data, if not
//!   chosen, is kept in a dated folder inside the shared folder; "Ask me later" changes nothing.
//! * Either folder in use by a running copy: nothing happens until the next start.
//! * Keychain items are not touched: `secrets.json` names them, and both editions read them
//!   where they are.

use clipcraft_bridge::folders;
use std::io;
use std::path::{Path, PathBuf};

/// The folder (inside the shared one) that keeps the store edition's data when the person
/// chose the website edition's, followed by the date and time.
pub(crate) const STORE_ASIDE: &str = "From the App Store edition";

/// The temporary folder, next to the shared one, that a copy is made in.
pub(crate) const COPYING: &str = "ClipCraft.copying";

/// The person's answer when both editions have data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Use the website edition's data (this copy's).
    Website,
    /// Use the store edition's data.
    Store,
    /// Decide at the next start.
    Later,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Nothing to copy: the store edition never ran, the copy was already made, or the website
    /// edition has no data.
    Nothing,
    /// The website edition's data was copied into the shared folder, which had none.
    Copied,
    /// Both had data; the website edition's was copied, the store edition's is in this folder.
    KeptWebsite(PathBuf),
    /// Both had data; the store edition's is used, and nothing was copied.
    KeptStore,
    /// Both had data, and the person will decide at the next start.
    Later,
    /// A running copy holds one of the folders.
    Busy,
}

impl Outcome {
    /// Does the website edition use the shared folder from now on (so the person is told)?
    pub(crate) fn switched(&self) -> bool {
        matches!(self, Self::Copied | Self::KeptWebsite(_) | Self::KeptStore)
    }
}

/// Copy the website edition's data under `home` if it is time to. `stamp` dates the copy,
/// `serving` says whether a running ClipCraft (an older one has no lock) serves a folder, `ask`
/// is asked only when both editions have data, and `note` is written in the old folder once the
/// shared folder is to be used.
pub(crate) fn settle(
    home: &Path,
    stamp: &str,
    serving: impl Fn(&Path) -> bool,
    ask: impl FnOnce() -> Choice,
    note: &str,
) -> io::Result<Outcome> {
    let own = folders::website_dir(home);
    if !folders::store_container_exists(home)
        || folders::was_copied(home)
        || !folders::holds_data(&own)
    {
        return Ok(Outcome::Nothing);
    }
    // An older ClipCraft takes no lock, but it serves its control channel.
    if serving(&own) {
        return Ok(Outcome::Busy);
    }
    let shared = folders::shared_dir(home);
    // Held until the copy is done: no copy of either edition opens a folder half copied.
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
        copy_into(&own, &shared)?;
        if let Err(e) = leave_note(&own, note) {
            let _ = remove_copied(&own, &shared);
            return Err(e);
        }
        return Ok(Outcome::Copied);
    }
    match ask() {
        Choice::Later => Ok(Outcome::Later),
        Choice::Store => {
            leave_note(&own, note)?;
            Ok(Outcome::KeptStore)
        }
        Choice::Website => {
            let aside = shared.join(format!("{STORE_ASIDE} {stamp}"));
            move_entries(&shared, &aside)?;
            let copied = copy_into(&own, &shared).and_then(|()| {
                leave_note(&own, note).inspect_err(|_| {
                    let _ = remove_copied(&own, &shared);
                })
            });
            if let Err(e) = copied {
                // Put the store edition's data back as it was.
                move_entries(&aside, &shared)?;
                let _ = std::fs::remove_dir(&aside);
                return Err(e);
            }
            Ok(Outcome::KeptWebsite(aside))
        }
    }
}

/// The data entries of `dir` (not its lock, socket, note or `.DS_Store`).
fn data_names(dir: &Path) -> io::Result<Vec<std::ffi::OsString>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        if folders::is_data(&name) {
            names.push(name);
        }
    }
    Ok(names)
}

/// Copy every data entry of `src` into `dst`, which holds none of them yet. The copy is made in
/// [`COPYING`] next to `dst` and its entries go into `dst` only once it is complete; a copy that
/// fails is removed (it is only a copy: `src` is never changed) and nothing is left in `dst`.
pub(crate) fn copy_into(src: &Path, dst: &Path) -> io::Result<()> {
    let names = data_names(src)?;
    let parent = dst.parent().unwrap_or(dst);
    let temp = parent.join(COPYING);
    // A temporary copy left by a start that was stopped half way is only a copy.
    if std::fs::symlink_metadata(&temp).is_ok() {
        std::fs::remove_dir_all(&temp)?;
    }
    crate::private::dir(&temp)?;
    let made = names
        .iter()
        .try_for_each(|name| copy_tree(&src.join(name), &temp.join(name)));
    if let Err(e) = made {
        let _ = std::fs::remove_dir_all(&temp);
        return Err(e);
    }
    crate::private::dir(dst)?;
    let placed = move_entries(&temp, dst);
    if placed.is_err() {
        let _ = std::fs::remove_dir_all(&temp);
    } else {
        let _ = std::fs::remove_dir(&temp);
    }
    placed
}

/// Undo [`copy_into`] after a later step failed: remove from `dst` the entries copied from
/// `src`. Only names that are in `src` (the originals stay there) are removed.
fn remove_copied(src: &Path, dst: &Path) -> io::Result<()> {
    for name in data_names(src)? {
        let path = dst.join(&name);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&path)?,
            Ok(_) => std::fs::remove_file(&path)?,
            Err(_) => {}
        }
    }
    Ok(())
}

/// Copy a file or a folder with everything in it, keeping each one's permissions. A symbolic
/// link is refused: the data folder holds none, and following one could copy what is not
/// ClipCraft's.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is a symbolic link", from.display()),
        ));
    }
    if meta.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let name = entry?.file_name();
            copy_tree(&from.join(&name), &to.join(&name))?;
        }
        std::fs::set_permissions(to, meta.permissions())?;
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// Move every data entry of `src` into `dst` (made if needed; it may sit inside `src`, and is
/// then left out). Used only inside one folder: to keep the store edition's data aside, and to
/// put a finished copy in place. All or nothing: a name already in `dst`, or a move that fails,
/// puts back the entries moved so far and returns the error.
pub(crate) fn move_entries(src: &Path, dst: &Path) -> io::Result<()> {
    let inside = dst.parent() == Some(src);
    let names: Vec<_> = data_names(src)?
        .into_iter()
        .filter(|n| !(inside && Some(n.as_os_str()) == dst.file_name()))
        .collect();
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

/// The note in the old folder that says the shared folder is used from now on. Without it the
/// next start would copy again, so a note that can't be written fails the whole step.
fn leave_note(own: &Path, note: &str) -> io::Result<()> {
    std::fs::write(own.join(folders::COPIED_NOTE), format!("{note}\n"))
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
        "Since {}, ClipCraft uses the folder it shares with the Mac App Store edition: {}. This folder is kept as it was: an older ClipCraft still opens it, but this ClipCraft no longer does.",
        &[&stamp, &shared.display()],
    );
    match settle(&home, &stamp, serving, ask, &note) {
        Ok(outcome) => {
            if outcome != Outcome::Nothing {
                eprintln!("ClipCraft: the shared data folder: {outcome:?}");
            }
            if outcome.switched() {
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Info)
                    .set_title(t("ClipCraft now uses one folder for both editions"))
                    .set_description(t(
                        "ClipCraft now uses the folder it shares with the Mac App Store edition. Your earlier folder is kept as it was: an older ClipCraft still opens it, and what it saves there from now on stays there.",
                    ))
                    .set_buttons(rfd::MessageButtons::Ok)
                    .show();
            }
        }
        Err(e) => {
            eprintln!(
                "ClipCraft: the data could not be copied to {}: {e}",
                shared.display()
            );
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(t("ClipCraft couldn't copy its data"))
                .set_description(tf(
                    "ClipCraft couldn't copy its data to the folder it shares with the Mac App Store edition ({}). Nothing was changed, and it keeps using its own folder for now.",
                    &[&e],
                ))
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }
}

/// Does a running ClipCraft serve `dir` (its control socket answers)?
#[cfg(all(target_os = "macos", not(feature = "app-store")))]
fn serving(dir: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(clipcraft_bridge::endpoint::socket_path(dir)).is_ok()
}

/// Which data to use when both editions have some: a system dialog, as there is no window yet.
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
            "This Mac has ClipCraft data from the website edition and from the Mac App Store edition. From now on both editions use one folder. Which data do you want to use there? Nothing is deleted: the website edition's folder is kept as it was, and App Store data you don't choose is kept in a folder of its own.",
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
