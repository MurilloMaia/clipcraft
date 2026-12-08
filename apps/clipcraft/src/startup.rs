//! What the splash screen (#294, [`crate::splash`]) needs to know about the start: the time
//! since the process began, and whether this start is the relaunch after an in-app update.
//!
//! * [`start`] is the first call of `main`; [`elapsed_ms`] counts from it.
//! * `CLIPCRAFT_STARTUP_TIMING=1` prints a line to stderr at each step (the creation callback,
//!   the store loaded, the first frame), to measure a start by hand (docs/dev/testing.md,
//!   "Startup time"). Nothing is printed without it.
//! * The update relaunch is told by a marker file in the data folder, not an argument:
//!   the Windows installer starts ClipCraft by itself, with no way to add one, and macOS's
//!   `open` needs `--args`; one file works the same on all three systems. [`note_update_relaunch`]
//!   writes it just before the update quits ClipCraft; [`take_update_relaunch`] reads and removes
//!   it at the next start, and counts it only for [`UPDATE_MARKER_MAX_AGE_SECS`], so a marker
//!   left by an update that never relaunched cannot hide the splash on a later start by hand.

use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static T0: OnceLock<Instant> = OnceLock::new();
static AFTER_UPDATE: AtomicBool = AtomicBool::new(false);

/// The marker file in the data folder.
const UPDATE_MARKER: &str = "after-update";
/// A relaunch comes seconds after the marker; anything older is not one.
pub const UPDATE_MARKER_MAX_AGE_SECS: u64 = 120;

/// The first thing `main` does.
pub fn start() {
    let _ = T0.set(Instant::now());
}

/// Milliseconds since [`start`] (0 if it was never called).
pub fn elapsed_ms() -> u64 {
    T0.get().map_or(0, |t| {
        u64::try_from(t.elapsed().as_millis()).unwrap_or(u64::MAX)
    })
}

/// Print `label` with the time since [`start`], when `CLIPCRAFT_STARTUP_TIMING` is set.
pub fn mark(label: &str) {
    if std::env::var_os("CLIPCRAFT_STARTUP_TIMING").is_some() {
        let ms = T0.get().map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
        eprintln!("startup {ms:8.1} ms  {label}");
    }
}

/// [`mark`] for the first frame, once.
pub fn first_frame() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| mark("first frame"));
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Write the marker: ClipCraft is about to quit to be started again by its update. Best effort,
/// since a splash is the worst that can come of a failure.
pub fn note_update_relaunch(dir: &Path, now_secs: u64) -> std::io::Result<()> {
    std::fs::write(dir.join(UPDATE_MARKER), now_secs.to_string())
}

/// [`note_update_relaunch`] in the data folder and at the current time.
pub fn note_update_relaunch_now() {
    if let Some(dir) = crate::store::Store::default_dir()
        && let Err(e) = note_update_relaunch(&dir, unix_secs())
    {
        eprintln!("couldn't note the update relaunch: {e}");
    }
}

/// Is this start the relaunch after an update? Reads the marker and removes it, whatever it
/// says. Fresh means written at most [`UPDATE_MARKER_MAX_AGE_SECS`] ago.
pub fn take_update_relaunch(dir: &Path, now_secs: u64) -> bool {
    let path = dir.join(UPDATE_MARKER);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return false;
    };
    let _ = std::fs::remove_file(&path);
    text.trim()
        .parse::<u64>()
        .is_ok_and(|at| now_secs.saturating_sub(at) <= UPDATE_MARKER_MAX_AGE_SECS)
}

/// `main`: read (and remove) the marker once, in the data folder, for [`after_update`].
pub fn read_update_relaunch() {
    let after = crate::store::Store::default_dir()
        .is_some_and(|dir| take_update_relaunch(&dir, unix_secs()));
    AFTER_UPDATE.store(after, Ordering::Relaxed);
}

/// Did `main` find the update marker?
pub fn after_update() -> bool {
    AFTER_UPDATE.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("clipcraft-startup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The update leaves the marker; the next start reads it once and it is gone.
    #[test]
    fn the_update_marker_is_read_once() {
        let dir = temp_dir("once");
        assert!(!take_update_relaunch(&dir, 1000), "no marker, no relaunch");
        note_update_relaunch(&dir, 1000).unwrap();
        assert!(take_update_relaunch(&dir, 1000 + 5));
        assert!(!dir.join(UPDATE_MARKER).exists(), "it is removed");
        assert!(
            !take_update_relaunch(&dir, 1000 + 6),
            "and counts only once"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A marker from an update that never relaunched (the person quit instead) is not a
    /// relaunch later on, and still goes.
    #[test]
    fn an_old_or_unreadable_marker_is_not_a_relaunch_but_goes() {
        let dir = temp_dir("old");
        note_update_relaunch(&dir, 1000).unwrap();
        assert!(!take_update_relaunch(
            &dir,
            1000 + UPDATE_MARKER_MAX_AGE_SECS + 1
        ));
        assert!(!dir.join(UPDATE_MARKER).exists());
        std::fs::write(dir.join(UPDATE_MARKER), "not a number").unwrap();
        assert!(!take_update_relaunch(&dir, 1000));
        assert!(!dir.join(UPDATE_MARKER).exists());
        // Exactly at the limit still counts.
        note_update_relaunch(&dir, 1000).unwrap();
        assert!(take_update_relaunch(
            &dir,
            1000 + UPDATE_MARKER_MAX_AGE_SECS
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_clock_counts_from_start() {
        start();
        let a = elapsed_ms();
        assert!(elapsed_ms() >= a);
    }
}
