/// Every seed and every saved crash input still goes through the target without a panic.
#[test]
fn the_fuzz_corpus_still_passes() {
    for (name, run) in [
        ("smart", super::smart as fn(&[u8])),
        ("rules", super::rules as fn(&[u8])),
        ("transform", super::transform as fn(&[u8])),
    ] {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fuzz/corpus/{name}"));
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        assert!(!files.is_empty(), "{name}: no seeds");
        for f in files {
            let data = std::fs::read(&f).unwrap();
            let ran = std::panic::catch_unwind(|| run(&data));
            assert!(ran.is_ok(), "{name}: {} fails", f.display());
        }
    }
}
