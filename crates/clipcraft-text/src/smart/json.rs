//! "Copy minified" for a text that is JSON (#226): the same document without the blanks between
//! its tokens. Nothing else changes: the order of the keys, the way each number is written
//! (`1.0`, `1E5`) and every string stay as they were.

use serde::de::IgnoredAny;

/// The largest text offered "Copy minified": the detail panel asks every frame, and a document
/// this size is checked in a few milliseconds.
const MAX_LEN: usize = 256 * 1024;

/// `text` without the white space outside its strings, if it is one JSON value; None when it is
/// not valid JSON. None, too, when it is already as small as it gets.
pub fn minify(text: &str) -> Option<String> {
    if text.len() > MAX_LEN {
        return None;
    }
    // The strict check first (serde_json reads a document, not a prefix), so what is cut below
    // is known to be JSON.
    serde_json::from_str::<IgnoredAny>(text).ok()?;
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\t' | '\n' | '\r') {
            out.push(c);
        }
    }
    (out != text).then_some(out)
}

#[cfg(test)]
mod tests;
