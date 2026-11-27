//! Search modes (idea from Maccy): exact, fuzzy, pattern (regular expression) and mixed,
//! plus where the matches are, for highlighting.
//!
//! A search is a [`Query`], made once from the search text and mode: it holds the lowered
//! text, the letters fuzzy search looks for and the compiled regular expression, so matching
//! a long history doesn't build them again for every item (#131). [`QueryCache`] keeps the
//! last few, so the screens can ask for "the query for this text" every frame.

use crate::store::SearchMode;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

/// The searches in use: the mode from Settings, and each search text compiled once.
pub(crate) struct Queries {
    /// Search mode from Settings, copied here each frame (so searching never waits on a lock).
    pub(crate) mode: SearchMode,
    /// The searches compiled for the search texts in use, by (mode, text) (#131).
    pub(crate) cache: QueryCache,
}

impl Queries {
    /// The query for `text` in the mode from Settings, compiled only the first time.
    pub(crate) fn get(&self, text: &str) -> Rc<Query> {
        self.cache.get(text, self.mode)
    }
}

impl Default for Queries {
    fn default() -> Self {
        Self {
            mode: SearchMode::Mixed,
            cache: QueryCache::default(),
        }
    }
}

/// A search text in one mode, ready to match many items.
#[derive(Debug)]
pub struct Query {
    /// The text as typed (the key in [`QueryCache`]).
    raw: String,
    mode: SearchMode,
    /// The trimmed text is empty: everything matches.
    empty: bool,
    /// The trimmed text, lowercased (exact search).
    lower: String,
    /// The trimmed text's letters, lowercased, without spaces (fuzzy search).
    letters: Vec<char>,
    /// The compiled pattern (Regex and Mixed only; `None` while the pattern is unfinished).
    rx: Option<regex::Regex>,
}

impl Query {
    pub fn new(query: &str, mode: SearchMode) -> Self {
        let q = query.trim();
        let uses_pattern = matches!(mode, SearchMode::Regex | SearchMode::Mixed);
        Self {
            raw: query.to_string(),
            mode,
            empty: q.is_empty(),
            lower: q.to_lowercase(),
            letters: q
                .chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_lowercase)
                .collect(),
            rx: if uses_pattern && !q.is_empty() {
                compile(q)
            } else {
                None
            },
        }
    }

    /// The text as typed.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Does `text` match? Returns the byte ranges that matched (empty query → all match).
    pub fn find(&self, text: &str) -> Option<Vec<Range<usize>>> {
        if self.empty {
            return Some(Vec::new());
        }
        match self.mode {
            SearchMode::Exact => exact(text, &self.lower),
            SearchMode::Fuzzy => fuzzy(text, &self.letters),
            SearchMode::Regex => self.pattern(text),
            SearchMode::Mixed => exact(text, &self.lower)
                .or_else(|| self.pattern(text))
                .or_else(|| fuzzy(text, &self.letters)),
        }
    }

    pub fn matches(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// The pattern's matches. An unfinished pattern simply matches nothing.
    fn pattern(&self, text: &str) -> Option<Vec<Range<usize>>> {
        let out: Vec<Range<usize>> = self
            .rx
            .as_ref()?
            .find_iter(text)
            .filter(|m| !m.is_empty())
            .map(|m| m.range())
            .collect();
        if out.is_empty() { None } else { Some(out) }
    }
}

/// The last few queries, by (mode, text): the History list, the pop-up and the Snippets screen
/// each ask for theirs every frame, and get the one already compiled.
#[derive(Default)]
pub struct QueryCache {
    /// Most recently used first.
    recent: RefCell<Vec<Rc<Query>>>,
}

impl QueryCache {
    /// How many queries are kept (a few screens can search at once, each with its own text).
    const KEEP: usize = 4;

    /// The query for `text` in `mode`, compiled only the first time.
    pub fn get(&self, text: &str, mode: SearchMode) -> Rc<Query> {
        let mut recent = self.recent.borrow_mut();
        if let Some(i) = recent.iter().position(|q| q.mode == mode && q.raw == text) {
            let q = recent.remove(i);
            recent.insert(0, q.clone());
            return q;
        }
        let q = Rc::new(Query::new(text, mode));
        recent.insert(0, q.clone());
        recent.truncate(Self::KEEP);
        q
    }
}

