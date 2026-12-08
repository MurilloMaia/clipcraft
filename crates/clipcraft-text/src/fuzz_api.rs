//! The entry point of the `smart` fuzz target in `crates/clipcraft-text/fuzz/` (see `fuzz/README.md`
//! at the top of the repository): raw bytes in, and a check of what must hold for any input. A
//! panic here is a bug in a recogniser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/smart/`) through the same function, so a crash
//! input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::smart::number::{self, Separators};
use crate::smart::{Enabled, email, json, path, recognise, time};
use jiff::tz::TimeZone;

/// Any copied text, as the detail panel reads it for smart details (#226). Whatever is
/// recognised is one short line; what the details write reads back as the same thing.
pub fn smart(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    for hint in ['.', ','] {
        let d = recognise(&text, &TimeZone::UTC, hint, Enabled::ALL);
        if !d.is_empty() {
            let t = text.trim();
            assert!(t.len() <= 4096 && !t.contains('\n'), "{text:?}");
        }
        if let Some(m) = d.time {
            let back = time::parse(&m.iso_utc(), &TimeZone::UTC).expect("ISO reads back");
            assert_eq!(back.timestamp, m.timestamp);
        }
        if let Some(n) = d.number {
            assert!(
                n.plain
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '-' || c == '.'),
                "{n:?}"
            );
            for sep in [
                Separators::ENGLISH,
                Separators::DOT_GROUPS,
                Separators::SPACE_GROUPS,
            ] {
                let again =
                    number::parse(&n.grouped(sep), sep.decimal).expect("grouped reads back");
                assert_eq!(again.plain, n.plain);
            }
            for spelled in [n.hex(), n.binary(), n.octal()].into_iter().flatten() {
                let back = number::parse(&spelled, '.').expect("a prefixed integer reads back");
                assert_eq!(back.plain, n.plain);
            }
        }
        if let Some(e) = d.email {
            assert_eq!(e.address.matches('@').count(), 1, "{e:?}");
            assert_eq!(
                email::parse(&e.address).map(|x| x.address),
                Some(e.address.clone())
            );
            assert_eq!(format!("{}@{}", e.local(), e.domain()), e.address);
        }
        if let Some(p) = d.path {
            assert!(p.full.ends_with(&p.file_name), "{p:?}");
            assert!(
                !p.file_name.is_empty() && !p.file_name.contains(['/', '\\']),
                "{p:?}"
            );
            assert_eq!(path::parse(&p.full), Some(p.clone()));
        }
    }
    if let Some(min) = json::minify(&text) {
        assert!(min.len() < text.len());
        assert!(
            serde_json::from_str::<serde::de::IgnoredAny>(&min).is_ok(),
            "{min:?}"
        );
        assert_eq!(json::minify(&min), None);
    }
}

#[cfg(test)]
mod tests {
    /// Every seed and every saved crash input still goes through the target without a panic.
    #[test]
    fn the_fuzz_corpus_still_passes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/smart");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        assert!(!files.is_empty(), "smart: no seeds");
        for f in files {
            let data = std::fs::read(&f).unwrap();
            let run = std::panic::catch_unwind(|| super::smart(&data));
            assert!(run.is_ok(), "smart: {} fails", f.display());
        }
    }
}
