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

/// The paths of a copy of files (#221), one to a line, from any text: what `files::clean`
/// keeps is a list every system's path rules accept, and splitting, naming and the paste payload
/// never panic, cut inside a character or lose a path.
pub fn file_paths(data: &[u8]) {
    use crate::files::{self, Paste};
    let text = String::from_utf8_lossy(data);
    let given: Vec<String> = text.split('\n').map(str::to_string).collect();
    let Some(list) = files::clean(given) else {
        return;
    };
    assert!(list.len() <= files::MAX_FILES && !list.is_empty());
    for (i, p) in list.iter().enumerate() {
        assert!(files::is_absolute(p) && !p.chars().any(char::is_control));
        assert!(!list[..i].contains(p), "a path is kept once");
        let (folder, name) = files::split(p);
        assert!(p.starts_with(folder) && p.contains(name));
        assert_eq!(files::name(p), name);
    }
    let _ = (files::title(&list), files::folder_line(&list));
    assert_eq!(
        files::clean(list.clone()),
        Some(list.clone()),
        "clean is stable"
    );
    match files::paste_payload(&list, |p| p.len() % 2 == 0) {
        Paste::Files { found, missing } => {
            assert_eq!(found.len() + missing, list.len());
            assert!(found.iter().all(|f| list.contains(f)));
        }
        Paste::Text(t) => assert_eq!(t, files::as_text(&list)),
    }
}

#[cfg(test)]
mod tests {
    /// Every seed and every saved crash input still goes through the targets without a panic.
    #[test]
    fn the_fuzz_corpus_still_passes() {
        corpus("settings_file", super::settings_file);
        corpus("file_paths", super::file_paths);
        corpus("history_row", super::history_row);
    }

    fn corpus(target: &str, run: fn(&[u8])) {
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
}
