//! `history_search`, `history_get` and the recent items (#317): the one door through which an AI
//! tool with a `history:read` grant sees the clipboard history.
//!
//! What an answer may hold is decided here and nowhere else, by [`shared_text`]. An item is
//! offered only if it is text and:
//!
//! * is not hidden (`sensitive`) and not temporary (`expires_at`), so such an item is not even
//!   counted (the same rule as `Store::shows_text`);
//! * does not come from an app that is in Exclude apps *now* (a copy from one never enters the
//!   history, but the list may have grown since it was saved), and does not match an "Ignore
//!   text matching" pattern now (the same reason);
//! * is not a saved secret's value, and is not what the detector for passwords, keys and card
//!   numbers flags, **run again at read time** (detection may have been off when it was copied,
//!   the person may have pressed "Keep it", the rules may have improved, and the detector looks
//!   at most 4096 bytes in and only judges a text that is nothing else, so a longer text is
//!   checked a window at a time and every word is asked on its own; the start that is shown is
//!   checked on its own too).
//!
//! An item that is not offered is not told apart from one that does not exist: `history_get`
//! answers both "there is no such item", and a search neither lists it nor counts it, so a
//! total and a cursor say nothing about it. Pictures, files and saved secrets are not offered
//! either, not even as a line of metadata, and neither is the text read from a picture (OCR):
//! the person turned that on to search their own screen, not to send what a screenshot says to
//! a provider.
//!
//! Search uses the app's own matching (`clipcraft_search`), so a text finds what the person
//! would find. A pattern is compiled with the `regex` crate's size limit (the crate has no
//! backtracking, so a match takes time in proportion to the text), and a search stops at its time
//! budget and says so (`incomplete`) instead of holding the store's lock. Nothing is written to
//! the history, and nothing here looks at "Pause saving": that stops new copies, not reads.

use super::{clean, has_hidden};
use crate::store::{Store, detect_sensitive};
use crate::sync::LockExt;
use clipcraft_bridge::history::{
    HistoryBody, HistoryItem, HistoryMode, HistoryPage, HistorySearch, PREVIEW_CHARS, RECENT_ITEMS,
    SOURCE_UNKNOWN, SOURCE_UNNAMED,
};
use clipcraft_bridge::protocol::{ErrorBody, ErrorCode, Reply};
use clipcraft_model::{Clip, SearchMode, Sensitive};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long one search may look at items before it gives up with what it has. The store is
/// locked meanwhile, so this is also how long the window may wait.
const SEARCH_BUDGET: Duration = Duration::from_millis(150);
/// The longest the store stays locked in one go during a search; it is let go between slices.
const SLICE: Duration = Duration::from_millis(10);
/// A text longer than this is not shared: the detector has to read all of it with the store
/// locked, and what an agent may get of it is at most `MAX_GET_CHARS` anyway.
const MAX_SHARED_BYTES: usize = 256 * 1024;
/// The longest title and app name, in characters.
const LABEL_CHARS: usize = 100;

/// Held for the whole of one history call, so only one runs at a time (see `search_within`).
static TURN: Mutex<()> = Mutex::new(());

/// After the store is let go, wait a moment before taking it again, so a window thread that
/// waits for it gets it (a lock is not handed over in turn on every system).
fn let_the_window_in() {
    std::thread::sleep(Duration::from_millis(1));
}

fn not_found() -> ErrorBody {
    // One sentence for every reason: a missing item, a hidden one, a secret, a picture.
    ErrorBody::new(ErrorCode::NotFound, "there is no such item")
}

fn bad(m: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorCode::BadRequest, m)
}

/// The first `n` characters of `text`.
fn head(text: &str, n: usize) -> &str {
    match text.char_indices().nth(n) {
        Some((i, _)) => &text[..i],
        None => text,
    }
}

