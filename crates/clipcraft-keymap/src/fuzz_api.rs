//! The entry points of the `chord` and `keymap` fuzz targets in `crates/clipcraft-keymap/fuzz/`
//! (see `fuzz/README.md` at the top of the repository): raw bytes in, and a check of what must
//! hold for any input. A panic here is a bug in the parser or the reader.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/<target>/`) through the same functions, so a
//! crash input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::{Chord, Desktop, Key, Keymap, MAX_CHORDS, Os};
use clipcraft_model::keymap_file::{KeymapFile, lenient};

/// Any text, read as a shortcut (`Ctrl+Alt+K`, `CmdOrCtrl+Shift+Space`, what a hand-edited
/// `settings.json` holds). What reads is written back as the same chord, in the stored form and
/// as shown, and every form of it has text and no control character.
pub fn chord(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    for os in Os::ALL {
        let _ = Key::parse(&text);
        let Some(c) = Chord::parse(&text, os) else {
            continue;
        };
        assert_eq!(Chord::parse(&c.stored(), os), Some(c), "{text:?} {os:?}");
        let shown = c.compact(os);
        assert!(
            !shown.is_empty() && !shown.chars().any(char::is_control),
            "{shown:?}"
        );
        assert!(!c.caps(os).concat().is_empty());
        assert!(!c.parts(os).is_empty());
    }
}

/// Any bytes, read as the `keymap` field of `settings.json`, on each system. Whatever the file
/// says, the keymap builds; no action has more than the most keys; writing it back and reading it
/// again changes nothing (what the person changed stays, what could not be read is kept as it
/// was).
pub fn keymap(data: &[u8]) {
    let mut de = serde_json::Deserializer::from_slice(data);
    let file: KeymapFile = lenient(&mut de).unwrap_or_default();
    for os in Os::ALL {
        let km = Keymap::new(os, Desktop::Other, &file, &[]);
        for action in crate::ACTIONS {
            assert!(
                km.chords(action.id).len() <= MAX_CHORDS.max(action.defaults.len()),
                "{}",
                action.id
            );
            let _ = km.shown(action.id);
        }
        let written = km.to_file(&file);
        let again = Keymap::new(os, Desktop::Other, &written, &[]);
        for action in crate::ACTIONS {
            assert_eq!(
                km.chords(action.id),
                again.chords(action.id),
                "{}",
                action.id
            );
        }
        assert_eq!(km.to_file(&written), written, "{os:?}");
    }
}

#[cfg(test)]
mod tests {
    fn every_seed(target: &str, run: fn(&[u8])) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fuzz/corpus")
            .join(target);
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        assert!(!files.is_empty(), "{target}: no seeds");
        for f in files {
            let data = std::fs::read(&f).unwrap();
            let ran = std::panic::catch_unwind(|| run(&data));
            assert!(ran.is_ok(), "{target}: {} fails", f.display());
        }
    }

    /// Every seed and every saved crash input still goes through the targets without a panic.
    #[test]
    fn the_fuzz_corpus_still_passes() {
        every_seed("chord", super::chord);
        every_seed("keymap", super::keymap);
    }
}
