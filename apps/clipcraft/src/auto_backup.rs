//! Automatic backups (#328): off until the person turns them on in Settings → Backup & data.
//!
//! They are the manual backup (`backup::save_backup_text`: a `.part` file, read back, renamed,
//! never over an existing file), made on a schedule, with the parts the person ticked, into the
//! folder `auto` inside the backup folder. What this module adds:
//! * When: [`poll`] is called by the clipboard watcher on each pass (it starts with the app and
//!   wakes twice a second already, so there is no timer of its own). The decision is
//!   `AutoBackup::due`: once when it is turned on, then when a whole period has passed, once
//!   after a missed period. Pausing capture does not stop it: a backup is not a capture.
//! * Rotation: after a new backup is saved, the oldest *automatic* backups beyond the number to
//!   keep are removed. Only a plain file in the `auto` folder named
//!   `clipcraft-auto-<this install's mark>-<date>.json` is ever a candidate, so manual backups,
//!   the "before restore" copies, another computer's automatic backups (a synced backup folder)
//!   and anything else the person put in a folder are never touched, and the backup just written
//!   is never removed. A `.part` file of this install's left by a backup that never finished
//!   (ClipCraft quit while writing it) goes too, once it is an hour old.
//! * A failure is kept (and shown in Settings, once as a message), logged without any content,
//!   and tried again an hour later. The last time is only set by a backup that was saved.

use crate::backup::{self, BackupError};
use crate::i18n::t;
use crate::importer;
use crate::store::Store;
use crate::sync::LockExt;
use clipcraft_model::auto_backup::valid_id;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The start of an automatic backup's file name (then the install's mark, the local date,
/// `.json`).
pub const PREFIX: &str = "clipcraft-auto";
/// The folder, inside the backup folder.
pub const SUBFOLDER: &str = "auto";
/// After a failure, wait this long before trying again.
const RETRY_SECS: u64 = 3600;

/// What the app knows about the work in hand; not saved.
#[derive(Clone, Debug, Default)]
pub struct Run {
    /// A backup is being written.
    pub running: bool,
    /// The last attempt failed (what to tell the person); cleared by the next success. The kind,
    /// not its words, so Settings says it in the language in use when it is drawn (#368).
    pub error: Option<AutoError>,
    /// That error was shown as a message already.
    pub toasted: bool,
    /// Do not try before this time (after a failure).
    pub retry_at: u64,
}

/// What went wrong with an automatic backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoError {
    /// The backup could not be written.
    NotSaved,
    /// It was saved, but the older ones could not all be removed.
    OldNotRemoved,
}

impl AutoError {
    /// What to tell the person, in the language in use now.
    pub fn message(self) -> &'static str {
        match self {
            Self::NotSaved => t("The automatic backup couldn't be saved."),
            Self::OldNotRemoved => {
                t("The automatic backup was saved, but older ones couldn't be removed.")
            }
        }
    }
}

/// Where automatic backups go: `auto` inside the backup folder (None on sample data).
pub fn auto_dir(store: &Store, chosen: &str) -> Option<PathBuf> {
    backup::dir_for(store, chosen).map(|d| d.join(SUBFOLDER))
}

/// The file name prefix of this install's automatic backups.
fn prefix_for(id: &str) -> String {
    format!("{PREFIX}-{id}")
}

