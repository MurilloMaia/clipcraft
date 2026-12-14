//! Text transforms on paste (#224): "Paste as ▸" writes a text changed in one of a few fixed ways:
//! eight that change it (search and replace is #425) and five converters (Base64, URL escapes and
//! SHA-256, #426).
//!
//! Plain functions on text, the same on every system. A transform is applied when the text is
//! copied or pasted and never changes the item in History or the snippet: what is stored stays as
//! it was copied. Several items picked together are joined first and the transform is applied to
//! the joined text.
//!
//! The list is short and fixed on purpose (no custom transforms). Case changes use
//! the standard library's Unicode rules, so `ß` becomes `SS` in UPPER CASE (and stays `ß` in
//! lower case), `É` and `é` follow each other, and a Greek capital sigma at the end of a word
//! becomes `ς`. Line breaks of every kind (`\n`, `\r\n`, a lone `\r`, and the Unicode line and
//! paragraph separators) count as breaks where a transform talks about lines.

use serde::{Deserialize, Serialize};

mod convert;
mod replace;

pub use replace::Replace;

/// Why a text could not be changed. Nothing is pasted then, and the person is told why (the app
/// writes the words, in their language; `reason` is only the library's own, in English).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransformError {
    /// The regular expression of a search and replace does not build (or is too big).
    #[error("not a valid regular expression: {reason}")]
    InvalidPattern { reason: String },
    /// A Base64 decode got characters or a length Base64 does not have.
    #[error("not valid Base64")]
    InvalidBase64,
    /// A URL decode met a `%` that is not followed by two hexadecimal digits.
    #[error("a % that is not followed by two hexadecimal digits")]
    InvalidPercent,
    /// A decode gave bytes that are not text (not valid UTF-8): pasting them would be garbage.
    #[error("the decoded bytes are not text")]
    NotText,
}

/// The two headings of the "Paste as" list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// The text stays what it is, written differently or with something replaced.
    Change,
    /// The text becomes another representation of itself.
    Convert,
}

impl Group {
    pub const ALL: [Group; 2] = [Group::Change, Group::Convert];

    /// The heading's words (English; shown through `t`).
    pub fn label(self) -> &'static str {
        match self {
            Group::Change => "Change",
            Group::Convert => "Convert",
        }
    }
}

/// The ways to change a text as it is pasted. Order is the order of the menu until one is used:
/// then `ordered` puts the last one used first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Transform {
    /// No spaces or line breaks at either end.
    Trimmed,
    /// Line breaks become spaces.
    OneLine,
    Lower,
    Upper,
    /// The first letter of each word in capitals, the rest in small letters.
    Title,
    /// Lines with nothing (or only spaces) on them are removed.
    NoEmptyLines,
    /// Each line prefixed with "> ", as a reply quotes a message.
    Quoted,
    /// What the form asks for is replaced (#425): see [`Replace`]. The pair is not part of the
    /// transform: the caller keeps it and passes it to [`Transform::try_apply`].
    SearchReplace,
    /// The UTF-8 bytes as Base64 (standard alphabet, with padding).
    Base64Encode,
    /// Base64 back to text; refused when it is not Base64 or not text.
    Base64Decode,
    /// Every byte but `A-Z a-z 0-9 - . _ ~` as `%XX`.
    UrlEncode,
    /// `%XX` back to bytes, read as text; refused when a `%` is broken or the bytes are not text.
    UrlDecode,
    /// The SHA-256 of the UTF-8 bytes, as 64 lowercase hexadecimal digits.
    Sha256,
}

impl Transform {
    /// In menu order: the group "Change", then the group "Convert".
    pub const ALL: [Transform; 13] = [
        Transform::Trimmed,
        Transform::OneLine,
        Transform::Lower,
        Transform::Upper,
        Transform::Title,
        Transform::NoEmptyLines,
        Transform::Quoted,
        Transform::SearchReplace,
        Transform::Base64Encode,
        Transform::Base64Decode,
        Transform::UrlEncode,
        Transform::UrlDecode,
        Transform::Sha256,
    ];

    /// The menu's words (English; shown through `t`).
    pub fn label(self) -> &'static str {
        match self {
            Transform::Trimmed => "Trimmed",
            Transform::OneLine => "One line",
            Transform::Lower => "lower case",
            Transform::Upper => "UPPER CASE",
            Transform::Title => "Title Case",
            Transform::NoEmptyLines => "Without empty lines",
            Transform::Quoted => "Quoted",
            Transform::SearchReplace => "Search and replace…",
            Transform::Base64Encode => "Base64 encode",
            Transform::Base64Decode => "Base64 decode",
            Transform::UrlEncode => "URL encode",
            Transform::UrlDecode => "URL decode",
            Transform::Sha256 => "SHA-256 (hex)",
        }
    }

    /// The heading it is listed under.
    pub fn group(self) -> Group {
        match self {
            Transform::Base64Encode
            | Transform::Base64Decode
            | Transform::UrlEncode
            | Transform::UrlDecode
            | Transform::Sha256 => Group::Convert,
            _ => Group::Change,
        }
    }

    /// The letter that chooses it once the "Paste as" list is open. One per transform, none twice.
    pub fn letter(self) -> char {
        match self {
            Transform::Trimmed => 'T',
            Transform::OneLine => 'O',
            Transform::Lower => 'L',
            Transform::Upper => 'U',
            Transform::Title => 'C',
            Transform::NoEmptyLines => 'E',
            Transform::Quoted => 'Q',
            Transform::SearchReplace => 'R',
            Transform::Base64Encode => 'B',
            Transform::Base64Decode => 'D',
            Transform::UrlEncode => 'W',
            Transform::UrlDecode => 'X',
            Transform::Sha256 => 'H',
        }
    }

    /// The text, changed. `replace` is the pair of [`Transform::SearchReplace`] and ignored by the
    /// others. An error means there is nothing to paste: a decode never gives back a guess.
    pub fn try_apply(self, text: &str, replace: &Replace) -> Result<String, TransformError> {
        Ok(match self {
            Transform::Trimmed => text.trim().to_string(),
            Transform::OneLine => one_line(text),
            Transform::Lower => text.to_lowercase(),
            Transform::Upper => text.to_uppercase(),
            Transform::Title => title_case(text),
            Transform::NoEmptyLines => without_empty_lines(text),
            Transform::Quoted => quoted(text),
            Transform::SearchReplace => return replace.apply(text),
            Transform::Base64Encode => convert::base64_encode(text),
            Transform::Base64Decode => return convert::base64_decode(text),
            Transform::UrlEncode => convert::url_encode(text),
            Transform::UrlDecode => return convert::url_decode(text),
            Transform::Sha256 => convert::sha256_hex(text),
        })
    }
}

