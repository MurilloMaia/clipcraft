//! [`Matcher`]: a list of patterns compiled once, asked about a text. One matcher serves both
//! lists of rules (#360): the sensitive-text rules and "Don't save text like this".

use super::check::Check;
use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};

/// The most a compiled pattern may take, as the `regex` crate counts it (its own default, named
/// here so that both lists and the form that checks a pattern agree). The crate has no
/// backtracking, so a match takes time in proportion to the text, whatever the pattern.
pub const SIZE_LIMIT: usize = 10 * (1 << 20);
/// What a copy shows a rule: at most this many bytes from the start (the detector's own limit).
pub const COPY_WINDOW_BYTES: usize = 4096;
/// On a copy, an unanchored rule needs a text of one line with at most this many characters
/// outside the match (decision D2): `CPF: 529.982.247-25` counts, an email holding one does not.
pub const COPY_OUTSIDE_CHARS: usize = 20;

/// What a rule sees of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// When something is copied (D2): the first [`COPY_WINDOW_BYTES`] bytes, one line, at most
    /// [`COPY_OUTSIDE_CHARS`] characters outside the match, unless the pattern is anchored
    /// (`^…$`).
    Copy,
    /// When something is read, or tried, or asked "is this ignored": the pattern matches
    /// anywhere in the whole text.
    Anywhere,
}

/// Where a rule found something in a text, for "Try a text".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// The rule's place in the list the matcher was made from.
    pub source: usize,
    /// The first match that passes the rule's check, as byte offsets into the text.
    pub start: usize,
    pub end: usize,
    /// How many matches there are in all.
    pub count: usize,
}

/// One pattern to compile, and the catalogue check to run on its matches, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub pattern: String,
    pub check: Option<Check>,
}

impl Source {
    /// A pattern with nothing run on its matches.
    #[must_use]
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            check: None,
        }
    }

    /// A catalogue pattern and its check.
    #[must_use]
    pub fn checked(pattern: impl Into<String>, check: Check) -> Self {
        Self {
            pattern: pattern.into(),
            check: Some(check),
        }
    }
}

/// Why a pattern is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// Nothing typed.
    Empty,
    /// It does not compile (or is too large); the reason is the regex crate's own sentence.
    Invalid(String),
    /// It matches the empty text, so it would match every text.
    MatchesEmpty,
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatternError::Empty => f.write_str("empty pattern"),
            PatternError::Invalid(why) => write!(f, "{why}"),
            PatternError::MatchesEmpty => f.write_str("pattern matches the empty text"),
        }
    }
}

impl std::error::Error for PatternError {}

fn build(pattern: &str) -> Result<Regex, PatternError> {
    RegexBuilder::new(pattern)
        .size_limit(SIZE_LIMIT)
        .build()
        .map_err(|e| PatternError::Invalid(e.to_string()))
}

/// The reason `pattern` cannot be a rule, if there is one: empty, not a regular expression, or a
/// pattern that matches the empty text.
///
/// # Errors
/// The first reason found, as a [`PatternError`].
pub fn check_pattern(pattern: &str) -> Result<(), PatternError> {
    let p = pattern.trim();
    if p.is_empty() {
        return Err(PatternError::Empty);
    }
    if build(p)?.is_match("") {
        return Err(PatternError::MatchesEmpty);
    }
    Ok(())
}

/// A pattern written `^…$`: it names the whole text, so the one-line limit does not apply.
fn anchored(pattern: &str) -> bool {
    pattern.starts_with('^') && pattern.ends_with('$') && !pattern.ends_with("\\$")
}

struct Slot {
    /// Position in the list the matcher was made from.
    source: usize,
    regex: Regex,
    check: Option<Check>,
    anchored: bool,
}

/// A list of patterns, each compiled once. A pattern that does not compile is skipped and kept
/// as an error ([`Matcher::error`]); the others still work. The patterns of a list are tried
/// together by one `RegexSet`; only a pattern the set says may match is looked at further, to
/// run its check or measure the match.
pub struct Matcher {
    set: Option<RegexSet>,
    slots: Vec<Slot>,
    errors: Vec<Option<PatternError>>,
}

impl Matcher {
    /// Compile `sources`. Patterns are trimmed; an empty one is an error and matches nothing.
    #[must_use]
    pub fn new(sources: &[Source]) -> Self {
        let mut slots = Vec::new();
        let mut errors = Vec::with_capacity(sources.len());
        for (i, s) in sources.iter().enumerate() {
            let p = s.pattern.trim();
            if p.is_empty() {
                errors.push(Some(PatternError::Empty));
                continue;
            }
            match build(p) {
                Ok(regex) => {
                    errors.push(None);
                    slots.push(Slot {
                        source: i,
                        regex,
                        check: s.check,
                        anchored: anchored(p),
                    });
                }
                Err(e) => errors.push(Some(e)),
            }
        }
        // All in one set. If the whole is too large for one, each is still asked on its own.
        let set = (!slots.is_empty())
            .then(|| {
                RegexSetBuilder::new(slots.iter().map(|s| s.regex.as_str()))
                    .size_limit(SIZE_LIMIT.saturating_mul(4))
                    .build()
                    .ok()
            })
            .flatten();
        Self { set, slots, errors }
    }

