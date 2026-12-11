/// Every seed of the corpus, and a few inputs that are never in one.
#[test]
fn the_seed_corpus_passes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/decode");
    let mut seeds = 0;
    for entry in std::fs::read_dir(&dir).expect("the seed corpus") {
        let bytes = std::fs::read(entry.expect("a seed").path()).expect("a readable seed");
        super::decode(&bytes);
        seeds += 1;
    }
    assert!(seeds >= 25, "{seeds} seeds");
    super::decode(b"");
    super::decode(&[0xff; 64]);
    super::decode(&vec![b'['; 5000]);
}
