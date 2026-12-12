use super::*;
use crate::db::{HistoryDb, Scrub};
use crate::search::Query;
use crate::store::{ClipData, hash_text};
use clipcraft_model::SearchMode;
use std::path::Path;
use std::time::Instant;

fn fresh_db(name: &str) -> PathBuf {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join(format!("{name}-{}.db", std::process::id()));
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", p.display()));
    }
    p
}

fn text_clip(id: u64, text: &str) -> Clip {
    let mut c = crate::synthetic::history(1, 1).remove(0);
    c.id = id;
    c.pinned = false;
    c.hash = hash_text(text);
    c.data = ClipData::Text(text.into());
    c
}

/// The items a search of every item finds, as the app's text check does it.
fn by_scan(clips: &[Clip], needle: &str, mode: SearchMode) -> Vec<u64> {
    let q = Query::new(needle, mode);
    clips
        .iter()
        .filter(|c| c.text().is_some_and(|t| q.matches(t)))
        .map(|c| c.id)
        .collect()
}

/// What the index path gives: the candidates, each checked as a search always checks.
fn by_index(index: &TextIndex, clips: &[Clip], needle: &str) -> Option<Vec<u64>> {
    let ql = needle.trim().to_lowercase();
    let cands = index.candidates(clips, &ql)?;
    let q = Query::new(needle, SearchMode::Exact);
    Some(
        clips
            .iter()
            .filter(|c| cands.contains(&c.id) && c.text().is_some_and(|t| q.matches(t)))
            .map(|c| c.id)
            .collect(),
    )
}

fn saved(name: &str, clips: &[Clip]) -> (PathBuf, HistoryDb, TextIndex) {
    let path = fresh_db(name);
    let mut db = HistoryDb::open(&path).unwrap();
    db.sync(clips, 1_000_000).unwrap();
    let index = db.text_index();
    (path, db, index)
}

const NEEDLES: &[&str] = &[
    "the",
    "ing l",
    "  Meeting ",
    "NOTES",
    "xyz",
    "kotenmu",
    "ba",
    "https://",
    "example",
    "id=1",
    "let ",
    "ß",
    "ISTANBUL",
    "ΟΔΟΣ",
    "ΌΔΟΣ",
    "kelvin",
    "café",
    "naïve",
    "日本語",
    "a\"b",
    "100%",
    "it's",
    "(a|b)",
    "[",
    "*",
    "AND",
    "OR",
    "NOT",
    "near",
    "col:umn",
    "KAPİ",
    "api",
];

/// Searching through the index finds exactly what searching every item finds, for words,
/// phrases, other alphabets, capitals that fold in surprising ways, and characters FTS5 treats
/// as syntax.
#[test]
fn the_index_finds_what_a_scan_finds() {
    let mut clips = crate::synthetic::history(3000, 11);
    let odd = [
        "Meeting notes for Thursday",
        "Straße und STRASSE",
        "İstanbul and Istanbul, KAPİ, K (Kelvin) kelvin",
        "ΟΔΟΣ ὈΔΟΣ ΌΔΟΣ ὀδός",
        "Café, naïve, CAFÉ",
        "日本語のテキスト",
        "He said \"a\"b\" and it's 100% done (a|b) [x] * AND OR NOT NEAR col:umn",
        "a\nb\ttabs and ing list",
    ];
    for (i, t) in odd.iter().enumerate() {
        clips.push(text_clip(10_000 + i as u64, t));
    }
    let (_path, _db, index) = saved("index-equals-scan", &clips);
    let mut used = 0;
    for needle in NEEDLES {
        let want = by_scan(&clips, needle, SearchMode::Exact);
        match by_index(&index, &clips, needle) {
            Some(got) => {
                used += 1;
                let (mut got, mut want) = (got, want);
                got.sort_unstable();
                want.sort_unstable();
                assert_eq!(got, want, "{needle:?}");
            }
            None => assert!(
                needle.trim().chars().count() < MIN_CHARS,
                "{needle:?}: only a short search is left to the scan"
            ),
        }
    }
    assert!(used >= 20, "most of the searches used the index");
}