    /// How many patterns it was made from (the broken ones too).
    #[must_use]
    pub fn len(&self) -> usize {
        self.errors.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    /// Why pattern number `source` of the list is not in use, if it is not.
    #[must_use]
    pub fn error(&self, source: usize) -> Option<&PatternError> {
        self.errors.get(source).and_then(Option::as_ref)
    }

    /// Does any pattern match `text` in `scope`?
    #[must_use]
    pub fn is_match(&self, text: &str, scope: Scope) -> bool {
        self.first(text, scope).is_some()
    }

    /// The first pattern (by its place in the list) that matches `text` in `scope`.
    #[must_use]
    pub fn first(&self, text: &str, scope: Scope) -> Option<usize> {
        self.find(text, scope, true).first().copied()
    }

    /// Every pattern that matches `text` in `scope`, by place in the list.
    #[must_use]
    pub fn matching(&self, text: &str, scope: Scope) -> Vec<usize> {
        self.find(text, scope, false)
    }

    /// Every rule that finds something anywhere in `text`, with the first place and how many
    /// there are, by place in the list (the same answer as [`Matcher::matching`] with
    /// [`Scope::Anywhere`], plus where).
    #[must_use]
    pub fn found(&self, text: &str) -> Vec<Found> {
        let candidates: Vec<usize> = match &self.set {
            Some(set) => set.matches(text).iter().collect(),
            None => (0..self.slots.len())
                .filter(|&i| self.slots[i].regex.is_match(text))
                .collect(),
        };
        let mut out = Vec::new();
        for i in candidates {
            let slot = &self.slots[i];
            let mut first: Option<(usize, usize)> = None;
            let mut count = 0;
            for m in slot.regex.find_iter(text) {
                let end = match slot.check {
                    Some(c) => match c.verify(text, m.start(), m.end()) {
                        Some(end) => end,
                        None => continue,
                    },
                    None => m.end(),
                };
                first.get_or_insert((m.start(), end));
                count += 1;
            }
            if let Some((start, end)) = first {
                out.push(Found {
                    source: slot.source,
                    start,
                    end,
                    count,
                });
            }
        }
        out.sort_by_key(|f| f.source);
        out
    }

    fn find(&self, text: &str, scope: Scope, stop_at_first: bool) -> Vec<usize> {
        if self.slots.is_empty() {
            return Vec::new();
        }
        let whole = match scope {
            Scope::Copy => text.trim(),
            Scope::Anywhere => text,
        };
        let hay = match scope {
            Scope::Copy => window(whole),
            Scope::Anywhere => whole,
        };
        let candidates: Vec<usize> = match &self.set {
            Some(set) => set.matches(hay).iter().collect(),
            None => (0..self.slots.len())
                .filter(|&i| self.slots[i].regex.is_match(hay))
                .collect(),
        };
        let mut out = Vec::new();
        for i in candidates {
            let slot = &self.slots[i];
            if slot.holds(whole, hay, scope) {
                out.push(slot.source);
                if stop_at_first {
                    break;
                }
            }
        }
        out
    }
}

impl Slot {
    /// `regex` already matches `hay` somewhere. Does a match really count in `scope`?
    fn holds(&self, whole: &str, hay: &str, scope: Scope) -> bool {
        // `^…$` names the whole text: a copy longer than the window is not seen whole, and the
        // `$` would otherwise match where the window cuts it.
        if scope == Scope::Copy && self.anchored && hay.len() < whole.len() {
            return false;
        }
        if self.check.is_none() && (scope == Scope::Anywhere || self.anchored) {
            return true;
        }
        if scope == Scope::Copy && !self.anchored && whole.contains('\n') {
            return false;
        }
        // Counted once, not per match: a long one-line copy with many matches in its window
        // would otherwise be walked once for each of them.
        let total = if scope == Scope::Copy && !self.anchored {
            whole.chars().count()
        } else {
            0
        };
        self.regex.find_iter(hay).any(|m| {
            let end = match self.check {
                Some(c) => match c.verify(hay, m.start(), m.end()) {
                    Some(end) => end,
                    None => return false,
                },
                None => m.end(),
            };
            if scope == Scope::Anywhere || self.anchored {
                return true;
            }
            let inside = hay[m.start()..end].chars().count();
            total.saturating_sub(inside) <= COPY_OUTSIDE_CHARS
        })
    }
}

/// The first [`COPY_WINDOW_BYTES`] bytes of `text`, cut at a character.
fn window(text: &str) -> &str {
    if text.len() <= COPY_WINDOW_BYTES {
        return text;
    }
    let mut end = COPY_WINDOW_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
