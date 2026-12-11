//! The review hooks: `CLIPCRAFT_*` environment variables that choose what a check picture
//! (`--screenshot`) shows, listed in docs/dev/testing.md (#129).
//!
//! Every hook is read through [`var`] or [`is_set`], which answer nothing unless `main` opened
//! the gate for a `--screenshot` run. So a variable left in the environment can't change a
//! normal session: open another screen, force a language, or make the shortcut self-test
//! (`CLIPCRAFT_TEST_RECORD`) quit the app on the next key press.
//!
//! The only variables read in every run are the real options in [`OPTIONS`]. The test below
//! scans the source, so a new `CLIPCRAFT_*` read can't bypass the gate.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Real options, documented in docs/dev/testing.md and read directly in every run (the list the
/// test below checks against).
#[cfg(test)]
pub const OPTIONS: &[&str] = &[
    // Another data folder (tests and check pictures always point it at a fresh folder).
    "CLIPCRAFT_DATA_DIR",
    // A debug build opens the real data folder only with this set to 1 (guard.rs, #288).
    "CLIPCRAFT_ALLOW_REAL_DATA",
    // Prints the start's timing to stderr (startup.rs, #294); changes nothing.
    "CLIPCRAFT_STARTUP_TIMING",
];

/// Open only in a `--screenshot` run (set once by `main`).
static SCREENSHOT: AtomicBool = AtomicBool::new(false);

/// The clock of a `--screenshot` run, in Unix seconds (0: the real clock).
static NOW: AtomicU64 = AtomicU64::new(0);

/// The time a `--screenshot` run shows by default: 24 Nov 2026 20:37 UTC. With the clock
/// pinned, the sample data's "32 s ago", the temporary item's countdown and "Today 20:37" come
/// out the same in every run, so two pictures of the same screen can be compared byte for byte
/// (#131).
pub const PINNED_NOW: u64 = 1_795_552_620;

/// Called once by `main`: open the gate for a `--screenshot` run, and pin its clock
/// (`CLIPCRAFT_NOW`).
pub fn enable(screenshot: bool) {
    SCREENSHOT.store(screenshot, Ordering::Relaxed);
    let pin = if screenshot {
        pinned_clock(var("CLIPCRAFT_NOW").as_deref())
    } else {
        0
    };
    NOW.store(pin, Ordering::Relaxed);
}

/// The clock a `--screenshot` run uses for `CLIPCRAFT_NOW=value`: unset gives [`PINNED_NOW`],
/// Unix seconds give that time, `real` (or anything else) the real clock (0).
fn pinned_clock(value: Option<&str>) -> u64 {
    match value.map(str::trim) {
        None | Some("") => PINNED_NOW,
        Some(v) => v.parse().unwrap_or(0),
    }
}

/// The pinned time of a `--screenshot` run (`store::now_secs` answers it); None in every other
/// run, and in tests.
pub fn now() -> Option<u64> {
    match NOW.load(Ordering::Relaxed) {
        0 => None,
        t => Some(t),
    }
}

/// The value of hook `name` (None outside `--screenshot` runs, unset, or not UTF-8).
pub fn var(name: &str) -> Option<String> {
    if !SCREENSHOT.load(Ordering::Relaxed) {
        return None;
    }
    std::env::var(name).ok()
}

/// Is this a `--screenshot` run (the hooks are open)?
pub fn active() -> bool {
    SCREENSHOT.load(Ordering::Relaxed)
}

/// Is hook `name` set (to anything)? Always false outside `--screenshot` runs.
pub fn is_set(name: &str) -> bool {
    SCREENSHOT.load(Ordering::Relaxed) && std::env::var_os(name).is_some()
}

#[cfg(test)]
mod tests;
