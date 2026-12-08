//! The full-text index of the history (#234), as search uses it.
//!
//! `history.db` keeps a table `clips_fts` (SQLite FTS5, trigram tokenizer) over every saved text
//! item, lowercased the way search lowercases it ([`crate::db::fold`]). The table is contentless
//! (#324): it keeps the trigrams and no text, so a text is stored only in its row. `db.rs` makes
//! it, fills it from the save (`HistoryDb::sync`, not triggers), keeps it in step with the rows
//! and rebuilds it when it is missing or doesn't match. This module asks it: "which items might
//! contain these three letters or more?".
//!
//! **The index is a help, never the answer.** It gives *candidates*; the search then runs on each
//! candidate exactly as it always did, so the results are the ones a search of every item would
//! give. Everything that makes that safe is here:
//! - A candidate is an item whose folded text has every trigram of the search text (a superset
//!   of the items that contain it), so an item that matches is always a candidate.
//! - An item the index might not know as it is now (copied or edited since the last save, or
//!   saved by a save that failed) is a candidate too: `indexed` remembers the `hash` of the text
//!   each saved row holds, and an item with another hash, or none, is not trusted to the index.
//! - Anything that goes wrong (no index, a read error) means "no candidates known": the caller
//!   reads every item.
//!
//! Hidden and temporary items are never saved, so their text is never in the index.
//!
//! What the index holds is the `text` of text items, and only that (the plain text: a text item
//! that also keeps its formatting, #220, is indexed by its plain text, never by the HTML or RTF).
//! The words read from a picture (#227) are not in it: a search for them goes through the
//! History list's own check, which looks at that text line by line
//! ([`crate::ocr::matching_line`]), for any search and any history size. So are a copied file's
//! paths (#221) and a pin's title.

use crate::search::Query;
use crate::store::Clip;
use crate::sync::LockExt;
use clipcraft_model::SearchMode;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A search text needs this many characters to be looked up in the index (a trigram is three).
pub const MIN_CHARS: usize = 3;

/// How many distinct trigrams of the search text are asked of the index. More would only make
/// the question longer: every candidate is checked again anyway.
const MAX_TERMS: usize = 24;

/// More candidates than this and the index isn't worth it (a search for "the" finds most of the
/// history): reading every item is no slower, so it says it can't help.
const MAX_CANDIDATES: usize = 20_000;

/// What the index is known to hold, shared by the writer ([`crate::db::HistoryDb`], which
/// updates it with each commit) and the readers ([`TextIndex`]).
#[derive(Default)]
pub struct Shared {
    /// Item id → `Clip::hash` of the text written to its row, for every saved text item.
    pub indexed: HashMap<u64, u64>,
    /// The index exists and matches the rows (false: it couldn't be made).
    pub usable: bool,
}

impl Shared {
    pub fn new(usable: bool) -> Self {
        Self {
            indexed: HashMap::new(),
            usable,
        }
    }
}

/// A way to ask the index, with a read-only connection of its own (the writer's stays free).
pub struct TextIndex {
    path: PathBuf,
    shared: Arc<Mutex<Shared>>,
    reader: Mutex<Option<Connection>>,
}

impl TextIndex {
    pub fn new(path: PathBuf, shared: Arc<Mutex<Shared>>) -> Self {
        Self {
            path,
            shared,
            reader: Mutex::new(None),
        }
    }

