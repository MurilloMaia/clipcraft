//! The file window (#358): `snippets_export` and `snippets_import` with no path.
//!
//! The tool never chooses a place: ClipCraft shows the system's Save or Open window, the person
//! chooses, and this module writes or reads **that** file. What goes back to the tool is saved or
//! cancelled (`WindowAnswer`), never the path. The bridge carries no path from the tool either:
//! the commands are `snippets_export_ask` (a folder to export) and `snippets_import_ask` (plan or
//! add).
//!
//! * The window is shown on the window's thread, the way the manual export and import are (a
//!   system dialog the rest of the window waits for), through [`FilePicker`], so the tests use a
//!   picker of their own and no real window ever opens in a test.
//! * A file is written whole or not at all: a temporary file next to it, synced, renamed over the
//!   chosen name. Replacing a file is the person's own choice, in the system's Save window (which
//!   asks first); nothing in ClipCraft's data folder is written.
//! * A file is read as the other import reads it: a regular `.json` or `.xml` file of at most
//!   [`MAX_FILE_BYTES`], read from the handle that was opened, UTF-8.
//! * One window per tool at a time ([`Asks`]): a call while one is open is `busy`, and so is a
//!   call during a practice tour or while another dialog of ClipCraft is open (`control.rs`).

use super::files;
use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::files::{
    ExportParams, ImportParams, MAX_FILE_BYTES, MAX_NAME_CHARS, WindowAnswer,
};
use clipcraft_bridge::protocol::{ErrorBody, ErrorCode, Reply};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The system's file windows, as far as this module goes.
pub(crate) trait FilePicker {
    /// The Save window, with `suggested` as the name: the file the person chose, or None.
    fn save(&self, suggested: &str) -> Option<PathBuf>;
    /// The Open window, for a snippets file: the file the person chose, or None.
    fn open(&self) -> Option<PathBuf>;
}

/// rfd's native windows (the ones the manual export and import use).
#[cfg(not(test))]
struct SystemPicker;

#[cfg(not(test))]
impl FilePicker for SystemPicker {
    fn save(&self, suggested: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(suggested)
            .add_filter("ClipCraft snippets", &["json"])
            .save_file()
    }

    fn open(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Snippets", &["json", "xml"])
            .pick_file()
    }
}

#[cfg(test)]
thread_local! {
    /// The picker of the test on this thread. With none, the window "opens" and is cancelled, so
    /// a test that did not mean to ask for a window gets no file and hangs on no dialog.
    static FAKE: std::cell::RefCell<Option<Box<dyn FilePicker>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn use_picker(picker: impl FilePicker + 'static) {
    FAKE.with(|f| *f.borrow_mut() = Some(Box::new(picker)));
}

/// Run `f` with the picker of this run.
pub(crate) fn with_picker<R>(f: impl FnOnce(&dyn FilePicker) -> R) -> R {
    #[cfg(test)]
    {
        struct Cancels;
        impl FilePicker for Cancels {
            fn save(&self, _: &str) -> Option<PathBuf> {
                None
            }
            fn open(&self) -> Option<PathBuf> {
                None
            }
        }
        FAKE.with(|fake| match &*fake.borrow() {
            Some(p) => f(p.as_ref()),
            None => f(&Cancels),
        })
    }
    #[cfg(not(test))]
    {
        f(&SystemPicker)
    }
}

// ---------------------------------------------------------------------------- one at a time

/// Which tool's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    Export,
    Import,
}

/// A window open for one tool; the next call of that tool is `busy` until every clone is gone
/// (the call's thread and the request waiting for the window's thread).
#[derive(Debug)]
pub(crate) struct Slot(Arc<AtomicBool>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// How long a tool whose window the person cancelled waits before it may ask for another
/// (#368): each window blocks ClipCraft's window thread, and a tool that retries on "cancelled"
/// could keep the person out of Settings.
pub(crate) const CANCEL_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(30);

/// The two flags: one window per tool, and when each tool's last window was cancelled.
#[derive(Default)]
pub(crate) struct Asks {
    export: Arc<AtomicBool>,
    import: Arc<AtomicBool>,
    cancelled: Mutex<std::collections::HashMap<String, std::time::Instant>>,
}

impl Asks {
    /// `busy` while `tool` is within [`CANCEL_COOLDOWN`] of a cancelled window.
    pub(crate) fn check_cooldown(&self, tool: &str) -> Result<(), ErrorBody> {
        let at = self.cancelled.lock_or_recover().get(tool).copied();
        if at.is_some_and(|at| at.elapsed() < CANCEL_COOLDOWN) {
            return Err(busy(
                "The person cancelled the last file window of this tool. Wait about half a minute before asking again.",
            ));
        }
        Ok(())
    }

    /// The person cancelled `tool`'s window.
    pub(crate) fn note_cancel(&self, tool: &str) {
        let mut m = self.cancelled.lock_or_recover();
        m.retain(|_, at| at.elapsed() < CANCEL_COOLDOWN);
        m.insert(tool.to_string(), std::time::Instant::now());
    }

    /// The slot of `which`, if no window of that tool is open.
    pub(crate) fn take(&self, which: Which) -> Result<Arc<Slot>, ErrorBody> {
        let flag = match which {
            Which::Export => &self.export,
            Which::Import => &self.import,
        };
        if flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(busy(
                "A file window for this tool is open in ClipCraft already. Wait for the person to finish with it.",
            ));
        }
        Ok(Arc::new(Slot(Arc::clone(flag))))
    }
}

