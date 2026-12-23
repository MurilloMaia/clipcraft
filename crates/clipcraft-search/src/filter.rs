//! Filters typed in the search box (#424): `app:Safari`, `today`, `7d`, `since:2026-12-01`,
//! `is:link` (#462).
//!
//! The search text is read twice by the screens. [`commit`] takes the filters that are finished
//! (followed by a space) out of the box, so they can sit as chips under it; [`parse`] reads what
//! is typed right now, including the word still being typed, so the list follows the keys. What
//! is left of the text goes to the search modes of this crate as it always did, so the full-text
//! index, the highlighting and every mode work on the words that are not filters.
//!
//! What counts as a filter, and nothing else (anything else is text, never an error):
//! - `app:Name`, or `app:"Two words"`: the name of the app the item was copied from starts with
//!   it, ignoring case. An empty name is text.
//! - `today`, `yesterday`: that calendar day in the local time zone.
//! - `7d`, `30d`, any whole number from 1 to 3650 followed by the day letter: the last that many
//!   calendar days, today included.
//! - `since:YYYY-MM-DD`, `until:YYYY-MM-DD`: from the start of that day, up to the end of that
//!   day. A date that does not exist (`2026-02-30`) or is written another way is text.
//! - `is:link`, `is:color` (or `is:colour`), `is:code`: the item is that [`Kind`]. What an item
//!   is, the caller says ([`Active::matches`]); any other word after `is:` is text.
//!
//! The English words work in every language; [`Keywords`] adds the translated ones. A word on
//! its own (`today`, `7d`) is a filter only once it is followed by a space, so "today" typed as
//! the first letters of a longer word never hides the list. To search for the word itself, put
//! it in quotes: `"today"`.
//!
//! Several `app:` filters let an item through when it matches any of them, and so do several
//! `is:` filters (an item is one kind at most); every other filter narrows (two dates give the
//! days they share).

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use std::ops::Range;

/// The most days `7d` can name (ten years): a bound, so the arithmetic below cannot overflow.
const MAX_DAYS: u32 = 3650;

/// What a text item is, for `is:` (#462). The caller works it out; this crate only compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// One web address and nothing else.
    Link,
    /// A colour code.
    Color,
    /// Shown as code in a language.
    Code,
}

impl Kind {
    /// Every kind, in the order the words are listed.
    pub const ALL: [Kind; 3] = [Kind::Link, Kind::Color, Kind::Code];

    /// The English word after `is:`.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Link => "link",
            Kind::Color => "color",
            Kind::Code => "code",
        }
    }
}

/// One filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Copied from an app whose name starts with this (as typed, trimmed, not empty).
    App(String),
    Today,
    Yesterday,
    /// The last this many calendar days, today included (1 to [`MAX_DAYS`]).
    LastDays(u32),
    /// From the start of this day.
    Since(Date),
    /// Up to the end of this day.
    Until(Date),
    /// The item is this kind (`is:link`).
    Is(Kind),
}

impl Filter {
    /// The filter as it is typed, in English: what the box would hold for it.
    pub fn token(&self) -> String {
        match self {
            Filter::App(name) if name.chars().any(char::is_whitespace) => {
                format!("app:\"{name}\"")
            }
            Filter::App(name) => format!("app:{name}"),
            Filter::Today => "today".into(),
            Filter::Yesterday => "yesterday".into(),
            Filter::LastDays(n) => format!("{n}d"),
            Filter::Since(d) => format!("since:{}", iso(*d)),
            Filter::Until(d) => format!("until:{}", iso(*d)),
            Filter::Is(k) => format!("is:{}", k.word()),
        }
    }
}