/// A new install mark: 8 lowercase hex digits from the system's random source (the clock and
/// the process if that fails: it only has to differ from another computer's).
fn new_id() -> String {
    let mut b = [0u8; 4];
    if getrandom::fill(&mut b).is_err() {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        b = (t ^ std::process::id().rotate_left(16)).to_le_bytes();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The part of an automatic backup's file name that sorts by date, or None when `name` is not
/// one of this install's (`id`): exactly `clipcraft-auto-<id>-` + digits and dashes + `.json`
/// (so not `.part`, not a copy renamed by hand, not a manual backup, not another install's).
fn auto_stem<'a>(name: &'a str, id: &str) -> Option<&'a str> {
    if !valid_id(id) {
        return None;
    }
    let stem = name.strip_suffix(".json")?;
    let rest = stem
        .strip_prefix(PREFIX)?
        .strip_prefix('-')?
        .strip_prefix(id)?
        .strip_prefix('-')?;
    let ok = !rest.is_empty()
        && rest.starts_with(|c: char| c.is_ascii_digit())
        && rest.chars().all(|c| c.is_ascii_digit() || c == '-');
    ok.then_some(stem)
}

/// A `.part` file older than this is what a backup left when ClipCraft quit or the computer
/// stopped while it was being written: rotation removes it. A backup writes its file in seconds.
const STALE_PART_SECS: u64 = 3600;