    /// The ids of the text items among `clips` that may contain `needle` (already folded: the
    /// lowercase search text). None when the index can't say: no index, a search text under
    /// [`MIN_CHARS`], or any error. The ids are the index's candidates plus every text item it
    /// might not hold as it is now (see the module comment).
    pub fn candidates(&self, clips: &[Clip], needle: &str) -> Option<HashSet<u64>> {
        let expr = match_expr(needle)?;
        // Held to the end: the writer commits and updates `indexed` under this lock, so rows and
        // `indexed` can't change between the question and the comparison.
        let shared = self.shared.lock_or_recover();
        if !shared.usable {
            return None;
        }
        let mut reader = self.reader.lock_or_recover();
        if reader.is_none() {
            *reader = Connection::open_with_flags(
                &self.path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .ok();
        }
        let conn = reader.as_ref()?;
        let asked: rusqlite::Result<HashSet<u64>> = conn
            .prepare_cached("SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?1 LIMIT ?2")
            .and_then(|mut q| {
                q.query_map(rusqlite::params![&expr, MAX_CANDIDATES as i64 + 1], |r| {
                    r.get::<_, i64>(0).map(|id| id as u64)
                })?
                .collect()
            });
        let Ok(mut ids) = asked else {
            // Start over with a new connection next time.
            *reader = None;
            return None;
        };
        if ids.len() > MAX_CANDIDATES {
            return None;
        }
        for c in clips {
            if c.sensitive.is_none()
                && c.text().is_some()
                && shared.indexed.get(&c.id) != Some(&c.hash)
            {
                ids.insert(c.id);
            }
        }
        Some(ids)
    }
}

/// From this many items on, the History list works out which texts match a search once (when the
/// search or the history changes) instead of testing every item every frame.
pub const BIG_HISTORY: usize = 2_000;

/// Which text items matched a search, kept while the search and the history stay as they are.
#[derive(Default)]
pub struct HitsCache {
    /// (store version, search text as typed, mode) the hits were made for.
    key: Option<(u64, String, SearchMode)>,
    hits: Option<Arc<HashSet<u64>>>,
}

impl HitsCache {
    /// Make (or keep) the hits for `query` in `mode` among `clips` (the history at `version`).
    /// Nothing for a short history or an empty search: each item is tested as it is shown.
    pub fn refresh(
        &mut self,
        index: Option<&TextIndex>,
        clips: &[Clip],
        version: u64,
        query: &str,
        mode: SearchMode,
    ) {
        if query.is_empty() || clips.len() < BIG_HISTORY {
            self.key = None;
            self.hits = None;
            return;
        }
        let key = (version, query.to_string(), mode);
        if self.key.as_ref() != Some(&key) {
            self.hits = Some(Arc::new(text_hits(
                index,
                clips,
                &Query::new(query, mode),
                mode,
            )));
            self.key = Some(key);
        }
    }

    /// The kept hits, if they are for exactly this search.
    pub fn for_query(&self, query: &str, mode: SearchMode) -> Option<&HashSet<u64>> {
        match &self.key {
            Some((_, q, m)) if q == query && *m == mode => self.hits.as_deref(),
            _ => None,
        }
    }
}

/// The ids of the visible text items (not hidden) whose text matches `query`: what testing each
/// one with [`Query::matches`] gives. Exact search asks the index first; everything else, and an
/// index that can't answer, tests every item, on as many threads as the machine has.
pub fn text_hits(
    index: Option<&TextIndex>,
    clips: &[Clip],
    query: &Query,
    mode: SearchMode,
) -> HashSet<u64> {
    let test =
        |c: &Clip| -> bool { c.sensitive.is_none() && c.text().is_some_and(|t| query.matches(t)) };
    if mode == SearchMode::Exact
        && let Some(cands) =
            index.and_then(|i| i.candidates(clips, &query.raw().trim().to_lowercase()))
    {
        return clips
            .iter()
            .filter(|c| cands.contains(&c.id) && test(c))
            .map(|c| c.id)
            .collect();
    }
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8);
    let size = clips.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let jobs: Vec<_> = clips
            .chunks(size)
            .map(|part| {
                let test = &test;
                s.spawn(move || {
                    part.iter()
                        .filter(|c| test(c))
                        .map(|c| c.id)
                        .collect::<Vec<u64>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|j| j.join().unwrap_or_default())
            .collect()
    })
}

/// The FTS5 query for items whose folded text contains `needle`: every distinct trigram of it,
/// each as a quoted string, joined with AND. None under [`MIN_CHARS`] characters.
pub(crate) fn match_expr(needle: &str) -> Option<String> {
    let chars: Vec<char> = needle.chars().collect();
    if chars.len() < MIN_CHARS {
        return None;
    }
    let mut seen = HashSet::new();
    let mut terms = Vec::new();
    for w in chars.windows(MIN_CHARS) {
        let gram: String = w.iter().collect();
        if seen.insert(gram.clone()) {
            terms.push(format!("\"{}\"", gram.replace('"', "\"\"")));
            if terms.len() == MAX_TERMS {
                break;
            }
        }
    }
    Some(terms.join(" AND "))
}

#[cfg(test)]
mod tests {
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
}