/// An item the index doesn't hold as it is now is still found: new, edited, or restored after
/// the save that dropped it.
#[test]
fn what_changed_since_the_save_is_still_found() {
    let mut clips = crate::synthetic::history(500, 4);
    let (_path, mut db, index) = saved("index-stale-items", &clips);
    let n = clips.len() as u64;
    // New, not saved yet.
    clips.insert(0, text_clip(n + 1, "freshly copied zorblax"));
    // Edited, not saved yet.
    let edited = clips[5].id;
    clips[5].data = ClipData::Text("edited into quuxify".into());
    clips[5].hash = hash_text("edited into quuxify");
    for needle in ["zorblax", "quuxify"] {
        let got = by_index(&index, &clips, needle).unwrap();
        assert_eq!(got.len(), 1, "{needle}: found before the save");
    }
    assert!(
        by_index(&index, &clips, "quuxify")
            .unwrap()
            .contains(&edited)
    );
    // The save lands: the same answers, now from the index.
    db.sync(&clips, 1_000_000).unwrap();
    for needle in ["zorblax", "quuxify"] {
        assert_eq!(
            by_index(&index, &clips, needle).unwrap().len(),
            1,
            "{needle}"
        );
    }
    // Deleted and saved, then put back (Undo) before the next save: found, not dropped.
    let gone = clips.remove(0);
    db.sync(&clips, 1_000_000).unwrap();
    assert!(by_index(&index, &clips, "zorblax").unwrap().is_empty());
    clips.insert(0, gone);
    assert_eq!(by_index(&index, &clips, "zorblax").unwrap().len(), 1);
}

/// The hits the History list keeps are what testing every item gives, in every mode, with or
/// without the index, and hidden items are never among them.
#[test]
fn kept_hits_equal_testing_every_item() {
    let mut clips = crate::synthetic::history(2500, 21);
    clips.push(text_clip(20_000, "Meeting notes, KAPİ and straße"));
    let mut hidden = text_clip(20_001, "meeting hidden notes");
    hidden.sensitive = Some(crate::store::Sensitive::Manual);
    clips.push(hidden);
    let (_path, _db, index) = saved("index-hits", &clips);
    for mode in [
        SearchMode::Exact,
        SearchMode::Fuzzy,
        SearchMode::Regex,
        SearchMode::Mixed,
    ] {
        for needle in [
            "meeting", "kotenmu", "mtng nts", "k.ten", "api", "zzqx", "(", "ten",
        ] {
            let want: HashSet<u64> = by_scan(&clips, needle, mode)
                .into_iter()
                .filter(|id| *id != 20_001)
                .collect();
            for with in [Some(&index), None] {
                let got = text_hits(with, &clips, &Query::new(needle, mode), mode);
                assert_eq!(got, want, "{mode:?} {needle:?} index={}", with.is_some());
            }
        }
    }
    let mut cache = HitsCache::default();
    assert!(cache.for_query("meeting", SearchMode::Exact).is_none());
    cache.refresh(Some(&index), &clips, 1, "meeting", SearchMode::Exact);
    assert!(cache.for_query("meeting", SearchMode::Exact).is_some());
    assert!(cache.for_query("meeting", SearchMode::Fuzzy).is_none());
    cache.refresh(Some(&index), &clips[..10], 1, "meeting", SearchMode::Exact);
    assert!(
        cache.for_query("meeting", SearchMode::Exact).is_none(),
        "a short history is tested item by item"
    );
}

#[test]
fn the_question_has_every_trigram_once() {
    assert_eq!(match_expr("ab"), None);
    assert_eq!(match_expr("abc").as_deref(), Some("\"abc\""));
    assert_eq!(
        match_expr("abca").as_deref(),
        Some("\"abc\" AND \"bca\""),
        "a trigram is asked once"
    );
    assert_eq!(
        match_expr("a\"b").as_deref(),
        Some("\"a\"\"b\""),
        "a quote is doubled"
    );
    let long = "abcdefghijklmnopqrstuvwxyz0123456789";
    assert_eq!(
        match_expr(long).unwrap().matches(" AND ").count(),
        MAX_TERMS - 1
    );
}

/// No index (or a short search text) means "can't say", never an empty answer.
#[test]
fn without_an_index_the_caller_reads_everything() {
    let clips = crate::synthetic::history(50, 2);
    let (path, db, index) = saved("index-none", &clips);
    assert!(index.candidates(&clips, "ab").is_none(), "two letters");
    assert!(index.candidates(&clips, "").is_none());
    assert!(index.candidates(&clips, "abc").is_some());
    drop(db);
    // A file that can't be opened by the second connection: no answer, no panic.
    let broken = TextIndex::new(
        path.with_extension("missing"),
        Arc::new(Mutex::new(Shared::new(true))),
    );
    assert!(broken.candidates(&clips, "abc").is_none());
    let off = TextIndex::new(path, Arc::new(Mutex::new(Shared::new(false))));
    assert!(off.candidates(&clips, "abc").is_none());
}

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

