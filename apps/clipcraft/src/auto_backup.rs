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
mod tests {
    use super::*;
    use clipcraft_model::auto_backup::{AutoBackup, BackupEvery, MAX_KEEP};

    /// This install's mark in the tests.
    const ID: &str = "0a1b2c3d";

    fn dir(name: &str) -> PathBuf {
        let d = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("autobackup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(d: &Path, name: &str) {
        std::fs::write(d.join(name), "{}").unwrap();
    }

    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn only_automatic_backup_names_count() {
        for ok in [
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json",
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json",
        ] {
            assert!(auto_stem(ok, ID).is_some(), "{ok}");
        }
        for no in [
            "clipcraft-backup-2026-12-08-10-30.json",
            "clipcraft-before-restore-2026-12-08-10-30.json",
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json.part",
            "clipcraft-auto-.json",
            "clipcraft-auto-0a1b2c3d-.json",
            // Another computer's, in a shared backup folder, and names from before marks.
            "clipcraft-auto-ffff0000-2026-12-08-10-30.json",
            "clipcraft-auto-2026-12-08-10-30.json",
            // Case-insensitive file systems: a name in other letters is not one we wrote.
            "CLIPCRAFT-AUTO-0a1b2c3d-2026-12-08-10-30.json",
            "clipcraft-auto-0A1B2C3D-2026-12-08-10-30.json",
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.JSON",
            "clipcraft-auto-0a1b2c3d-2026-12-08 10-30.json",
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30 (copy).json",
            "clipcraft-auto-mine.json",
            "clipcraft-autox-2026.json",
            "my-clipcraft-auto-0a1b2c3d-2026-12-08.json",
            "notes.txt",
        ] {
            assert!(auto_stem(no, ID).is_none(), "{no}");
        }
    }

    #[test]
    fn rotation_removes_only_the_oldest_automatic_backups() {
        let d = dir("rotate");
        for day in 1..=7 {
            put(
                &d,
                &format!("clipcraft-auto-0a1b2c3d-2026-12-0{day}-09-00.json"),
            );
        }
        // Not ours: never removed, whatever the count.
        for other in [
            "clipcraft-backup-2026-11-01-09-00.json",
            "clipcraft-before-restore-2026-11-02-09-00.json",
            "notes.txt",
            "clipcraft-auto-0a1b2c3d-2026-12-01-09-00.json.part",
            "clipcraft-auto-mine.json",
        ] {
            put(&d, other);
        }
        std::fs::create_dir(d.join("clipcraft-auto-0a1b2c3d-2026-10-01-09-00.json")).unwrap();
        assert_eq!(rotate(&d, ID, 3, None).unwrap(), 4);
        let left = names(&d);
        for gone in 1..=4 {
            assert!(!left.contains(&format!(
                "clipcraft-auto-0a1b2c3d-2026-12-0{gone}-09-00.json"
            )));
        }
        for kept in 5..=7 {
            assert!(left.contains(&format!(
                "clipcraft-auto-0a1b2c3d-2026-12-0{kept}-09-00.json"
            )));
        }
        assert_eq!(left.len(), 3 + 5 + 1, "{left:?}");
        // Nothing to remove at or under the limit; and a limit of 0 still keeps one.
        assert_eq!(rotate(&d, ID, 3, None).unwrap(), 0);
        assert_eq!(rotate(&d, ID, 0, None).unwrap(), 2);
        assert!(names(&d).contains(&"clipcraft-auto-0a1b2c3d-2026-12-07-09-00.json".to_string()));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A `.part` file a backup left behind (ClipCraft quit while writing it) is removed by the
    /// next rotation once it is an hour old, if it is this install's; one being written now,
    /// another install's and any other file are left alone (adversarial review of 0.14.0).
    #[test]
    fn rotation_removes_this_installs_stale_part_files_only() {
        let d = dir("stale-part");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600);
        let stale = "clipcraft-auto-0a1b2c3d-2026-12-01-09-00.json.part";
        let fresh = "clipcraft-auto-0a1b2c3d-2026-12-02-09-00.json.part";
        let others = [
            "clipcraft-auto-ffff0000-2026-12-01-09-00.json.part",
            "clipcraft-backup-2026-12-01-09-00.json.part",
            "notes.json.part",
        ];
        for name in [stale, fresh].iter().chain(others.iter()) {
            put(&d, name);
        }
        for name in [stale].iter().chain(others.iter()) {
            std::fs::File::options()
                .write(true)
                .open(d.join(name))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        put(&d, "clipcraft-auto-0a1b2c3d-2026-12-03-09-00.json");
        assert_eq!(rotate(&d, ID, 3, None).unwrap(), 0, "no backup to remove");
        let left = names(&d);
        assert!(!left.contains(&stale.to_string()), "{left:?}");
        assert!(left.contains(&fresh.to_string()), "{left:?}");
        for o in others {
            assert!(left.contains(&o.to_string()), "{o}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_second_backup_in_the_same_minute_sorts_after_the_first() {
        let d = dir("same-minute");
        put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
        put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json");
        put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-29.json");
        rotate(&d, ID, 2, None).unwrap();
        assert_eq!(
            names(&d),
            [
                "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json",
                "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json"
            ]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_backup_just_written_is_never_removed() {
        let d = dir("protect");
        put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
        // A clock that was set back: the new one sorts first.
        put(&d, "clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json");
        let new = d.join("clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json");
        rotate(&d, ID, 1, Some(&new)).unwrap();
        assert_eq!(names(&d), ["clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_with_an_automatic_name_is_left_alone() {
        let d = dir("link");
        let outside = d.join("precious.txt");
        std::fs::write(&outside, "keep me").unwrap();
        let auto = d.join("auto");
        std::fs::create_dir(&auto).unwrap();
        std::os::unix::fs::symlink(
            &outside,
            auto.join("clipcraft-auto-0a1b2c3d-2020-01-01-00-00.json"),
        )
        .unwrap();
        put(&auto, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
        rotate(&auto, ID, 1, None).unwrap();
        assert!(outside.exists());
        assert!(
            auto.join("clipcraft-auto-0a1b2c3d-2020-01-01-00-00.json")
                .exists()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    fn store_in(d: &Path) -> Store {
        let mut s = Store::empty(None);
        s.settings.backup_folder = d.to_string_lossy().into_owned();
        s.add_text("alpha".into());
        s.add_text("beta".into());
        s.settings.auto_backup = AutoBackup {
            enabled: true,
            every: BackupEvery::Daily,
            keep: 2,
            ..Default::default()
        };
        s
    }

    /// Make the backups due at `times` with `s`, as the watcher would.
    fn run_at(s: &mut Store, times: impl IntoIterator<Item = u64>) {
        for now in times {
            let job = take_job(s, now).expect("due");
            let r = job.run(now);
            finish(s, now, r);
            assert!(s.auto_run.error.is_none(), "{:?}", s.auto_run.error);
        }
    }

    fn own(d: &Path, id: &str) -> Vec<String> {
        names(d)
            .into_iter()
            .filter(|n| auto_stem(n, id).is_some())
            .collect()
    }

    #[test]
    fn the_install_mark_is_made_once_and_kept() {
        let d = dir("mark");
        let mut s = store_in(&d);
        assert!(s.settings.auto_backup.id.is_empty());
        run_at(&mut s, [1_000_000]);
        let id = s.settings.auto_backup.id.clone();
        assert!(valid_id(&id), "{id}");
        run_at(&mut s, [1_000_000 + 86_400]);
        assert_eq!(s.settings.auto_backup.id, id);
        assert_eq!(own(&d.join("auto"), &id).len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #368: a data folder copied by hand to another place or computer carries the mark, and the
    /// two installs would remove each other's backups: the mark is made again there, and the
    /// copy's old backups are left alone. A mark from before the place was kept is adopted.
    #[test]
    fn a_copied_data_folder_gets_a_mark_of_its_own() {
        let d = dir("copied");
        let data = dir("copied-data");
        let mut s = store_in(&d);
        s.data_dir = Some(data.clone());
        s.settings.auto_backup.id = ID.into();
        // From 0.14.0 or earlier there is no place: the mark stays, and the place is noted.
        take_job_on(&mut s, 1_000_000, &|| "mac-one")
            .expect("due")
            .run(1_000_000)
            .ok();
        s.auto_run.running = false;
        assert_eq!(s.settings.auto_backup.id, ID);
        assert!(!s.settings.auto_backup.home.is_empty());
        // The same place and computer: the same mark.
        s.settings.auto_backup.last = 0;
        take_job_on(&mut s, 1_000_100, &|| "mac-one");
        s.auto_run.running = false;
        assert_eq!(s.settings.auto_backup.id, ID);
        // Another computer (the folder was copied there): a new mark.
        s.settings.auto_backup.last = 0;
        take_job_on(&mut s, 1_000_200, &|| "mac-two");
        s.auto_run.running = false;
        assert_ne!(s.settings.auto_backup.id, ID);
        assert!(valid_id(&s.settings.auto_backup.id));
        // Another place on the same computer too.
        let before = s.settings.auto_backup.id.clone();
        s.data_dir = Some(data.join("moved"));
        s.settings.auto_backup.last = 0;
        take_job_on(&mut s, 1_000_300, &|| "mac-two");
        assert_ne!(s.settings.auto_backup.id, before);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// #368: the hardware UUID is read from what `ioreg` prints; and when the computer can't be
    /// told, the mark is neither made again nor its place changed.
    #[test]
    fn the_computer_is_told_by_its_uuid_and_an_unknown_one_changes_nothing() {
        let out = "+-o J314sAP  <class IOPlatformExpertDevice>\n    {\n      \"IOPlatformSerialNumber\" = \"X\"\n      \"IOPlatformUUID\" = \"1234-ABCD\"\n    }\n";
        assert_eq!(platform_uuid(out).as_deref(), Some("1234-ABCD"));
        assert_eq!(platform_uuid("nothing here"), None);

        let d = dir("unknown-machine");
        let data = dir("unknown-machine-data");
        let mut s = store_in(&d);
        s.data_dir = Some(data.clone());
        s.settings.auto_backup.id = ID.into();
        s.settings.auto_backup.home = home_of(&data, "mac-one");
        let kept = s.settings.auto_backup.home.clone();
        take_job_on(&mut s, 1_000_000, &|| "");
        assert_eq!(s.settings.auto_backup.id, ID);
        assert_eq!(s.settings.auto_backup.home, kept);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// #385: a program that hangs cannot hold the caller past the deadline, and one that answers
    /// in time is read.
    #[cfg(unix)]
    #[test]
    fn a_slow_program_is_given_up_on_and_a_fast_one_is_read() {
        use std::time::{Duration, Instant};
        let mut slow = std::process::Command::new("/bin/sleep");
        slow.arg("30");
        let start = Instant::now();
        let got = stdout_within(slow, Duration::from_millis(200));
        assert_eq!(got, None);
        assert!(start.elapsed() < Duration::from_secs(10));

        let mut fast = std::process::Command::new("/bin/echo");
        fast.arg("hello");
        assert_eq!(
            stdout_within(fast, Duration::from_secs(30)).as_deref(),
            Some("hello\n")
        );

        let missing = std::process::Command::new("/nonexistent/clipcraft-test");
        assert_eq!(stdout_within(missing, Duration::from_secs(1)), None);
    }

    /// #368: the failure is kept as a kind, so the line follows the language in use.
    #[test]
    fn the_error_line_follows_the_language_it_is_shown_in() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let en = AutoError::NotSaved.message();
        crate::i18n::set_language(crate::i18n::Language::Portuguese);
        let pt = AutoError::NotSaved.message();
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_ne!(en, pt);
        assert_ne!(
            AutoError::NotSaved.message(),
            AutoError::OldNotRemoved.message()
        );
    }

    #[test]
    fn two_computers_sharing_a_backup_folder_keep_each_others_backups() {
        let d = dir("shared");
        let mut a = store_in(&d);
        let mut b = store_in(&d);
        b.settings.auto_backup.keep = 1;
        // Files from elsewhere that look automatic: never removed.
        std::fs::create_dir_all(d.join("auto")).unwrap();
        for other in [
            "clipcraft-auto-ffff0000-2020-01-01-00-00.json",
            "clipcraft-auto-2020-01-01-00-00.json",
        ] {
            put(&d.join("auto"), other);
        }
        let days = |from: u64| (from..from + 4).map(|i| 1_000_000 + i * 86_400);
        run_at(&mut a, days(0));
        run_at(&mut b, days(10));
        run_at(&mut a, days(20));
        let (ia, ib) = (
            a.settings.auto_backup.id.clone(),
            b.settings.auto_backup.id.clone(),
        );
        assert_ne!(ia, ib);
        let auto = d.join("auto");
        assert_eq!(own(&auto, &ia).len(), 2, "{:?}", names(&auto));
        assert_eq!(own(&auto, &ib).len(), 1, "{:?}", names(&auto));
        assert_eq!(names(&auto).len(), 2 + 1 + 2, "{:?}", names(&auto));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn an_auto_folder_that_links_to_a_shared_folder_loses_only_our_old_backups() {
        let d = dir("linked-auto");
        let shared = d.join("shared");
        std::fs::create_dir(&shared).unwrap();
        for other in [
            "notes.json",
            "clipcraft-backup-2020-01-01-00-00.json",
            "photo.png",
        ] {
            put(&shared, other);
        }
        let folder = d.join("backups");
        std::fs::create_dir(&folder).unwrap();
        std::os::unix::fs::symlink(&shared, folder.join(SUBFOLDER)).unwrap();
        let mut s = store_in(&folder);
        run_at(&mut s, (0..5).map(|i| 1_000_000 + i * 86_400));
        let id = s.settings.auto_backup.id.clone();
        assert_eq!(own(&shared, &id).len(), 2);
        assert_eq!(names(&shared).len(), 3 + 2, "{:?}", names(&shared));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lowering_the_count_from_the_most_to_one_keeps_the_newest_only() {
        let d = dir("lower");
        let mut s = store_in(&d);
        s.settings.auto_backup.keep = MAX_KEEP;
        run_at(&mut s, (0..6).map(|i| 1_000_000 + i * 86_400));
        let id = s.settings.auto_backup.id.clone();
        let auto = d.join("auto");
        assert_eq!(own(&auto, &id).len(), 6);
        put(&d, "clipcraft-backup-2020-01-01-00-00.json");
        s.settings.auto_backup.keep = 1;
        let last = 1_000_000 + 6 * 86_400;
        run_at(&mut s, [last]);
        let left = own(&auto, &id);
        assert_eq!(left.len(), 1, "{left:?}");
        let newest = crate::store::local_time(last).replace([' ', ':'], "-");
        assert!(left[0].contains(&newest), "{left:?} {newest}");
        assert!(d.join("clipcraft-backup-2020-01-01-00-00.json").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_backup_that_cannot_be_written_removes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("ro");
        let auto = d.join("auto");
        std::fs::create_dir(&auto).unwrap();
        for day in 1..=3 {
            put(
                &auto,
                &format!("clipcraft-auto-{ID}-2026-12-0{day}-09-00.json"),
            );
        }
        let mut s = store_in(&d);
        s.settings.auto_backup.id = ID.into();
        s.settings.auto_backup.keep = 1;
        std::fs::set_permissions(&auto, std::fs::Permissions::from_mode(0o555)).unwrap();
        let job = take_job(&mut s, 1_000_000).unwrap();
        let r = job.run(1_000_000);
        std::fs::set_permissions(&auto, std::fs::Permissions::from_mode(0o755)).unwrap();
        // (A test run as root can write anyway; then there is nothing to check.)
        if r.is_err() {
            finish(&mut s, 1_000_000, r);
            assert_eq!(names(&auto).len(), 3, "{:?}", names(&auto));
            assert!(s.auto_run.error.is_some());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_is_made_while_off_or_not_yet_due() {
        let d = dir("due");
        let mut s = store_in(&d);
        s.settings.auto_backup.enabled = false;
        assert!(take_job(&mut s, 1_000_000).is_none(), "off");
        s.settings.auto_backup.enabled = true;
        s.settings.auto_backup.last = 1_000_000;
        assert!(take_job(&mut s, 1_000_100).is_none(), "not a period yet");
        assert!(!d.join("auto").exists(), "nothing was written");
        let job = take_job(&mut s, 1_000_000 + 86_400).expect("due");
        assert!(s.auto_run.running);
        assert!(
            take_job(&mut s, 1_000_000 + 86_400).is_none(),
            "never two at once"
        );
        drop(job);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn on_sample_data_there_is_nowhere_to_write() {
        let mut s = Store::empty(None);
        s.settings.auto_backup.enabled = true;
        assert!(take_job(&mut s, 5).is_none() && !s.auto_run.running);
    }

    #[test]
    fn a_backup_with_parts_left_out_still_restores() {
        let d = dir("parts");
        let mut s = store_in(&d);
        s.settings.max_history = 321;
        s.settings.auto_backup.history = false;
        s.settings.auto_backup.snippets = false;
        let job = take_job(&mut s, 1_000_000).unwrap();
        let done = job.run(1_000_000).unwrap();
        finish(&mut s, 1_000_000, Ok(done));
        assert_eq!(s.settings.auto_backup.last, 1_000_000);
        let file = std::fs::read_dir(d.join("auto"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert!(
            file.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("clipcraft-auto-")
        );
        let text = std::fs::read_to_string(&file).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(v.get("history").is_none() && v.get("snippets").is_none());
        assert!(v.get("secret_names").is_none(), "no secrets of any kind");
        assert_eq!(v["settings"]["max_history"], 321);
        let b = backup::read_backup(&file).unwrap();
        assert!(!b.has_history && !b.has_snippets && b.settings.is_some());
        // Restoring it changes nothing but (on request) settings.
        let mut other = Store::empty(None);
        other.settings.backup_folder = d.to_string_lossy().into_owned();
        let plan = backup::plan_restore(&mut other, &b);
        assert!(plan.has_settings && plan.plan.history.total == 0);
        backup::restore(&mut other, b, true, 1_000_100).unwrap();
        assert_eq!(other.settings.max_history, 321);
        assert!(other.clips.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_full_backup_holds_the_history_and_rotation_keeps_the_count() {
        let d = dir("full");
        let mut s = store_in(&d);
        let mut made = Vec::new();
        for i in 0..4u64 {
            let now = 1_000_000 + i * 86_400;
            let job = take_job(&mut s, now).expect("due");
            let r = job.run(now);
            finish(&mut s, now, r);
            made.push(now);
        }
        assert_eq!(s.settings.auto_backup.last, made[3]);
        let left = names(&d.join("auto"));
        assert_eq!(left.len(), 2, "{left:?}");
        let b = backup::read_backup(&d.join("auto").join(&left[1])).unwrap();
        assert_eq!(b.parsed.history.len(), 2);
        assert!(b.has_history && b.has_snippets);
        assert!(s.auto_run.error.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_manual_backup_is_never_touched_or_overwritten() {
        let d = dir("manual");
        let mut s = store_in(&d);
        let manual = backup::back_up(&s, &d, 1_000_000).unwrap();
        let before = std::fs::read(&manual).unwrap();
        for i in 0..5u64 {
            let now = 1_000_000 + i * 86_400;
            let job = take_job(&mut s, now).unwrap();
            let r = job.run(now);
            finish(&mut s, now, r);
        }
        assert_eq!(std::fs::read(&manual).unwrap(), before);
        assert_eq!(names(&d.join("auto")).len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failure_is_kept_and_tried_again_later_without_moving_the_last_time() {
        let d = dir("fail");
        let blocker = d.join("file");
        std::fs::write(&blocker, "x").unwrap();
        let mut s = store_in(&d);
        s.settings.backup_folder = blocker.to_string_lossy().into_owned();
        s.settings.auto_backup.last = 5;
        let job = take_job(&mut s, 1_000_000).unwrap();
        let r = job.run(1_000_000);
        assert!(r.is_err());
        finish(&mut s, 1_000_000, r);
        assert!(!s.auto_run.running && s.auto_run.error.is_some());
        assert_eq!(s.settings.auto_backup.last, 5, "a failure is not a backup");
        assert!(take_job(&mut s, 1_000_000 + 60).is_none(), "not at once");
        assert!(take_job(&mut s, 1_000_000 + RETRY_SECS).is_some());
        // The next success clears it.
        s.settings.backup_folder = d.to_string_lossy().into_owned();
        s.auto_run.running = false;
        let job = take_job(&mut s, 1_000_000 + RETRY_SECS).unwrap();
        let r = job.run(1_000_000 + RETRY_SECS);
        finish(&mut s, 1_000_000 + RETRY_SECS, r);
        assert!(s.auto_run.error.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