/// The transforms in the order to offer them: the one used last first (when there is one), then
/// the others in their fixed order.
pub fn ordered(last: Option<Transform>) -> Vec<Transform> {
    let mut out: Vec<Transform> = Vec::with_capacity(Transform::ALL.len());
    out.extend(last);
    out.extend(Transform::ALL.into_iter().filter(|t| Some(*t) != last));
    out
}

/// One row of the "Paste as" list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Heading(Group),
    Item(Transform),
}

/// The rows of the list: the transform used last (when there is one) on top, where the first key
/// takes it, then each heading with the others of its group, in their fixed order. A group
/// with nothing left under it has no heading.
pub fn rows(last: Option<Transform>) -> Vec<Row> {
    let mut out: Vec<Row> = last.into_iter().map(Row::Item).collect();
    for group in Group::ALL {
        let items: Vec<Transform> = Transform::ALL
            .into_iter()
            .filter(|t| t.group() == group && Some(*t) != last)
            .collect();
        if !items.is_empty() {
            out.push(Row::Heading(group));
            out.extend(items.into_iter().map(Row::Item));
        }
    }
    out
}

/// Is `c` a line break? (`\n`, `\r`, next line, line and paragraph separators.)
fn is_break(c: char) -> bool {
    matches!(c as u32, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029)
}

/// The lines of a text, split at every kind of line break (`\r\n` is one). The last line is
/// there even when empty only if the text does not end in a break, as `str::lines` does.
pub(crate) fn split_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !is_break(c) {
            continue;
        }
        out.push(&text[start..i]);
        start = i + c.len_utf8();
        if c == '\r'
            && let Some(&(_, '\n')) = chars.peek()
        {
            chars.next();
            start += 1;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Every line break (and the spaces around it) becomes one space; empty lines vanish and the ends
/// are trimmed. Spaces inside a line are left alone.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in split_lines(text) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
    }
    out
}

/// Pieces of a text with their line endings kept: `"a\r\nb"` gives `"a\r\n"`, `"b"`.
fn lines_with_endings(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !is_break(c) {
            continue;
        }
        let mut end = i + c.len_utf8();
        if c == '\r'
            && let Some(&(_, '\n')) = chars.peek()
        {
            chars.next();
            end += 1;
        }
        out.push(&text[start..end]);
        start = end;
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Lines with nothing on them, or only spaces, are removed. The other lines keep their own line
/// endings. A text with nothing but empty lines becomes an empty text.
fn without_empty_lines(text: &str) -> String {
    lines_with_endings(text)
        .into_iter()
        .filter(|l| !l.trim().is_empty())
        .collect()
}

/// Each line starts with "> ". An empty line gets ">" alone (no space left at the end of a line,
/// as mail programs quote). A break at the very end does not start another quoted line.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8 + 2);
    for l in lines_with_endings(text) {
        let body = l.trim_end_matches(is_break);
        if body.is_empty() {
            out.push('>');
        } else {
            out.push_str("> ");
        }
        out.push_str(l);
    }
    out
}

/// The first letter of each word in capitals, the rest in small letters. A word is a run of
/// letters and digits; an apostrophe between two letters stays inside it (`don't` is one word),
/// and so does a combining mark. `ß` becomes `Ss` at the start of a word, as Unicode's title case
/// has it. The rest of a word goes through `str::to_lowercase`, which ends a Greek word in `ς`.
fn title_case(text: &str) -> String {
    fn flush(word: &mut String, out: &mut String) {
        let mut cs = word.chars();
        if let Some(first) = cs.next() {
            if first == 'ß' {
                out.push_str("Ss");
            } else {
                out.extend(first.to_uppercase());
            }
            out.push_str(&cs.as_str().to_lowercase());
        }
        word.clear();
    }
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let joins = matches!(c, '\'' | '\u{2019}')
            && !word.is_empty()
            && chars.peek().is_some_and(|n| n.is_alphabetic());
        if c.is_alphanumeric() || joins || (!word.is_empty() && is_mark(c)) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A combining mark (accents written as separate characters): it belongs to the letter before it.
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

#[cfg(test)]
mod tests;