/// `2026-12-01`.
pub fn iso(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

/// The words that name a filter, folded (lowercase). English is always there; a language adds its
/// own with [`Keywords::with`].
#[derive(Clone, Debug)]
pub struct Keywords {
    today: Vec<String>,
    yesterday: Vec<String>,
    since: Vec<String>,
    until: Vec<String>,
    day: Vec<String>,
    is: Vec<String>,
    /// The words for each kind, in the order of [`Kind::ALL`].
    kinds: [Vec<String>; 3],
}

/// Add `word`, folded, to `list`, unless it is blank, has a space or a colon in it (it could never
/// be one token), or is there already.
fn add_word(list: &mut Vec<String>, word: &str) {
    let w = word.trim().to_lowercase();
    let usable = !w.is_empty() && !w.chars().any(|c| c.is_whitespace() || c == ':');
    if usable && !list.contains(&w) {
        list.push(w);
    }
}

impl Keywords {
    /// Only the English words.
    pub fn english() -> Self {
        Self {
            today: vec!["today".into()],
            yesterday: vec!["yesterday".into()],
            since: vec!["since".into()],
            until: vec!["until".into()],
            day: vec!["d".into()],
            is: vec!["is".into()],
            kinds: [
                vec!["link".into()],
                vec!["color".into(), "colour".into()],
                vec!["code".into()],
            ],
        }
    }

    /// The English words and these: the words for "today", "yesterday", "since" and "until", and
    /// the letter after the number of days (`7d`). A blank word, or one with a space or a colon
    /// in it (it could never be one token), is left out.
    pub fn with(
        mut self,
        today: &str,
        yesterday: &str,
        since: &str,
        until: &str,
        day: &str,
    ) -> Self {
        add_word(&mut self.today, today);
        add_word(&mut self.yesterday, yesterday);
        add_word(&mut self.since, since);
        add_word(&mut self.until, until);
        add_word(&mut self.day, day);
        self
    }

    /// The English words and these for `is:` (#462): the word before the colon, and the words for
    /// a link, a colour and code. Left out like in [`Keywords::with`].
    pub fn with_kinds(mut self, is: &str, link: &str, color: &str, code: &str) -> Self {
        add_word(&mut self.is, is);
        let [l, c, k] = &mut self.kinds;
        add_word(l, link);
        add_word(c, color);
        add_word(k, code);
        self
    }

    /// The kind a word after `is:` names.
    fn kind(&self, word: &str) -> Option<Kind> {
        let w = word.to_lowercase();
        Kind::ALL
            .into_iter()
            .zip(&self.kinds)
            .find_map(|(kind, words)| words.contains(&w).then_some(kind))
    }
}

impl Default for Keywords {
    fn default() -> Self {
        Self::english()
    }
}

/// The search text read for filters: what remains and what was found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The text without the filters (as typed otherwise; the caller trims it).
    pub text: String,
    pub filters: Vec<Filter>,
}

/// A piece of the text that is a filter, or a quoted word that stands for itself.
struct Found {
    filter: Option<Filter>,
    /// For a quoted word: the word without its quotes.
    literal: Option<String>,
    span: Range<usize>,
    /// Followed by a space (the word is finished).
    complete: bool,
    /// A word on its own (`today`, `7d`), not `key:value`.
    bare: bool,
}

/// What is typed right now: every filter in `input`, the one still being typed too, except a word
/// on its own that no space has finished (`today`).
pub fn parse(input: &str, keywords: &Keywords) -> Parsed {
    read(input, keywords, true, |f| f.complete || !f.bare)
}

/// The finished filters (followed by a space): what moves to a chip. The text left is what the
/// box keeps, the unfinished word included.
pub fn commit(input: &str, keywords: &Keywords) -> Parsed {
    read(input, keywords, false, |f| f.complete)
}

/// `unquote`: a quoted word loses its quotes (what the search sees), or stays as typed (what the
/// box keeps: unquoted it would be a filter the next time).
fn read(input: &str, keywords: &Keywords, unquote: bool, take: impl Fn(&Found) -> bool) -> Parsed {
    // Nothing to find in an empty text.
    if input.trim().is_empty() {
        return Parsed {
            text: input.to_string(),
            filters: Vec::new(),
        };
    }
    let found: Vec<Found> = scan(input, keywords)
        .into_iter()
        .filter(|f| take(f))
        .collect();
    let mut text = String::with_capacity(input.len());
    let mut filters = Vec::new();
    let mut at = 0;
    for f in found {
        text.push_str(&input[at..f.span.start]);
        at = f.span.end;
        match (f.filter, f.literal) {
            (Some(filter), _) => {
                filters.push(filter);
                // Take the space after it too, so no double space is left behind.
                let rest = &input[at..];
                at += rest.len() - rest.trim_start().len();
            }
            (None, Some(word)) if unquote => text.push_str(&word),
            (None, Some(_)) => text.push_str(&input[f.span]),
            (None, None) => text.push_str(&input[f.span]),
        }
    }
    text.push_str(&input[at..]);
    Parsed { text, filters }
}