/// Does the detector for passwords, keys and card numbers flag `text`? It looks at most 4096
/// bytes in and only at a text that size, so a longer text is looked at a window at a time (the
/// windows overlap, so a key is not cut in two). A window that is cut in the middle of a word may
/// be flagged without cause: that withholds an item, which is the safe way to be wrong.
fn flagged(text: &str) -> bool {
    const WINDOW: usize = 4_000;
    const OVERLAP: usize = 500;
    if detect_sensitive(text).is_some() || has_secret_word(text) {
        return true;
    }
    if text.len() <= 4_096 {
        return false;
    }
    let mut start = 0;
    while start < text.len() {
        let mut end = (start + WINDOW).min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if detect_sensitive(&text[start..end]).is_some() {
            return true;
        }
        if end == text.len() {
            break;
        }
        let mut next = end - OVERLAP;
        while !text.is_char_boundary(next) {
            next += 1;
        }
        start = next;
    }
    false
}

/// Is one word of `text` a key, a token or a card number on its own? The detector tells those
/// only in a text that is nothing else (what it is asked when something is copied), so a key in
/// the middle of a sentence or a file would pass; here every word is asked. This is stricter than
/// the rule for saving, on purpose: what leaves for a provider is held to more than what stays on
/// this computer. A word that is a password by its shape is not asked about: in prose that would
/// withhold half of what people copy.
fn has_secret_word(text: &str) -> bool {
    text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | ',' | ';' | '(' | ')' | '<' | '>' | '[' | ']' | '{' | '}' | '=' | ':'
            )
    })
    .filter(|w| w.len() >= 13)
    .any(|w| {
        matches!(
            detect_sensitive(w),
            Some(Sensitive::SecretKey | Sensitive::Card)
        )
    })
}

/// The "Ignore text matching" patterns of Settings, compiled once for one call. A copy that
/// matches one is never saved; like Exclude apps, the list may have grown since an item was
/// saved, so an item that matches one *now* is not shared either.
fn compile_rules(patterns: &[String]) -> Vec<regex::Regex> {
    patterns
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .filter_map(|p| regex::Regex::new(p).ok())
        .collect()
}

/// The text of `c`, if an AI tool may be given it (see the module's text). `ignore`: the
/// patterns of [`compile_rules`].
fn shared_text<'a>(s: &Store, ignore: &[regex::Regex], c: &'a Clip) -> Option<&'a str> {
    let text = c.text()?;
    if text.len() > MAX_SHARED_BYTES {
        return None;
    }
    if c.sensitive.is_some() || c.expires_at.is_some() || text.trim().is_empty() {
        return None;
    }
    if s.excluded_copy(c.source.as_ref(), None, &[]).is_some() {
        return None;
    }
    if ignore.iter().any(|r| r.is_match(text.trim())) {
        return None;
    }
    if flagged(text) || s.find_secret(text).is_some() {
        return None;
    }
    // What a preview shows is looked at on its own too: a start that reads as a password is
    // not shown because the rest of a long text hides it from the detector.
    if flagged(head(text, PREVIEW_CHARS)) {
        return None;
    }
    // A pinned item's title is returned and searched too, so it is held to the same rule: a
    // title that is a key, a card number or a saved secret withholds the whole item.
    if c.pin_title()
        .is_some_and(|t| flagged(t) || s.find_secret(t).is_some())
    {
        return None;
    }
    Some(text)
}

/// The text and language of history item `id`, if an AI tool may be given it: exactly what
/// `history_get` would hand over ([`shared_text`]), by the same ids. `snippet_from_history`
/// (#316) saves only this, so it can never save what the history tools withhold.
pub(crate) fn shareable(s: &Store, id: u64) -> Option<(&str, Option<clipcraft_model::Lang>)> {
    let c = s.clips.iter().find(|c| c.id == id)?;
    let ignore = compile_rules(&s.settings.ignore_patterns);
    shared_text(s, &ignore, c).map(|t| (t, c.lang))
}

fn copied_at(secs: u64) -> String {
    jiff::Timestamp::from_second(i64::try_from(secs).unwrap_or(0))
        .unwrap_or_default()
        .to_string()
}

