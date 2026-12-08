//! The entry points of the fuzz targets in `crates/clipcraft-import/fuzz/` (see `fuzz/README.md`
//! at the top of the repository): raw bytes in, and a check of what must hold for any input. A
//! panic here is a bug in a reader.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpora (`fuzz/corpus/<target>/`) through the same functions, so a
//! crash input saved there stays fixed.
//!
//! These are the reading halves of the old targets. What happens after a file is read (merging it
//! into a store that already has items, the preview, the restore) needs the store and stays in
//! the app's fuzz crate (`merge_snippets`, `transfer_sources`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::imported::{Imported, imported_message};
use crate::snippets_file::parse_snippets;
use crate::sources::{ImportSource, MAX_TEXT_BYTES, Maccy, Parsed, PlainHost, SOURCES};

/// What a fuzz target runs on each input.
pub type Entry = fn(&[u8]);

/// The fuzz targets, by name (the file names in `fuzz_targets/`).
pub const TARGETS: &[(&str, Entry)] = &[
    ("import_snippets", import_snippets),
    ("import_sources", import_sources),
];

/// A snippets file someone picks (Edit Snippets → Import, or the welcome): ClipCraft's JSON
/// export, a ClipCraft backup, or Clipy's XML export. What reads has its folders in a tree that
/// holds together, snippet ids that are the file's own (numbered from 1) for a JSON file, and
/// pictures only for snippets that are there.
pub fn import_snippets(data: &[u8]) {
    // `read_snippets_file` reads the file as UTF-8 text; anything else is refused there.
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(file) = parse_snippets(text) else {
        return;
    };
    let ids: std::collections::HashSet<u64> = file
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|s| s.id))
        .collect();
    for id in file.pictures.keys() {
        assert!(ids.contains(id), "a picture of a snippet that is not there");
    }
    // The tree is put right on reading: doing it again changes nothing.
    let mut again = file.folders.clone();
    clipcraft_snippets::folder_tree::repair(&mut again);
    assert_eq!(
        serde_json::to_value(&again).expect("folders are written"),
        serde_json::to_value(&file.folders).expect("folders are written"),
        "a tree that was put right is right"
    );
    let _ = imported_message(&Imported::default(), None);
}

/// A file someone picks in Settings → Backup & import (#217): a backup, or what any source reads
/// (Clipy's XML, text, CSV, JSON, and Maccy's database). Whatever reads stays within the limits
/// of a source: no text longer than `MAX_TEXT_BYTES`, and no blank history text.
pub fn import_sources(data: &[u8]) {
    // What the one "Import from another app" button decides from the file's content.
    let d = crate::sources::detect("fuzz", data);
    if let crate::sources::Detected::Source(found) = d.found {
        assert!(
            d.also.iter().all(|a| a.id() != found.id()),
            "a source offered as its own alternative"
        );
    }
    if matches!(d.found, crate::sources::Detected::Backup) {
        assert!(
            std::str::from_utf8(data).is_ok_and(|t| crate::backup::parse_backup(t).is_ok()),
            "called a backup, but it does not read as one"
        );
    }
    let mut parsed = Vec::new();
    if let Ok(text) = std::str::from_utf8(data) {
        for s in SOURCES {
            if let Ok(p) = s.parse_text(text) {
                parsed.push(p);
            }
        }
        if let Ok(b) = crate::backup::parse_backup(text) {
            parsed.push(b.parsed);
        }
    } else if data.starts_with(b"SQLite format 3\0") {
        let dir = std::env::temp_dir().join(format!("clipcraft-fuzz-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Storage.sqlite");
        if std::fs::write(&file, data).is_ok()
            && let Ok(p) = Maccy.parse_file(&file, &PlainHost)
        {
            parsed.push(p);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    for p in parsed {
        check(&p);
    }
}

fn check(p: &Parsed) {
    for h in &p.history {
        assert!(h.text.len() <= MAX_TEXT_BYTES, "a text over the limit");
        // Copied files (#221) have no text; anything else must have one.
        assert!(
            h.files.is_some() || !h.text.trim().is_empty(),
            "a blank text"
        );
    }
    for f in &p.folders.folders {
        for s in &f.snippets {
            assert!(
                s.content.len() <= MAX_TEXT_BYTES,
                "a snippet over the limit"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every seed and every saved crash input still goes through its target without a panic.
    #[test]
    fn the_fuzz_corpora_still_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus");
        for (name, target) in TARGETS {
            let dir = root.join(name);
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