/// Every word of `input` that is a filter, in order.
fn scan(input: &str, keywords: &Keywords) -> Vec<Found> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let rest = &input[i..];
        let skipped = rest.len() - rest.trim_start().len();
        i += skipped;
        if i >= input.len() {
            break;
        }
        let start = i;
        let end = word_end(input, start);
        let word = &input[start..end];
        i = end;
        let complete = end < input.len();
        if let Some(inner) = quoted_word(word, keywords) {
            out.push(Found {
                filter: None,
                literal: Some(inner),
                span: start..end,
                complete,
                bare: false,
            });
        } else if let Some((filter, bare)) = classify(word, keywords) {
            out.push(Found {
                filter: Some(filter),
                literal: None,
                span: start..end,
                complete,
                bare,
            });
        }
    }
    out
}

/// Where the word that starts at `start` ends: at a space, except inside the quotes of
/// `app:"Two words"` (an unfinished quote runs to the end of the text).
fn word_end(input: &str, start: usize) -> usize {
    let rest = &input[start..];
    let quoted_value = rest
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("app:\""));
    if quoted_value {
        let value_from = start + 5;
        return match input[value_from..].find('"') {
            Some(close) => {
                let after = value_from + close + 1;
                // `app:"a"b` is one word, quotes and all; the closing quote must end it.
                after
                    + input[after..]
                        .find(char::is_whitespace)
                        .unwrap_or(input.len() - after)
            }
            None => input.len(),
        };
    }
    start + rest.find(char::is_whitespace).unwrap_or(rest.len())
}

/// A filter word as a filter, and whether it was a word on its own.
fn classify(word: &str, kw: &Keywords) -> Option<(Filter, bool)> {
    if let Some((key, value)) = word.split_once(':') {
        let key = key.to_lowercase();
        if key == "app" {
            let name = match value.strip_prefix('"') {
                // `app:"Two words"`; a quote not yet closed runs to the end. Anything after the
                // closing quote (`app:"a"b`) makes it text.
                Some(quoted) => match quoted.find('"') {
                    Some(close) if close + 1 == quoted.len() => &quoted[..close],
                    Some(_) => return None,
                    None => quoted,
                },
                None => value,
            }
            .trim();
            return (!name.is_empty()).then(|| (Filter::App(name.to_string()), false));
        }
        if kw.is.contains(&key) {
            return kw.kind(value).map(|k| (Filter::Is(k), false));
        }
        let date = strict_date(value)?;
        if kw.since.contains(&key) {
            return Some((Filter::Since(date), false));
        }
        if kw.until.contains(&key) {
            return Some((Filter::Until(date), false));
        }
        return None;
    }
    bare(word, kw).map(|f| (f, true))
}

/// `today`, `yesterday`, `7d`.
fn bare(word: &str, kw: &Keywords) -> Option<Filter> {
    let w = word.to_lowercase();
    if kw.today.contains(&w) {
        return Some(Filter::Today);
    }
    if kw.yesterday.contains(&w) {
        return Some(Filter::Yesterday);
    }
    let digits = w.chars().take_while(char::is_ascii_digit).count();
    let (number, suffix) = w.split_at(digits);
    if number.is_empty() || !kw.day.iter().any(|d| d == suffix) {
        return None;
    }
    let n: u32 = number.parse().ok()?;
    (1..=MAX_DAYS).contains(&n).then_some(Filter::LastDays(n))
}

/// `"today"`: a filter word in quotes, to be searched for as itself. Gives the word.
fn quoted_word(word: &str, kw: &Keywords) -> Option<String> {
    let inner = word.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"') && bare(inner, kw).is_some()).then(|| inner.to_string())
}

