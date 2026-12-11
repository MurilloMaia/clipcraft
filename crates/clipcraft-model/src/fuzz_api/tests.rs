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