/// Remove the oldest of this install's (`id`) automatic backups in `dir` beyond `keep` (at
/// least 1). `protect` (the backup just written) is never removed and counts as kept. A `.part`
/// file of this install's (an automatic backup's name and `.part`) that is older than an hour
/// is removed too: one being written now is younger. Returns how many backups were removed, or
/// the first error (the others are still tried).
pub fn rotate(dir: &Path, id: &str, keep: usize, protect: Option<&Path>) -> std::io::Result<usize> {
    let keep = keep.max(1);
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    let mut stale: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        // A symlink or a folder is not ours, whatever it is called.
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(stem) = auto_stem(name, id) {
            found.push((stem.to_string(), entry.path()));
        } else if name
            .strip_suffix(".part")
            .is_some_and(|n| auto_stem(n, id).is_some())
            && entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() >= STALE_PART_SECS)
        {
            stale.push(entry.path());
        }
    }
    // The dates sort as text; the stem (without `.json`) puts "…-1030" before "…-1030-2".
    found.sort();
    let excess = found.len().saturating_sub(keep);
    let (mut removed, mut first_error) = (0, None);
    let mut to_go = excess;
    for (_, path) in &found {
        if to_go == 0 {
            break;
        }
        if protect.is_some_and(|p| p == path) {
            continue;
        }
        to_go -= 1;
        match std::fs::remove_file(path) {
            Ok(()) => removed += 1,
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    for path in &stale {
        if let Err(e) = std::fs::remove_file(path) {
            first_error.get_or_insert(e);
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(removed),
    }
}

/// What a backup to make needs, taken from the store so the file can be written without it.
pub struct Job {
    text: String,
    dir: PathBuf,
    id: String,
    keep: usize,
}

/// What came of a [`Job`].
pub struct Done {
    /// The backup is saved but the old ones couldn't all be removed.
    pub rotate_error: Option<std::io::Error>,
}

/// Something that tells this computer from another, as well as it can be told without a new
/// dependency: used only to notice that a data folder was copied to another computer (#368),
/// hashed with the folder's path, never shown or sent. A stable id where the system has one
/// (macOS: the hardware UUID; Linux: the machine id), not the host name, which macOS changes by
/// itself when another computer on the network has it. Empty when it can't be told: then the
/// mark is not checked against it (see [`take_job_on`]).
fn machine_name() -> String {
    #[cfg(target_os = "windows")]
    return std::env::var("COMPUTERNAME").unwrap_or_default();
    #[cfg(target_os = "linux")]
    return [
        "/etc/machine-id",
        "/var/lib/dbus/machine-id",
        "/proc/sys/kernel/hostname",
        "/etc/hostname",
    ]
    .iter()
    .filter_map(|p| std::fs::read_to_string(p).ok())
    .map(|s| s.trim().to_string())
    .find(|s| !s.is_empty())
    .unwrap_or_default();
    // A real program with an argument list (no shell), read once per run, on the clipboard
    // watcher's thread with the store unlocked (`poll`).
    #[cfg(target_os = "macos")]
    return {
        let mut cmd = std::process::Command::new("/usr/sbin/ioreg");
        cmd.args(["-rd1", "-c", "IOPlatformExpertDevice"]);
        stdout_within(cmd, IOREG_DEADLINE)
            .and_then(|out| platform_uuid(&out))
            .unwrap_or_default()
    };
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    String::new()
}

/// How long `ioreg` may take (#385): it normally answers in milliseconds, and the clipboard
/// watcher's thread waits for it.
#[cfg(target_os = "macos")]
const IOREG_DEADLINE: std::time::Duration = std::time::Duration::from_secs(2);

/// Runs `cmd` (a real program, no shell) and returns what it printed if it exited successfully
/// within `deadline`. A program that is still running then is killed and reaped, and the answer
/// is `None`, like one that fails or can't be started.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn stdout_within(mut cmd: std::process::Command, deadline: std::time::Duration) -> Option<String> {
    use std::io::Read as _;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    // The reader ends when the program closes its output, which killing it does too.
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = pipe.read_to_end(&mut out);
        let _ = tx.send(out);
    });
    match rx.recv_timeout(deadline) {
        Ok(out) => {
            let status = child.wait().ok()?;
            status
                .success()
                .then(|| String::from_utf8_lossy(&out).into_owned())
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// The `IOPlatformUUID` in what `ioreg -rd1 -c IOPlatformExpertDevice` prints.
#[cfg(any(target_os = "macos", test))]
fn platform_uuid(ioreg: &str) -> Option<String> {
    ioreg.lines().find_map(|l| {
        let (_, v) = l.split_once("\"IOPlatformUUID\"")?;
        let v = v.trim().strip_prefix('=')?.trim().trim_matches('"');
        (!v.is_empty() && v.len() <= 64).then(|| v.to_string())
    })
}

/// [`machine_name`], looked up once per run.
fn machine() -> &'static str {
    static MACHINE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MACHINE.get_or_init(machine_name).as_str()
}

/// The fingerprint of where this install's data is and on which computer.
fn home_of(data_dir: &Path, machine: &str) -> String {
    format!(
        "{:016x}",
        crate::store::hash_text(&format!("{}\n{machine}", data_dir.display()))
    )
}

/// If an automatic backup is due at `now`, take what it needs and mark it as running.
pub fn take_job(store: &mut Store, now: u64) -> Option<Job> {
    take_job_on(store, now, &machine)
}

/// [`take_job`] on the computer called `machine`.
fn take_job_on<'m>(store: &mut Store, now: u64, machine: &dyn Fn() -> &'m str) -> Option<Job> {
    let a = store.settings.auto_backup.clone();
    if store.auto_run.running || now < store.auto_run.retry_at || !a.due(now) {
        return None;
    }
    let dir = auto_dir(store, &store.settings.backup_folder)?;
    // This install's mark, made with its first automatic backup and kept in settings.json. It
    // is made again when the data folder is not where, or the computer is not the one, it was
    // made for: a folder copied by hand would otherwise share it, and the two installs would
    // remove each other's backups (#368). A mark from before 0.15.0 has no place yet: it is
    // adopted where it is.
    // When the computer can't be told, nothing is checked or noted: a lookup that fails now and
    // works later must not make a new mark (the old one's backups would never be rotated).
    let machine = machine();
    let home = store
        .data_dir
        .as_deref()
        .filter(|_| !machine.is_empty())
        .map(|d| home_of(d, machine))
        .unwrap_or_default();
    let (known, kept) = (
        valid_id(&store.settings.auto_backup.id),
        store.settings.auto_backup.home.clone(),
    );
    let moved = !kept.is_empty() && !home.is_empty() && kept != home;
    if !known || moved {
        store.settings.auto_backup.id = new_id();
        store.settings.auto_backup.home = home;
        store.touch();
    } else if kept != home && !home.is_empty() {
        store.settings.auto_backup.home = home;
        store.touch();
    }
    let id = store.settings.auto_backup.id.clone();
    // No secret names, and only the parts that are ticked.
    let text = importer::backup_json_parts(store, a.settings, a.snippets, a.history, false);
    store.auto_run.running = true;
    Some(Job {
        text,
        dir,
        id,
        keep: a.keep_clamped(),
    })
}

