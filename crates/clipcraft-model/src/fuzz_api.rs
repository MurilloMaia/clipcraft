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

/// A row of `history.db`, or an item in any other JSON file: any bytes. An item that reads is
/// written and read back as the same item, and its formatting is within the size caps whatever
/// the input said (a deflated value that unpacks to far more is refused before it is unpacked).
pub fn history_row(data: &[u8]) {
    let Ok(clip) = serde_json::from_slice::<crate::Clip>(data) else {
        return;
    };
    if let Some(r) = &clip.rich {
        for form in [&r.html, &r.rtf].into_iter().flatten() {
            assert!(
                form.len() <= crate::rich::MAX_FORM_BYTES,
                "a form over the size cap was read"
            );
        }
    }
    let written = serde_json::to_string(&clip).expect("an item is written");
    let back: crate::Clip = serde_json::from_str(&written).expect("a written item reads back");
    assert_eq!(back.rich, clip.rich, "the formatting reads back the same");
    assert_eq!(back.text(), clip.text());
}

#[cfg(test)]
mod tests {
    /// Every seed and every saved crash input still goes through its target without a panic.
    #[test]
    fn the_fuzz_corpus_still_passes() {
        for (name, target) in [
            ("settings_file", super::settings_file as fn(&[u8])),
            ("history_row", super::history_row),
        ] {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fuzz/corpus")
                .join(name);
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
                .map(|e| e.unwrap().path())
                .collect();
            files.sort();
            assert!(!files.is_empty(), "{name}: no seeds");
            for f in files {
                let data = std::fs::read(&f).unwrap();
                let run = std::panic::catch_unwind(|| target(&data));
                assert!(run.is_ok(), "{name}: {} fails", f.display());
            }
        }
    }
}
