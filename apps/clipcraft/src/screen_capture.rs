//! Screenshots saved as files into the history (#427). Off by default.
//!
//! macOS saves a screenshot as a file (Desktop, or the folder chosen in the Screenshot app) and
//! never puts it on the clipboard unless the person asks for that, so it never reached the
//! history. With Settings → Content types → "Add screenshots saved as files" on, ClipCraft
//! looks at that one folder, and adds each new screenshot as a picture item. The picture then
//! takes the same path as a copied one (`monitor::note_image_copy`): Exclusions and Pause apply,
//! it has thumbnails and the 30-second media eviction, text from pictures reads it when that is
//! on, and search finds it.
//!
//! What is watched, and when:
//! - Nothing while the switch is off, or on a system other than macOS ([`SUPPORTED`]): no folder
//!   is looked at, not even to see whether it exists ([`Tracker::poll`] never asks for it).
//! - When it is on, only the screenshot folder, only for files whose name looks like the
//!   system's screenshot naming ([`is_screenshot_name`]), and only those created after the switch
//!   was found on in this run of the app. Older files are never read, and a file already seen
//!   is not read again.
//! - The folder is looked at on the watcher's pass, at most every [`EVERY`]; its modification
//!   time says whether anything changed, so an idle folder costs one `stat`. No file-watcher
//!   crate is used.
//! - A file is read only to decode it as a PNG (the format the system saves by default) and is
//!   never changed, moved or deleted. Nothing leaves the computer.
//!
//! The pure parts (where the folder is, which names count, what is new) are here and tested with
//! temporary folders; the system's setting is read in [`location_preference`].

use crate::store::{AppRef, Store, hash_image};
use crate::sync::LockExt;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

// Unix only: the tests use Unix paths and file times, and screenshot files are watched only on
// macOS (#427); Windows CI read them differently.
#[cfg(test)]
#[cfg(unix)]
mod tests;

/// Whether this system's screenshot folder is watched at all. Only macOS for now: on the others
/// the setting is not shown, and a `settings.json` that has it on does nothing.
pub(crate) const SUPPORTED: bool = cfg!(target_os = "macos");

/// How often the folder is looked at.
pub(crate) const EVERY: Duration = Duration::from_secs(2);

/// A file changed less than this long ago may still be being written: it waits for the next look.
const SETTLE: Duration = Duration::from_millis(700);

/// The largest file read, in bytes. A bigger one is left alone.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The most pixels a screenshot may have (an 8K display is about 33 million).
const MAX_PIXELS: usize = 64_000_000;

/// Who a screenshot is said to come from: the system's screenshot tool, a fixed label (so an
/// exclusion for "Screenshot" works, and no other app is blamed for it).
pub(crate) fn source_app() -> AppRef {
    AppRef {
        name: "Screenshot".to_owned(),
        id: "com.apple.screencaptureui".to_owned(),
        path: "/System/Library/CoreServices/screencaptureui.app".to_owned(),
    }
}

/// Where the system saves screenshots: the folder the `location` preference of
/// `com.apple.screencapture` names (what `defaults read com.apple.screencapture location` shows,
/// `~` allowed), otherwise the Desktop. A preference that is empty or not an absolute path is
/// ignored.
pub(crate) fn resolve_location(preference: Option<&str>, home: &Path) -> PathBuf {
    let set = preference.map(str::trim).filter(|p| !p.is_empty());
    if let Some(p) = set {
        if p == "~" {
            return home.to_path_buf();
        }
        if let Some(rest) = p.strip_prefix("~/") {
            return home.join(rest);
        }
        if Path::new(p).is_absolute() {
            return PathBuf::from(p);
        }
    }
    home.join("Desktop")
}

/// The system's `location` preference, if one is set (macOS; None elsewhere). Read through
/// `NSUserDefaults`, with no program started.
#[cfg(target_os = "macos")]
pub(crate) fn location_preference() -> Option<String> {
    use objc2::AnyThread;
    use objc2_foundation::{NSString, NSUserDefaults};
    let domain = NSString::from_str("com.apple.screencapture");
    let defaults = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&domain))?;
    defaults
        .stringForKey(&NSString::from_str("location"))
        .map(|s| s.to_string())
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code, reason = "read on macOS only; nothing is watched elsewhere")]
pub(crate) fn location_preference() -> Option<String> {
    None
}

/// The folder to look at now.
#[cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition watches the folder the person picked (#475)"
    )
)]
pub(crate) fn current_folder() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_default();
    resolve_location(location_preference().as_deref(), &home)
}