impl Job {
    /// Write the backup and rotate. Takes no lock.
    pub fn run(self, now: u64) -> Result<Done, BackupError> {
        let path = backup::save_backup_text(&self.text, &self.dir, &prefix_for(&self.id), now)?;
        // Only after the new one is saved and read back: a failed write removes nothing.
        let rotate_error = rotate(&self.dir, &self.id, self.keep, Some(&path)).err();
        Ok(Done { rotate_error })
    }
}

/// Record how a [`Job`] went: the time on success, the error (and a later retry) on failure.
pub fn finish(store: &mut Store, now: u64, result: Result<Done, BackupError>) {
    store.auto_run.running = false;
    match result {
        Ok(done) => {
            store.settings.auto_backup.last = now;
            store.touch();
            store.auto_run.retry_at = 0;
            match done.rotate_error {
                None => {
                    store.auto_run.error = None;
                    store.auto_run.toasted = false;
                }
                Some(e) => {
                    eprintln!("automatic backup: old backups could not be removed ({e})");
                    set_error(store, AutoError::OldNotRemoved);
                }
            }
        }
        Err(e) => {
            // Only the kind of failure, never a path or a text.
            eprintln!("automatic backup failed ({e})");
            store.auto_run.retry_at = now + RETRY_SECS;
            set_error(store, AutoError::NotSaved);
        }
    }
}

fn set_error(store: &mut Store, error: AutoError) {
    if store.auto_run.error != Some(error) {
        store.auto_run.toasted = false;
    }
    store.auto_run.error = Some(error);
}

/// Called by the clipboard watcher on each pass, with the store unlocked: make the backup when
/// one is due, on a thread of its own (a big history takes a moment to write).
pub fn poll(store: &Arc<Mutex<Store>>, ctx: &eframe::egui::Context) {
    let now = crate::store::now_secs();
    // The computer's id is looked up (once per run) here, with the store unlocked: it starts a
    // program on macOS, and the window's thread must never wait on it.
    let due = {
        let s = store.lock_or_recover();
        !s.auto_run.running && now >= s.auto_run.retry_at && s.settings.auto_backup.due(now)
    };
    if due {
        let _ = machine();
    }
    let job = {
        let mut s = store.lock_or_recover();
        take_job(&mut s, now)
    };
    let Some(job) = job else { return };
    let (store, ctx) = (store.clone(), ctx.clone());
    let spawned = std::thread::Builder::new()
        .name("auto-backup".into())
        .spawn({
            let (store, ctx) = (store.clone(), ctx.clone());
            move || {
                let now = crate::store::now_secs();
                let result = job.run(now);
                finish(&mut store.lock_or_recover(), now, result);
                ctx.request_repaint();
            }
        });
    if let Err(e) = spawned {
        let mut s = store.lock_or_recover();
        finish(&mut s, now, Err(BackupError::Write(e)));
        ctx.request_repaint();
    }
}

impl crate::app::ShelfApp {
    /// Say once, as a message, that an automatic backup failed (Settings keeps saying it).
    pub(crate) fn note_auto_backup_error(&mut self, ctx: &eframe::egui::Context) {
        let msg = {
            let store = self.real_store();
            let mut s = store.lock_or_recover();
            match s.auto_run.error {
                Some(e) if !s.auto_run.toasted => {
                    s.auto_run.toasted = true;
                    Some(e.message().to_string())
                }
                _ => None,
            }
        };
        if let Some(m) = msg {
            self.toasts.error(ctx, m, None);
        }
    }
}

#[cfg(test)]
mod tests;
