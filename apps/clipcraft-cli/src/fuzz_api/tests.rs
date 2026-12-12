/// Every seed of the corpus, and a few inputs that are never in one.
#[test]
fn the_seed_corpus_passes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/tool_args");
    let mut seeds = 0;
    for entry in std::fs::read_dir(&dir).expect("the seed corpus") {
        let bytes = std::fs::read(entry.expect("a seed").path()).expect("a readable seed");
        super::tool_args(&bytes);
        seeds += 1;
    }
    assert!(seeds >= 24, "{seeds} seeds");
    super::tool_args(b"");
    super::tool_args(b"\n");
    super::tool_args(&[0xff; 64]);
    super::tool_args(b"status\n[]");
    super::tool_args(format!("snippet_get\n{{\"id\":{}}}", u128::MAX).as_bytes());
    super::tool_args(format!("snippet_update\n{{\"id\":{}}}", u128::MAX).as_bytes());
    let huge = "\u{1F511}".repeat(60_000);
    super::tool_args(
        format!("snippet_create\n{{\"title\":\"t\",\"content\":\"{huge}\"}}").as_bytes(),
    );
}