/// `YYYY-MM-DD` and a day that exists; nothing else.
fn strict_date(s: &str) -> Option<Date> {
    let b = s.as_bytes();
    let shape = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape {
        return None;
    }
    let y: i16 = s[..4].parse().ok()?;
    let m: i8 = s[5..7].parse().ok()?;
    let d: i8 = s[8..].parse().ok()?;
    Date::new(y, m, d).ok()
}

/// The filters worked out for a moment and a time zone: ready to test many items.
#[derive(Clone, Debug, Default)]
pub struct Active {
    /// The names an item's app may start with, lowercased. Empty: any app.
    apps: Vec<String>,
    /// Items copied at or after this second.
    from: Option<i64>,
    /// Items copied before this second.
    until: Option<i64>,
    /// The kinds an item may be. Empty: any kind, or none.
    kinds: Vec<Kind>,
}

impl Active {
    /// The filters in `filters` for `now` (Unix seconds) in `zone`: "today" is the day `now`
    /// falls on there, and a day starts and ends where `zone` says (a day with a clock change is
    /// 23 or 25 hours long).
    pub fn new(filters: &[Filter], zone: &TimeZone, now: i64) -> Self {
        let mut active = Self::default();
        let today = Timestamp::from_second(now)
            .map(|t| zone.to_datetime(t).date())
            .ok();
        let day_start = |d: Date| {
            zone.to_timestamp(DateTime::from(d))
                .ok()
                .map(Timestamp::as_second)
        };
        let mut narrow = |from: Option<i64>, until: Option<i64>| {
            if let Some(f) = from {
                active.from = Some(active.from.map_or(f, |old| old.max(f)));
            }
            if let Some(u) = until {
                active.until = Some(active.until.map_or(u, |old| old.min(u)));
            }
        };
        for f in filters {
            match f {
                Filter::App(name) => active.apps.push(name.to_lowercase()),
                Filter::Today => {
                    if let Some(t) = today {
                        narrow(day_start(t), t.tomorrow().ok().and_then(day_start));
                    }
                }
                Filter::Yesterday => {
                    if let Some(y) = today.and_then(|t| t.yesterday().ok()) {
                        narrow(day_start(y), today.and_then(day_start));
                    }
                }
                Filter::LastDays(n) => {
                    let first = today.and_then(|t| t.checked_sub(i64::from(*n - 1).days()).ok());
                    narrow(first.and_then(day_start), None);
                }
                Filter::Since(d) => narrow(day_start(*d), None),
                Filter::Until(d) => narrow(None, d.tomorrow().ok().and_then(day_start)),
                Filter::Is(k) => {
                    if !active.kinds.contains(k) {
                        active.kinds.push(*k);
                    }
                }
            }
        }
        active
    }

    /// No filter: everything passes.
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.from.is_none() && self.until.is_none() && self.kinds.is_empty()
    }

    /// Does an item pass? `app`: the name of the app it was copied from, if known; `at`: when it
    /// was copied (Unix seconds); `hidden`: a hidden item or a saved secret, which no app or `is:`
    /// filter ever lets through, so a filter cannot be used to tell where it came from or what it
    /// holds; `kind`: what the item is, asked only when an `is:` filter is in force (working it out
    /// reads the text).
    pub fn matches(
        &self,
        app: Option<&str>,
        at: u64,
        hidden: bool,
        kind: impl FnOnce() -> Option<Kind>,
    ) -> bool {
        let at = i64::try_from(at).unwrap_or(i64::MAX);
        if self.from.is_some_and(|f| at < f) || self.until.is_some_and(|u| at >= u) {
            return false;
        }
        if (!self.apps.is_empty() || !self.kinds.is_empty()) && hidden {
            return false;
        }
        let app_ok = self.apps.is_empty()
            || app.is_some_and(|name| {
                self.apps
                    .iter()
                    .any(|prefix| starts_with_folded(name, prefix))
            });
        app_ok && (self.kinds.is_empty() || kind().is_some_and(|k| self.kinds.contains(&k)))
    }
}

/// Does `name`, lowercased, start with `prefix` (already lowercase)? No copy of the name.
fn starts_with_folded(name: &str, prefix: &str) -> bool {
    let mut folded = name.chars().flat_map(char::to_lowercase);
    prefix.chars().all(|p| folded.next() == Some(p))
}

#[cfg(test)]
mod tests;