/// The app an item was copied from, or why there is no name (#363): ClipCraft did not see the
/// app (a copy it made itself, one made with no app in front, or an item from before it noted
/// apps), or it saw the app and the system gave no name.
fn source_name(c: &Clip) -> (Option<String>, Option<String>) {
    match c.source.as_ref() {
        None => (None, Some(SOURCE_UNKNOWN.to_string())),
        Some(a) => {
            let name = clean(&a.name, LABEL_CHARS);
            if name.is_empty() {
                (None, Some(SOURCE_UNNAMED.to_string()))
            } else {
                (Some(name), None)
            }
        }
    }
}

fn item(c: &Clip, text: &str) -> HistoryItem {
    let (source_app, source_app_reason) = source_name(c);
    HistoryItem {
        id: c.id,
        copied_at: copied_at(c.created),
        source_app,
        source_app_reason,
        lang: c.lang.map(|l| l.tag().to_string()),
        pinned: c.pinned,
        pin_title: c.pin_title().map(|t| clean(t, LABEL_CHARS)),
        chars: text.chars().count() as u64,
        preview: clean(head(text, PREVIEW_CHARS * 2), PREVIEW_CHARS),
    }
}

/// A time as the caller wrote it: an RFC 3339 time, or a date or "date time" in the person's
/// time zone (a date alone is its first moment). Seconds since 1970.
fn parse_time(field: &str, value: &str) -> Result<u64, ErrorBody> {
    let v = value.trim();
    let is_date = v.len() == 10 && v.matches('-').count() == 2;
    let secs = if is_date {
        clipcraft_model::dates::parse_local_time(&format!("{v} 00:00"))
    } else {
        clipcraft_model::dates::parse_local_time(v)
    };
    secs.ok_or_else(|| {
        bad(format!(
            "`{field}` is an RFC 3339 time (2026-12-08T10:00:00Z) or a date (2026-12-08)"
        ))
    })
}

fn cursor_offset(cursor: Option<&str>) -> Result<usize, ErrorBody> {
    match cursor {
        None => Ok(0),
        Some(c) => c
            .strip_prefix('h')
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or_else(|| bad("`cursor` is not one this ClipCraft gave")),
    }
}

/// `history_search`, with the time budget of a real search.
pub(crate) fn search(store: &Mutex<Store>, p: &HistorySearch) -> Result<Reply, ErrorBody> {
    search_within(store, p, SEARCH_BUDGET)
}

