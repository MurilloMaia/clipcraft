//! Importing and exporting snippets: the file dialogs, what is said about the shortcuts a
//! file came with (the system dialog that asks, per system) and the export's file name.

use crate::app::ShelfApp;
use crate::i18n::t;
use crate::store::Folder;
use crate::sync::LockExt;
use crate::toast::ToastKind;

/// Write `folders` to `path` as ClipCraft's JSON export (read back by `importer`), each picture
/// snippet with its picture (#120). The store is locked only to build the file, not to write it.
pub(crate) fn export_to(
    path: &std::path::Path,
    store: &std::sync::Mutex<crate::store::Store>,
    folders: &[Folder],
) -> std::io::Result<()> {
    let bytes = crate::importer::export_json(&store.lock_or_recover(), folders)?;
    crate::private::write(path, bytes)
}

/// A file name for exporting `name` ("Replies.json"), without characters a file system refuses.
pub(super) fn export_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.');
    if clean.is_empty() {
        "snippets.json".into()
    } else {
        format!("{clean}.json")
    }
}

#[cfg(test)]
thread_local! {
    /// File dialogs Import… / Export… would have opened (tests only, where none ever opens).
    pub(crate) static FILE_DIALOGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Tests never open a real file dialog: they count the ask and get no file, so a broken guard
/// fails a test instead of hanging it on a dialog.
#[cfg(test)]
pub(crate) fn no_file_dialog_in_tests() -> bool {
    FILE_DIALOGS.with(|n| n.set(n.get() + 1));
    true
}

#[cfg(not(test))]
pub(crate) fn no_file_dialog_in_tests() -> bool {
    false
}

/// The question before an imported file's shortcuts are turned on, as the list of them a
/// system dialog shows. Up to `SHOWN` lines, then "and N more".
pub(super) fn turn_on_question(offered: &[crate::importer::OfferedShortcut]) -> String {
    const SHOWN: usize = 8;
    let mut lines: Vec<String> = offered
        .iter()
        .take(SHOWN)
        .map(|o| {
            format!(
                "{} — {}",
                crate::platform::pretty_hotkey(&o.hotkey),
                o.label
            )
        })
        .collect();
    if offered.len() > SHOWN {
        lines.push(crate::i18n::tf("and {} more", &[&(offered.len() - SHOWN)]));
    }
    format!(
        "{}\n\n{}",
        lines.join("\n"),
        t(
            "They will work in every app. Turn them on only if you trust where the file came from (your own backup, for example)."
        ),
    )
}

/// Ask, in a system dialog, whether to turn on the shortcuts an imported file came with.
/// Return / Enter, Esc and closing the dialog all keep them off; turning them on (restoring
/// one's own backup) is a single click.
#[cfg(not(test))]
pub(crate) fn ask_turn_on_shortcuts(offered: &[crate::importer::OfferedShortcut]) -> bool {
    let title = crate::i18n::tn(
        offered.len(),
        "Turn on the {} shortcut that came with this file?",
        "Turn on the {} shortcuts that came with this file?",
    );
    ask_default_no(
        &title,
        &turn_on_question(offered),
        t("Keep them off"),
        t("Turn them on"),
    )
}

/// A warning question whose default button is `no`; true only for a click on `yes`. rfd's
/// Yes/No makes Yes the default everywhere, so each system gets its own call.
#[cfg(all(not(test), target_os = "macos"))]
fn ask_default_no(title: &str, text: &str, no: &str, yes: &str) -> bool {
    // The first button is the default one (Return), and an alert without a "Cancel" button
    // ignores Esc.
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(no.into(), yes.into()))
        .show()
        == rfd::MessageDialogResult::Custom(yes.into())
}

/// Windows: the system's own Yes / No box (its labels are in the system's language), with No
/// as the default button.
#[cfg(all(not(test), target_os = "windows"))]
#[allow(unsafe_code, reason = "MessageBoxW (windows-sys)")]
fn ask_default_no(title: &str, text: &str, _no: &str, _yes: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    };
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(title));
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call; no owner
    // window is passed.
    let answer = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    };
    answer == IDYES
}

