//! Search modes (idea from Maccy): exact, fuzzy, pattern (regular expression) and mixed,
//! plus where the matches are, for highlighting.
//!
//! A search is a [`Query`], made once from the search text and mode: it holds the lowered
//! text, the letters fuzzy search looks for and the compiled regular expression, so matching
//! a long history doesn't build them again for every item (#131). [`QueryCache`] keeps the
//! last few, so the screens can ask for "the query for this text" every frame.
//!
//! [`filter`] reads what else the search box can hold (#424): `app:Safari`, `today`, `7d`,
//! `since:2026-12-01`, and tests an item against them.

pub mod filter;
// The entry point of the fuzz target (`crates/clipcraft-search/fuzz/`), built for `cargo fuzz` and
// the tests only.
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;

use clipcraft_model::SearchMode;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

/// The searches in use: the mode from Settings, and each search text compiled once.
pub struct Queries {
    /// Search mode from Settings, copied here each frame (so searching never waits on a lock).
    pub mode: SearchMode,
    /// The searches compiled for the search texts in use, by (mode, text) (#131).
    pub cache: QueryCache,
}

impl Queries {
    /// The query for `text` in the mode from Settings, compiled only the first time.
    pub fn get(&self, text: &str) -> Rc<Query> {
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
mod tests;