/// `history_search`; the tests give a budget of their own.
fn search_within(
    store: &Mutex<Store>,
    p: &HistorySearch,
    budget: Duration,
) -> Result<Reply, ErrorBody> {
    let offset = cursor_offset(p.cursor.as_deref())?;
    let since = p
        .since
        .as_deref()
        .map(|v| parse_time("since", v))
        .transpose()?;
    let until = p
        .until
        .as_deref()
        .map(|v| parse_time("until", v))
        .transpose()?;
    let from_app = p
        .source_app
        .as_deref()
        .map(|a| a.trim().to_lowercase())
        .filter(|a| !a.is_empty());
    let limit = p.limit as usize;

    // One history call at a time, whichever connection it comes from: eight connections must
    // not take turns at the store's lock and leave none for the window.
    let _turn = TURN.lock_or_recover();
    let (mode, patterns, order) = {
        let s = store.lock_or_recover();
        let mode = match p.mode {
            Some(HistoryMode::Exact) => SearchMode::Exact,
            Some(HistoryMode::Fuzzy) => SearchMode::Fuzzy,
            Some(HistoryMode::Pattern) => SearchMode::Regex,
            None => s.settings.search_mode,
        };
        // Newest first, whatever the list in the window is sorted by: an agent that asks for
        // "the last things I copied" gets those.
        let mut order: Vec<(u64, u64)> = s.clips.iter().map(|c| (c.created, c.id)).collect();
        order.sort_by_key(|&(created, _)| std::cmp::Reverse(created));
        (mode, s.settings.ignore_patterns.clone(), order)
    };
    let ignore = compile_rules(&patterns);
    let query = p
        .query
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .map(|q| clipcraft_search::Query::new(q, mode));

    let mut items = Vec::new();
    let mut total = 0usize;
    let mut incomplete = false;
    let mut worked = Duration::ZERO;
    let mut next = 0;
    // The store is locked a slice at a time, and let go between slices, so the window waits
    // for one slice at most, not for the whole search. An item that went away meanwhile is
    // skipped; one copied meanwhile is not looked at.
    'search: while next < order.len() {
        let s = store.lock_or_recover();
        let slice = Instant::now();
        let by_id: HashMap<u64, &Clip> = s.clips.iter().map(|c| (c.id, c)).collect();
        let first = next;
        while let Some(&(_, id)) = order.get(next) {
            if worked + slice.elapsed() >= budget {
                incomplete = true;
                break 'search;
            }
            // At least one item a slice, so a long history still moves on.
            if next > first && slice.elapsed() >= SLICE {
                break;
            }
            next += 1;
            let Some(c) = by_id.get(&id).copied() else {
                continue;
            };
            // The cheap tests first. They only drop items, so none of them can name one.
            let Some(text) = c.text() else { continue };
            if text.len() > MAX_SHARED_BYTES {
                continue;
            }
            if since.is_some_and(|t| c.created < t) || until.is_some_and(|t| c.created >= t) {
                continue;
            }
            if p.pinned.is_some_and(|want| c.pinned != want) {
                continue;
            }
            if let Some(app) = &from_app
                && !c
                    .source
                    .as_ref()
                    .is_some_and(|a| a.name.to_lowercase().contains(app.as_str()))
            {
                continue;
            }
            if let Some(q) = &query
                && !(q.matches(text) || c.pin_title().is_some_and(|t| q.matches(t)))
            {
                continue;
            }
            // Only an item that may be shared is counted, listed or paged over.
            let Some(text) = shared_text(&s, &ignore, c) else {
                continue;
            };
            total += 1;
            if total > offset && items.len() < limit {
                items.push(item(c, text));
            }
        }
        worked += slice.elapsed();
        drop(by_id);
        drop(s);
        let_the_window_in();
    }
    let shown_to = offset.saturating_add(items.len());
    let more = total > shown_to || (incomplete && items.len() == limit);
    Ok(Reply::HistoryPage(HistoryPage {
        items,
        next_cursor: more.then(|| format!("h{shown_to}")),
        total: total as u64,
        incomplete,
        time_zone: clipcraft_model::dates::local_zone_name(),
    }))
}

/// The recent items: the newest that may be shared, as `history_search` with nothing set.
pub(crate) fn recent(store: &Mutex<Store>) -> Result<Reply, ErrorBody> {
    search(
        store,
        &HistorySearch {
            query: None,
            mode: None,
            since: None,
            until: None,
            source_app: None,
            pinned: None,
            limit: RECENT_ITEMS,
            cursor: None,
        },
    )
}

/// `history_get`: the text of item `id`, up to `max_chars` characters.
pub(crate) fn get(store: &Mutex<Store>, id: u64, max_chars: u32) -> Result<Reply, ErrorBody> {
    let _turn = TURN.lock_or_recover();
    let reply = get_locked(&store.lock_or_recover(), id, max_chars);
    let_the_window_in();
    reply
}

fn get_locked(s: &Store, id: u64, max_chars: u32) -> Result<Reply, ErrorBody> {
    let c = s.clips.iter().find(|c| c.id == id).ok_or_else(not_found)?;
    let ignore = compile_rules(&s.settings.ignore_patterns);
    let text = shared_text(s, &ignore, c).ok_or_else(not_found)?;
    let max = max_chars as usize;
    let shown = head(text, max);
    // What is handed over is checked as it is: a cut that reads as a key is not handed over.
    if shown.len() != text.len() && flagged(shown) {
        return Err(not_found());
    }
    let it = item(c, text);
    Ok(Reply::HistoryItem(HistoryBody {
        id: it.id,
        copied_at: it.copied_at,
        source_app: it.source_app,
        source_app_reason: it.source_app_reason,
        lang: it.lang,
        pinned: it.pinned,
        pin_title: it.pin_title,
        chars: it.chars,
        text: shown.to_string(),
        truncated: shown.len() < text.len(),
        has_hidden_characters: has_hidden(shown),
        time_zone: clipcraft_model::dates::local_zone_name(),
    }))
}

#[cfg(test)]
mod tests;