#[cfg(test)]
thread_local! {
    /// Regular expressions compiled on this thread (tests count them; each test runs on its
    /// own thread).
    static COMPILES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A regular expression (case-insensitive), or `None` when it isn't valid (yet).
fn compile(q: &str) -> Option<regex::Regex> {
    #[cfg(test)]
    COMPILES.with(|c| c.set(c.get() + 1));
    regex::RegexBuilder::new(q)
        .case_insensitive(true)
        .size_limit(1 << 20)
        .build()
        .ok()
}

/// Every place the words appear, ignoring case (`ql`: the query, lowercased).
fn exact(text: &str, ql: &str) -> Option<Vec<Range<usize>>> {
    let lower = text.to_lowercase();
    // Lowercasing can change byte lengths for some scripts; only highlight when it didn't.
    let same_len = lower.len() == text.len();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(ql) {
        let start = from + i;
        out.push(start..start + ql.len());
        from = start + ql.len().max(1);
        if from >= lower.len() {
            break;
        }
    }
    if out.is_empty() {
        None
    } else if same_len {
        Some(out)
    } else {
        Some(Vec::new())
    }
}

/// The query's letters in order, with anything in between ("mtng nts" finds "meeting notes").
/// `letters`: the query's letters, lowercased, without spaces.
fn fuzzy(text: &str, letters: &[char]) -> Option<Vec<Range<usize>>> {
    let mut wanted = letters.iter().peekable();
    let mut out: Vec<Range<usize>> = Vec::new();
    for (i, ch) in text.char_indices() {
        let Some(&&w) = wanted.peek() else { break };
        if ch.to_lowercase().next() == Some(w) {
            let end = i + ch.len_utf8();
            match out.last_mut() {
                Some(last) if last.end == i => last.end = end,
                _ => out.push(i..end),
            }
            wanted.next();
        }
    }
    if wanted.peek().is_none() {
        Some(out)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str, query: &str, mode: SearchMode) -> Option<Vec<Range<usize>>> {
        Query::new(query, mode).find(text)
    }

    fn compiles() -> usize {
        COMPILES.with(std::cell::Cell::get)
    }

    const MODES: [SearchMode; 4] = [
        SearchMode::Exact,
        SearchMode::Fuzzy,
        SearchMode::Regex,
        SearchMode::Mixed,
    ];

    #[test]
    #[allow(
        clippy::single_range_in_vec_init,
        reason = "one match: `find` gives a Vec with one range"
    )]
    fn modes() {
        let t = "Meeting notes for Thursday";
        assert_eq!(find(t, "notes", SearchMode::Exact), Some(vec![8..13]));
        assert!(find(t, "mtng nts", SearchMode::Exact).is_none());
        assert!(find(t, "mtng nts", SearchMode::Fuzzy).is_some());
        assert!(find(t, "thu.sday", SearchMode::Regex).is_some());
        assert!(find(t, "(", SearchMode::Regex).is_none());
        assert!(find(t, "mtng", SearchMode::Mixed).is_some());
        assert_eq!(find(t, "", SearchMode::Fuzzy), Some(vec![]));
    }

    #[test]
    fn fuzzy_ranges_join_neighbors() {
        assert_eq!(
            find("abcdef", "abd", SearchMode::Fuzzy),
            Some(vec![0..2, 3..4])
        );
    }

    /// The search as it was before `Query` (0.6.1), kept to check the new one against.
    mod before {
        use crate::store::SearchMode;
        use std::ops::Range;

        pub fn find(text: &str, query: &str, mode: SearchMode) -> Option<Vec<Range<usize>>> {
            let q = query.trim();
            if q.is_empty() {
                return Some(Vec::new());
            }
            match mode {
                SearchMode::Exact => exact(text, q),
                SearchMode::Fuzzy => fuzzy(text, q),
                SearchMode::Regex => pattern(text, q),
                SearchMode::Mixed => exact(text, q)
                    .or_else(|| pattern(text, q))
                    .or_else(|| fuzzy(text, q)),
            }
        }

        fn exact(text: &str, q: &str) -> Option<Vec<Range<usize>>> {
            let lower = text.to_lowercase();
            let ql = q.to_lowercase();
            let same_len = lower.len() == text.len();
            let mut out = Vec::new();
            let mut from = 0;
            while let Some(i) = lower[from..].find(&ql) {
                let start = from + i;
                out.push(start..start + ql.len());
                from = start + ql.len().max(1);
                if from >= lower.len() {
                    break;
                }
            }
            if out.is_empty() {
                None
            } else if same_len {
                Some(out)
            } else {
                Some(Vec::new())
            }
        }

        fn fuzzy(text: &str, q: &str) -> Option<Vec<Range<usize>>> {
            let mut wanted = q
                .chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_lowercase)
                .peekable();
            let mut out: Vec<Range<usize>> = Vec::new();
            for (i, ch) in text.char_indices() {
                let Some(w) = wanted.peek() else { break };
                if ch.to_lowercase().next() == Some(*w) {
                    let end = i + ch.len_utf8();
                    match out.last_mut() {
                        Some(last) if last.end == i => last.end = end,
                        _ => out.push(i..end),
                    }
                    wanted.next();
                }
            }
            if wanted.peek().is_none() {
                Some(out)
            } else {
                None
            }
        }

        fn pattern(text: &str, q: &str) -> Option<Vec<Range<usize>>> {
            let rx = regex::RegexBuilder::new(q)
                .case_insensitive(true)
                .size_limit(1 << 20)
                .build()
                .ok()?;
            let out: Vec<Range<usize>> = rx
                .find_iter(text)
                .filter(|m| !m.is_empty())
                .map(|m| m.range())
                .collect();
            if out.is_empty() { None } else { Some(out) }
        }
    }

    /// Every mode gives the same answer and the same highlight ranges as before, over queries
    /// that cover case, spaces, the fuzzy fallback, unfinished and empty-matching patterns, and
    /// text whose lowercase has another byte length.
    #[test]
    fn query_finds_what_the_old_functions_found() {
        let texts = [
            "Meeting notes for Thursday",
            "MEETING NOTES",
            "https://example.com/a?b=c",
            "  leading and trailing  ",
            "İstanbul ünïcödé straße ΣΊΣΥΦΟΣ",
            "aaaa",
            "",
            "line one\nline two\tTabbed",
            "ACME-1234 order 2026-11-24",
            "日本語のテキスト",
        ];
        let queries = [
            "",
            "   ",
            "notes",
            "NOTES",
            " notes ",
            "mtng nts",
            "thu.sday",
            "(",
            "[a-",
            "a*",
            "^$",
            "\\d+",
            "acme-\\d{4}",
            "(?-i)acme",
            "line.*two",
            "aa",
            "a",
            "ß",
            "STRASSE",
            "i̇stanbul",
            "σΊσ",
            "日本",
            "テキスト",
            "xyz",
            "e",
            ".",
            "https?://",
            "\\bline\\b",
            "o r d",
            "))",
            "\\",
        ];
        let mut matched = 0;
        for mode in MODES {
            for q in queries {
                let query = Query::new(q, mode);
                for t in texts {
                    let old = before::find(t, q, mode);
                    assert_eq!(query.find(t), old, "{mode:?} {q:?} in {t:?}");
                    assert_eq!(query.matches(t), old.is_some());
                    matched += usize::from(old.is_some());
                }
            }
        }
        // The set has matches and misses (it would pass vacuously otherwise).
        let total = MODES.len() * queries.len() * texts.len();
        assert!(
            matched > total / 10 && matched < total,
            "{matched} of {total}"
        );
    }

    /// Matching N items over several frames compiles the pattern once, not once per item (#131).
    #[test]
    fn a_pattern_is_compiled_once_for_many_items() {
        let items: Vec<String> = (0..10_000)
            .map(|i| format!("item {i} of the history"))
            .collect();
        let cache = QueryCache::default();
        for mode in [SearchMode::Regex, SearchMode::Mixed] {
            let start = compiles();
            // Three frames of the same search, each filtering every item and highlighting some.
            for _frame in 0..3 {
                let q = cache.get("it.m 9+", mode);
                assert!(items.iter().filter(|t| q.matches(t)).count() > 0);
                for t in items.iter().take(20) {
                    let _ = cache.get("it.m 9+", mode).find(t);
                }
            }
            assert_eq!(compiles() - start, 1, "{mode:?}");
        }
        // The old way built it for every item (in Mixed, for every item exact search missed).
        let start = compiles();
        for t in items.iter().take(100) {
            let _ = Query::new("it.m 9+", SearchMode::Regex).matches(t);
        }
        assert_eq!(compiles() - start, 100);
    }

    /// Exact and fuzzy queries never build a pattern; an empty one in any mode neither.
    #[test]
    fn only_pattern_modes_compile() {
        let start = compiles();
        Query::new("notes", SearchMode::Exact);
        Query::new("notes", SearchMode::Fuzzy);
        Query::new("  ", SearchMode::Regex);
        Query::new("", SearchMode::Mixed);
        assert_eq!(compiles(), start);
    }

    /// A new text or mode makes a new query; going back to a recent one doesn't compile again.
    #[test]
    fn the_cache_is_keyed_by_mode_and_text() {
        let cache = QueryCache::default();
        let start = compiles();
        let a = cache.get("no", SearchMode::Regex);
        let b = cache.get("not", SearchMode::Regex);
        let c = cache.get("not", SearchMode::Mixed);
        assert!(!Rc::ptr_eq(&a, &b) && !Rc::ptr_eq(&b, &c));
        assert!(Rc::ptr_eq(&a, &cache.get("no", SearchMode::Regex)));
        assert_eq!(compiles() - start, 3);
        assert_eq!(cache.get("not", SearchMode::Exact).raw(), "not");
        // Only the last few are kept.
        for i in 0..QueryCache::KEEP {
            cache.get(&i.to_string(), SearchMode::Regex);
        }
        let start = compiles();
        cache.get("no", SearchMode::Regex);
        assert_eq!(compiles() - start, 1);
    }
}