fn items() -> usize {
    std::env::var("CLIPCRAFT_BENCH_ITEMS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The benchmark of large histories (#234): `CLIPCRAFT_BENCH_ITEMS` (default 100,000)
/// synthetic items, timed. Run in release mode:
/// `cargo test --release -p clipcraft --bin clipcraft large_history_benchmark -- --ignored --nocapture`
#[test]
#[ignore = "a benchmark: run by hand in release mode (docs/dev/testing.md)"]
fn large_history_benchmark() {
    let n = items();
    let clips = crate::synthetic::history(n, 1);
    let bytes: usize = clips.iter().map(|c| c.text().map_or(0, str::len)).sum();
    eprintln!("items {n}, text {} MB", bytes / 1_000_000);

    let path = fresh_db("bench");
    let t = Instant::now();
    let mut db = HistoryDb::open(&path).unwrap();
    db.sync(&clips, n as u64 + 1).unwrap();
    eprintln!("first save of everything (rows and index): {:.0} ms", ms(t));
    let t = Instant::now();
    db.scrub(Scrub::Vacuum).unwrap();
    eprintln!("VACUUM and checkpoint: {:.0} ms", ms(t));
    eprintln!(
        "history.db {} MB ({} bytes, after VACUUM), of it the index {} MB",
        size(&path) / 1_000_000,
        size(&path),
        db.index_bytes() / 1_000_000
    );
    drop(db);

    let t = Instant::now();
    let mut db = HistoryDb::open(&path).unwrap();
    let open = ms(t);
    let t = Instant::now();
    let (loaded, _) = db.load().unwrap();
    eprintln!("open {open:.0} ms, load {n} items {:.0} ms", ms(t));
    assert_eq!(loaded.len(), n);
    let index = db.text_index();

    // A delete, then the scrub that merges the index so the deleted trigrams are gone.
    let mut kept = loaded.clone();
    kept.remove(n / 2);
    db.sync(&kept, n as u64 + 1).unwrap();
    let t = Instant::now();
    db.scrub(Scrub::Checkpoint).unwrap();
    eprintln!(
        "scrub after a delete (merge and checkpoint): {:.0} ms",
        ms(t)
    );
    let t = Instant::now();
    db.scrub(Scrub::Checkpoint).unwrap();
    eprintln!("scrub with nothing deleted: {:.0} ms", ms(t));
    db.sync(&loaded, n as u64 + 1).unwrap();

    for needle in ["banerul", "kotenmu solpra", "zzqx", "example", "ten"] {
        let t = Instant::now();
        let want = by_scan(&loaded, needle, SearchMode::Exact);
        let scan = ms(t);
        // The index opens its connection on the first question: ask once before timing.
        let _ = index.candidates(&loaded, &needle.to_lowercase());
        let t = Instant::now();
        let got = by_index(&index, &loaded, needle);
        let via = ms(t);
        match got {
            Some(got) => {
                assert_eq!(got.len(), want.len());
                eprintln!(
                    "Exact {needle:?}: {} hits; every item {scan:.1} ms, index {via:.1} ms",
                    want.len()
                );
            }
            None => eprintln!(
                "Exact {needle:?}: {} hits; index too broad, every item {scan:.1} ms",
                want.len()
            ),
        }
    }

    for mode in [
        SearchMode::Exact,
        SearchMode::Fuzzy,
        SearchMode::Regex,
        SearchMode::Mixed,
    ] {
        for needle in ["banerul", "kotenmu solpra", "zzqx", "example", "ten"] {
            let q = Query::new(needle, mode);
            let t = Instant::now();
            let one = by_scan(&loaded, needle, mode).len();
            let single = ms(t);
            let t = Instant::now();
            let all = text_hits(Some(&index), &loaded, &q, mode);
            let kept = ms(t);
            assert_eq!(all.len(), one);
            eprintln!(
                "{mode:?} {needle:?}: {one} hits; one thread {single:.0} ms, kept hits (index/threads) {kept:.0} ms"
            );
        }
    }

    // Making the index again from the rows (what a missing index costs once).
    drop(db);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE clips_fts;")
        .unwrap();
    let t = Instant::now();
    let mut db = HistoryDb::open(&path).unwrap();
    db.load().unwrap();
    eprintln!(
        "open and load with the index missing (made again): {:.0} ms",
        ms(t)
    );
    drop(db);
}
