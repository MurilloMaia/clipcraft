//! Search and replace for "Paste as" (#425): plain text or a regular expression.
//!
//! The pair is a small value the app keeps (the last one used is offered again), so it is
//! serialisable. Nothing here changes an item: it works on the text that is about to be pasted.

use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

use super::TransformError;

/// The most memory a pattern may take to compile, so a huge pattern is refused, not run.
const PATTERN_LIMIT: usize = 1 << 20;

/// What to find and what to put in its place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Replace {
    pub find: String,
    pub with: String,
    /// `find` is a regular expression (Rust's `regex` syntax: linear time, no look-around) and
    /// `with` may use `$1`, `${name}` and `$$`; `^` and `$` match at every line, and `\n`, `\t`
    /// and `\\` in `with` are a line break, a tab and a backslash. Off: both are literal.
    pub regex: bool,
}

impl Replace {
    /// Does it have nothing to find? Then it changes nothing (a regular expression that matches
    /// the empty text would put `with` between every letter, which nobody wants).
    pub fn is_empty(&self) -> bool {
        self.find.is_empty()
    }

    /// The text with every match replaced. An invalid regular expression is an error whatever
    /// the text is; with no `find` the text comes back as it is.
    pub fn apply(&self, text: &str) -> Result<String, TransformError> {
        if self.is_empty() {
            return Ok(text.to_string());
        }
        if !self.regex {
            return Ok(text.replace(&self.find, &self.with));
        }
        let re = RegexBuilder::new(&self.find)
            .size_limit(PATTERN_LIMIT)
            .dfa_size_limit(PATTERN_LIMIT)
            .multi_line(true)
            .crlf(true)
            .build()
            .map_err(|e| TransformError::InvalidPattern {
                reason: short_reason(&e.to_string()),
            })?;
        Ok(re
            .replace_all(text, unescape(&self.with).as_str())
            .into_owned())
    }
}

/// The last line of a regex error that says what is wrong ("error: unclosed group").
fn short_reason(message: &str) -> String {
    let line = message
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    line.strip_prefix("error: ").unwrap_or(line).to_string()
}

/// `\n`, `\t` and `\\` of a replacement; any other backslash stays.
fn unescape(with: &str) -> String {
    let mut out = String::with_capacity(with.len());
    let mut chars = with.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('n') => {
                out.push('\n');
                chars.next();
            }
            Some('t') => {
                out.push('\t');
                chars.next();
            }
            Some('\\') => {
                out.push('\\');
                chars.next();
            }
            _ => out.push('\\'),
        }
    }
    out
}
