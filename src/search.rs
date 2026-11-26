//! Search modes (idea from Maccy): exact, fuzzy, pattern (regular expression) and mixed,
//! plus where the matches are, for highlighting.

use crate::store::SearchMode;
use std::ops::Range;

/// Does `text` match `query`? Returns the byte ranges that matched (empty query → all match).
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

pub fn matches(text: &str, query: &str, mode: SearchMode) -> bool {
    find(text, query, mode).is_some()
}

/// Every place the words appear, ignoring case.
fn exact(text: &str, q: &str) -> Option<Vec<Range<usize>>> {
    let lower = text.to_lowercase();
    let ql = q.to_lowercase();
    // Lowercasing can change byte lengths for some scripts; only highlight when it didn't.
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

/// The query's letters in order, with anything in between ("mtng nts" finds "meeting notes").
fn fuzzy(text: &str, q: &str) -> Option<Vec<Range<usize>>> {
    let mut wanted = q
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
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

/// A regular expression (case-insensitive). An unfinished pattern simply matches nothing.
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(fuzzy("abcdef", "abd"), Some(vec![0..2, 3..4]));
    }
}