/// Linux: zenity, which rfd uses for its message boxes too, with "keep off" as the default
/// button. If zenity is missing the answer is no.
#[cfg(all(not(test), not(any(target_os = "macos", target_os = "windows"))))]
fn ask_default_no(title: &str, text: &str, no: &str, yes: &str) -> bool {
    std::process::Command::new("zenity")
        .args(["--no-markup", "--question", "--default-cancel", "--title"])
        .arg(title)
        .arg("--text")
        .arg(text)
        .arg("--ok-label")
        .arg(yes)
        .arg("--cancel-label")
        .arg(no)
        .status()
        .is_ok_and(|s| s.success())
}

/// Tests never open a dialog: the answer is no.
#[cfg(test)]
pub(crate) fn ask_turn_on_shortcuts(_: &[crate::importer::OfferedShortcut]) -> bool {
    false
}

impl ShelfApp {
    /// Import a ClipCraft .json or a Clipy .xml export. From a folder's pop-over (`into`) the
    /// snippets go into that folder; otherwise folders merge by name. Snippets already there are
    /// skipped, and the file's shortcuts wait for a yes (`import_from`).
    pub(crate) fn import_snippets(
        &mut self,
        into: Option<&Folder>,
    ) -> Option<(ToastKind, String, Option<String>)> {
        if self.practising() || self.tours.acting {
            return Some(crate::practice::blocked_toast());
        }
        if no_file_dialog_in_tests() {
            return None;
        }
        let path = rfd::FileDialog::new()
            .add_filter("Snippets", &["json", "xml"])
            .pick_file()?;
        // ClipCraft's own export, or Clipy's (Edit Snippets → Export).
        Some(
            match self.import_from(&path, into.map(|f| f.id), ask_turn_on_shortcuts) {
                Ok(r) => (
                    ToastKind::Success,
                    crate::importer::imported_message(&r, into.map(|f| f.name.as_str())),
                    None,
                ),
                Err(e) => (
                    ToastKind::Error,
                    t("Couldn't import that file.").to_string(),
                    Some(e.to_string()),
                ),
            },
        )
    }

    /// Read and merge a snippets file (every import goes through here: the Snippets screen and
    /// the welcome). The shortcuts that came with it are never set on their own: `ask` is shown
    /// the usable ones (a single question, so restoring one's own backup stays one click) and
    /// only a yes turns them on; the rest stay empty, and the message says so.
    pub(crate) fn import_from(
        &mut self,
        path: &std::path::Path,
        into: Option<u64>,
        ask: impl FnOnce(&[crate::importer::OfferedShortcut]) -> bool,
    ) -> Result<crate::importer::Imported, crate::importer::ImportError> {
        let found = crate::importer::read_snippets_file(path)?;
        let mut r = crate::importer::merge_folders(&mut self.store.lock_or_recover(), found, into);
        if !r.offered.is_empty() && ask(&r.offered) {
            r.turned_on =
                crate::importer::turn_on_shortcuts(&mut self.store.lock_or_recover(), &r.offered);
            self.apply_hotkeys();
        }
        Ok(r)
    }

    /// Export `folders` to a file the person chooses.
    pub(crate) fn export_snippets(
        &mut self,
        folders: &[Folder],
        file_name: &str,
    ) -> Option<(ToastKind, String, Option<String>)> {
        if self.practising() || self.tours.acting {
            return Some(crate::practice::blocked_toast());
        }
        if no_file_dialog_in_tests() {
            return None;
        }
        let path = rfd::FileDialog::new()
            .set_file_name(file_name)
            .save_file()?;
        let done = export_to(&path, &self.store, folders);
        Some(match done {
            Ok(()) => (ToastKind::Success, t("Snippets exported").to_string(), None),
            Err(e) => (
                ToastKind::Error,
                t("Couldn't export the snippets. Try another folder.").to_string(),
                Some(e.to_string()),
            ),
        })
    }
}
