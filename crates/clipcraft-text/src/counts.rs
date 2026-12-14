//! How long a text is (#426): the characters, words and lines shown in an item's Details.
//!
//! A character is what a person sees as one: a grapheme cluster (Unicode's rules), so an emoji
//! with a skin tone, a flag, a family, `é` written as `e` and a combining accent, and `\r\n` each
//! count once. A word is a run of anything but white space; a line ends at any line break
//! (`\n`, `\r\n`, a lone `\r`, and the Unicode line and paragraph separators).

use unicode_segmentation::UnicodeSegmentation as _;

/// The three counts of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub characters: usize,
    pub words: usize,
    pub lines: usize,
}

/// The counts of `text`. An empty text has none of anything; a text that is not empty has at
/// least one line, and one that ends in a line break has no extra empty line after it.
pub fn counts(text: &str) -> Counts {
    Counts {
        characters: characters(text),
        words: text.split_whitespace().count(),
        lines: crate::transform::split_lines(text).len(),
    }
}

fn characters(text: &str) -> usize {
    if text.is_ascii() {
        // Each ASCII byte is one cluster except that `\r\n` is a single one.
        let crlf = text.as_bytes().windows(2).filter(|w| *w == b"\r\n").count();
        text.len() - crlf
    } else {
        text.graphemes(true).count()
    }
}

#[cfg(test)]
mod tests;
