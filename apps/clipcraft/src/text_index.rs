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
mod tests;