/// What travels with a request for a window: the slot it holds, and where the file the person
/// picked for an import is left for the connection's thread (the question comes next).
pub(crate) struct WindowAsk {
    pub(crate) _slot: Arc<Slot>,
    pub(crate) picked: Arc<Mutex<Option<ImportParams>>>,
}

pub(crate) fn busy(message: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::Busy, message)
}

fn failed(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorCode::Failed, message)
}

// ---------------------------------------------------------------------------- export

/// "clipcraft-snippets-2026-12-08.json".
pub(crate) fn suggested_name(now: u64) -> String {
    let day = crate::store::local_time(now);
    let day = day.split(' ').next().unwrap_or("export");
    format!("clipcraft-snippets-{day}.json")
}

/// Is `path` ClipCraft's own data folder, or in it? Nothing is written there for a tool.
fn in_data_folder(store: &Mutex<Store>, path: &Path) -> bool {
    let Some(data) = store.lock_or_recover().data_dir.clone() else {
        return false;
    };
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let parent = path.parent().map(real).unwrap_or_default();
    parent.starts_with(real(&data))
}

/// Write `bytes` to `path` whole or not at all: a new temporary file beside it, synced, renamed
/// over it. The temporary file is removed again on a failure.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.clipcraft-{}.part", std::process::id()));
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    let result = (|| {
        let mut f = open.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Make the export and write it where the person chose: `saved`, with the counts.
pub(crate) fn write_export(
    store: &Mutex<Store>,
    p: &ExportParams,
    path: &Path,
) -> Result<Reply, ErrorBody> {
    if in_data_folder(store, path) {
        return Err(failed(
            "The person chose ClipCraft's own data folder, which is never written for a tool. Nothing was saved.",
        ));
    }
    let Reply::Exported(exported) = files::export(store, p)? else {
        return Err(failed("the export could not be made"));
    };
    write_whole(path, exported.json.as_bytes()).map_err(|e| {
        failed(format!(
            "The file could not be written ({}). Nothing was saved.",
            e.kind()
        ))
    })?;
    Ok(Reply::FileWindow(WindowAnswer {
        saved: true,
        snippets: exported.snippets,
        folders: exported.folders,
        withheld: exported.withheld,
    }))
}

/// The Save window: the file the person chose, or None when they cancelled. Nothing is written
/// yet: the caller first makes sure the tool still waits ([`write_export`]).
pub(crate) fn pick_export(picker: &dyn FilePicker) -> Option<PathBuf> {
    picker.save(&suggested_name(now_secs()))
}

// ---------------------------------------------------------------------------- import

/// The file the person chose, read as an import reads one: a regular `.json` or `.xml` file of at
/// most [`MAX_FILE_BYTES`], from the handle that was opened, as text.
pub(crate) fn read_picked(path: &Path) -> Result<ImportParams, ErrorBody> {
    let bad = |m: &str| ErrorBody::new(ErrorCode::BadRequest, m.to_string());
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "json" && ext != "xml" {
        return Err(bad(
            "The person chose a file that is not a .json or .xml snippets file. Nothing was read.",
        ));
    }
    let file = std::fs::File::open(path)
        .map_err(|e| failed(format!("The file could not be opened ({}).", e.kind())))?;
    let meta = file
        .metadata()
        .map_err(|e| failed(format!("The file could not be read ({}).", e.kind())))?;
    if !meta.is_file() {
        return Err(bad("The person chose something that is not a file."));
    }
    if meta.len() > MAX_FILE_BYTES as u64 {
        return Err(ErrorBody::new(
            ErrorCode::TooLarge,
            format!(
                "The file is longer than {MAX_FILE_BYTES} bytes, which is the most a tool can use"
            ),
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| failed(format!("The file could not be read ({}).", e.kind())))?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ErrorBody::new(ErrorCode::TooLarge, "The file is too long"));
    }
    let text = String::from_utf8(bytes).map_err(|_| bad("The file is not text."))?;
    let name: String = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let params = ImportParams {
        name,
        text,
        dry_run: true,
    };
    params
        .check()
        .map_err(|e| bad(&format!("That file cannot be used: {e}.")))?;
    Ok(params)
}

/// The Open window: the file the person chose, read (its `dry_run` is for the caller to set), or
/// None when they cancelled.
pub(crate) fn pick_import(picker: &dyn FilePicker) -> Result<Option<ImportParams>, ErrorBody> {
    picker.open().map(|p| read_picked(&p)).transpose()
}
