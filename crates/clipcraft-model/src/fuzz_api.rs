//! The entry point of the `settings_file` fuzz target in `crates/clipcraft-model/fuzz/` (see
//! `fuzz/README.md` at the top of the repository): raw bytes in, and a check of what must hold for
//! any input. A panic here is a bug in the reader of `settings.json`.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/settings_file/`) through the same function, so
//! a crash input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::Settings;

/// A `settings.json` from any past version (or a hand-edited one). What reads is saved the way
/// `Store` saves it, and that reads back as the same settings.
pub fn settings_file(data: &[u8]) {
    let Some(settings) = Settings::from_file(data) else {
        return;
    };
    let saved = serde_json::to_vec_pretty(&settings).expect("settings are written");
    let back = Settings::from_file(&saved).expect("saved settings read back");
    assert_eq!(
        serde_json::to_value(&back).expect("settings are written"),
        serde_json::to_value(&settings).expect("settings are written"),
        "saved settings read back the same"
    );
}

#[cfg(test)]
mod tests {
    /// Every seed and every saved crash input still goes through the target without a panic.
    #[test]
    fn the_fuzz_corpus_still_passes() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/settings_file");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        assert!(!files.is_empty(), "settings_file: no seeds");
        for f in files {
            let data = std::fs::read(&f).unwrap();
            let run = std::panic::catch_unwind(|| super::settings_file(&data));
            assert!(run.is_ok(), "settings_file: {} fails", f.display());
        }
    }
}