/// Whether a file name is the system's screenshot naming: a name, a space, the date as
/// `YYYY-MM-DD`, a space, then (after whatever word the system's language puts there, "at",
/// "às", "um") the time as `H.MM.SS`, and a `.png` ending (any case). The name may end with
/// " (2)" and the like, which the system adds to a second shot in the same second. A hidden name
/// (a leading dot, which the system gives a file it is still writing) never counts.
pub(crate) fn is_screenshot_name(name: &str) -> bool {
    if name.starts_with('.') {
        return false;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if !ext.eq_ignore_ascii_case("png") {
        return false;
    }
    let b = stem.as_bytes();
    // The date needs a name before it and a space on both sides.
    let Some(d) = (1..b.len()).find(|&i| {
        b[i - 1] == b' ' && shape_at(b, i, b"dddd-dd-dd") && b.get(i + 10) == Some(&b' ')
    }) else {
        return false;
    };
    let after = &b[d + 11..];
    (0..after.len()).any(|i| shape_at(after, i, b"d.dd.dd") || shape_at(after, i, b"dd.dd.dd"))
}

/// Whether `b` has `shape` at `at`: `d` is a digit, any other byte stands for itself.
fn shape_at(b: &[u8], at: usize, shape: &[u8]) -> bool {
    b.get(at..at + shape.len()).is_some_and(|w| {
        w.iter().zip(shape).all(|(c, s)| {
            if *s == b'd' {
                c.is_ascii_digit()
            } else {
                c == s
            }
        })
    })
}

/// What is known about the screenshot folder between two looks.
#[derive(Default)]
pub(crate) struct Tracker {
    /// When the switch was found on: only files created after this are taken.
    since: Option<SystemTime>,
    /// The folder's path and modification time at the last full look.
    looked: Option<(PathBuf, SystemTime)>,
    /// The names already taken (or passed over), so no file is read twice.
    seen: HashSet<OsString>,
    /// A file was too fresh to read: look again without waiting for the folder to change.
    again: bool,
    /// When the folder was last asked about (the pace of [`EVERY`]).
    at: Option<Instant>,
}

impl Tracker {
    /// Whether it is time to look (at most every [`EVERY`]).
    pub(crate) fn due(&mut self, now: Instant) -> bool {
        if self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < EVERY)
        {
            return false;
        }
        self.at = Some(now);
        true
    }

    /// The new screenshots in the folder `folder()` names, as paths. With `enabled` false it
    /// forgets everything and returns at once, without calling `folder`: nothing is watched.
    /// The first call with it true marks the switch time (`now`); what existed before is never
    /// taken.
    pub(crate) fn poll(
        &mut self,
        enabled: bool,
        folder: impl FnOnce() -> PathBuf,
        now: SystemTime,
    ) -> Vec<PathBuf> {
        if !enabled {
            // The look's pace survives: it belongs to the clock, not to the switch.
            let at = self.at;
            *self = Tracker::default();
            self.at = at;
            return Vec::new();
        }
        let since = *self.since.get_or_insert(now);
        let dir = folder();
        let Ok(modified) = std::fs::metadata(&dir).and_then(|m| m.modified()) else {
            // A folder that is not there (yet): look again next time.
            self.looked = None;
            return Vec::new();
        };
        if !self.again
            && self
                .looked
                .as_ref()
                .is_some_and(|(p, m)| *p == dir && *m == modified)
        {
            return Vec::new();
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            self.looked = None;
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut fresh = false;
        for entry in entries.flatten() {
            let name = entry.file_name();
            if self.seen.contains(&name) || !name.to_str().is_some_and(is_screenshot_name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let born = meta.created().or_else(|_| meta.modified());
            if born.is_ok_and(|b| b <= since) {
                // An older file: never taken, and not looked at again.
                self.seen.insert(name);
                continue;
            }
            if meta
                .modified()
                .is_ok_and(|m| now.duration_since(m).is_ok_and(|age| age < SETTLE))
            {
                fresh = true;
                continue;
            }
            self.seen.insert(name);
            found.push(entry.path());
        }
        self.again = fresh;
        self.looked = Some((dir, modified));
        found
    }
}

/// Why a screenshot file was not taken.
#[derive(Debug, thiserror::Error)]
enum ReadError {
    #[error("the file could not be read: {0}")]
    Io(#[from] std::io::Error),
    #[error("the file is larger than {MAX_BYTES} bytes")]
    TooBig,
    #[error("the file is not a PNG picture: {0}")]
    Decode(#[from] image::ImageError),
    #[error("the picture has too many pixels")]
    TooManyPixels,
}

/// A screenshot as the store takes it: width, height, RGBA.
fn read_picture(path: &Path) -> Result<(usize, usize, Vec<u8>), ReadError> {
    if std::fs::metadata(path)?.len() > MAX_BYTES {
        return Err(ReadError::TooBig);
    }
    let bytes = std::fs::read(path)?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w.saturating_mul(h) > MAX_PIXELS {
        return Err(ReadError::TooManyPixels);
    }
    Ok((w, h, img.into_rgba8().into_raw()))
}

/// One look, from the watcher's pass: take the new screenshots of the folder `folder()` names
/// into the history. True when the history changed. `supported` is [`SUPPORTED`] (a parameter
/// so the tests run on every system).
pub(crate) fn poll_store(
    store: &Mutex<Store>,
    tracker: &mut Tracker,
    supported: bool,
    folder: impl FnOnce() -> PathBuf,
    now: SystemTime,
) -> bool {
    let enabled = {
        let s = store.lock_or_recover();
        supported && s.settings.watch_screenshots && s.settings.save_images
    };
    let mut changed = false;
    for path in tracker.poll(enabled, folder, now) {
        // Read with the store unlocked: a picture can be big.
        let (w, h, rgba) = match read_picture(&path) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("a screenshot was not added: {e}");
                continue;
            }
        };
        let hash = hash_image(w, h, &rgba);
        let img = arboard::ImageData {
            width: w,
            height: h,
            bytes: rgba.into(),
        };
        let mut s = store.lock_or_recover();
        // A file is not a copy: it must not change what the clipboard watcher takes for seen
        // (the picture on the clipboard would be read as new again), nor use up "Ignore next
        // copy".
        let (seen, ignore) = (s.last_seen, std::mem::take(&mut s.ignore_next));
        let paused = s.paused;
        let source = source_app();
        let marks = crate::platform::Marks::default();
        changed |=
            crate::monitor::note_image_copy(&mut s, img, hash, &marks, Some(&source), None, paused);
        (s.last_seen, s.ignore_next) = (seen, ignore);
    }
    changed
}
