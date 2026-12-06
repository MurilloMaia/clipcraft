//! Text transforms on paste (#224): "Paste as ▸" writes a text changed in one of seven fixed ways.
//!
//! Plain functions on text, the same on every system. A transform is applied when the text is
//! copied or pasted and never changes the item in History or the snippet: what is stored stays as
//! it was copied. Several items picked together are joined first and the transform is applied to
//! the joined text.
//!
//! The list is short and fixed on purpose (no custom transforms, no menu bloat). Case changes use
//! the standard library's Unicode rules, so `ß` becomes `SS` in UPPER CASE (and stays `ß` in
//! lower case), `É` and `é` follow each other, and a Greek capital sigma at the end of a word
//! becomes `ς`. Line breaks of every kind (`\n`, `\r\n`, a lone `\r`, and the Unicode line and
//! paragraph separators) count as breaks where a transform talks about lines.

use serde::{Deserialize, Serialize};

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
}

impl Transform {
    pub const ALL: [Transform; 7] = [
        Transform::Trimmed,
        Transform::OneLine,
        Transform::Lower,
        Transform::Upper,
        Transform::Title,
        Transform::NoEmptyLines,
        Transform::Quoted,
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
        }
    }

    /// The text, changed.
    pub fn apply(self, text: &str) -> String {
        match self {
            Transform::Trimmed => text.trim().to_string(),
            Transform::OneLine => one_line(text),
            Transform::Lower => text.to_lowercase(),
            Transform::Upper => text.to_uppercase(),
            Transform::Title => title_case(text),
            Transform::NoEmptyLines => without_empty_lines(text),
            Transform::Quoted => quoted(text),
        }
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

/// Is `c` a line break? (`\n`, `\r`, next line, line and paragraph separators.)
fn is_break(c: char) -> bool {
    matches!(c as u32, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029)
}

/// The lines of a text, split at every kind of line break (`\r\n` is one). The last line is
/// there even when empty only if the text does not end in a break, as `str::lines` does.
fn split_lines(text: &str) -> Vec<&str> {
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
mod tests {
    use super::*;
    use Transform::*;
    use eframe::egui;

    #[test]
    fn trimmed_removes_spaces_and_breaks_at_the_ends_only() {
        assert_eq!(Trimmed.apply("  \n\t hello  world \r\n "), "hello  world");
        assert_eq!(Trimmed.apply("já está"), "já está");
        // Other kinds of space count too: no-break space, ideographic space.
        assert_eq!(Trimmed.apply("\u{a0}\u{3000}olá\u{3000}"), "olá");
        assert_eq!(Trimmed.apply("   "), "");
        assert_eq!(Trimmed.apply(""), "");
    }

    #[test]
    fn one_line_turns_breaks_into_single_spaces() {
        assert_eq!(OneLine.apply("a\nb"), "a b");
        assert_eq!(
            OneLine.apply("a\r\nb\rc\u{2028}d\u{2029}e\u{85}f"),
            "a b c d e f"
        );
        // Empty lines and the spaces around a break vanish; the ends are trimmed.
        assert_eq!(OneLine.apply("\n  a  \n\n  b\n"), "a b");
        // Spaces inside a line stay as they are.
        assert_eq!(OneLine.apply("a  b\nc"), "a  b c");
        assert_eq!(OneLine.apply("\n\r\n"), "");
        assert_eq!(OneLine.apply(""), "");
        assert_eq!(OneLine.apply("só uma"), "só uma");
    }

    #[test]
    fn lower_and_upper_follow_unicode() {
        assert_eq!(Lower.apply("ÁÉÍ ÕÇ Ação"), "áéí õç ação");
        assert_eq!(Upper.apply("áéí õç ação"), "ÁÉÍ ÕÇ AÇÃO");
        // German ß: capital form is SS; lower case keeps ß and turns ẞ into ß.
        assert_eq!(Upper.apply("Straße"), "STRASSE");
        assert_eq!(Lower.apply("STRASSE"), "strasse");
        assert_eq!(Lower.apply("Straße ẞ"), "straße ß");
        // A final sigma is written ς by the standard library.
        assert_eq!(Lower.apply("ΟΔΥΣΣΕΥΣ"), "οδυσσευς");
        // Letters without case, digits, emoji and Japanese are not touched.
        assert_eq!(Upper.apply("日本語 123 😀"), "日本語 123 😀");
        assert_eq!(Lower.apply("日本語 123 😀"), "日本語 123 😀");
    }

    #[test]
    fn title_case_capitalises_each_word() {
        assert_eq!(Title.apply("hello wORLD"), "Hello World");
        assert_eq!(Title.apply("o RATO roeu a roupa"), "O Rato Roeu A Roupa");
        // Accents and cedilla.
        assert_eq!(Title.apply("ação ÉPICA ñandú"), "Ação Épica Ñandú");
        // An apostrophe between letters stays inside the word.
        assert_eq!(
            Title.apply("don't STOP, it’s fine"),
            "Don't Stop, It’s Fine"
        );
        // Hyphens, slashes and digits start or continue words as one would expect.
        assert_eq!(Title.apply("well-known a/b 3rd"), "Well-Known A/B 3rd");
        // A quote around a word is not part of it.
        assert_eq!(Title.apply("'quoted' word"), "'Quoted' Word");
        // German ß at the start of a word is Ss; inside a word it stays.
        assert_eq!(Title.apply("ßtraße STRAßE"), "Sstraße Straße");
        // Letters decomposed with a combining accent stay together.
        assert_eq!(Title.apply("e\u{301}cole"), "E\u{301}cole");
        // Line breaks keep their place and start a new word.
        assert_eq!(Title.apply("a b\nc d\r\ne"), "A B\nC D\r\nE");
        assert_eq!(Title.apply(""), "");
        assert_eq!(Title.apply("日本語"), "日本語");
        assert_eq!(Title.apply("ΟΔΥΣΣΕΥΣ"), "Οδυσσευς");
    }

    #[test]
    fn without_empty_lines_keeps_the_rest_as_it_was() {
        assert_eq!(NoEmptyLines.apply("a\n\nb\n\n\nc"), "a\nb\nc");
        // Lines with only spaces are empty too.
        assert_eq!(NoEmptyLines.apply("a\n  \t\nb"), "a\nb");
        // Each kept line keeps its own ending.
        assert_eq!(NoEmptyLines.apply("a\r\n\r\nb\r\n"), "a\r\nb\r\n");
        // The indentation of kept lines is not touched.
        assert_eq!(NoEmptyLines.apply("  a\n\n    b"), "  a\n    b");
        assert_eq!(NoEmptyLines.apply("\n\n\n"), "");
        assert_eq!(NoEmptyLines.apply(""), "");
        assert_eq!(NoEmptyLines.apply("sem quebras"), "sem quebras");
    }

    #[test]
    fn quoted_prefixes_each_line() {
        assert_eq!(Quoted.apply("a\nb"), "> a\n> b");
        assert_eq!(Quoted.apply("a\r\nb\r\n"), "> a\r\n> b\r\n");
        // An empty line gets the mark without a space after it; a break at the end starts nothing.
        assert_eq!(Quoted.apply("a\n\nb\n"), "> a\n>\n> b\n");
        assert_eq!(Quoted.apply("\n"), ">\n");
        assert_eq!(Quoted.apply("olá, mundo"), "> olá, mundo");
        assert_eq!(Quoted.apply(""), "");
        // Quoting twice quotes the quote.
        assert_eq!(Quoted.apply(&Quoted.apply("a")), "> > a");
    }

    #[test]
    fn splitting_handles_every_kind_of_break() {
        assert_eq!(split_lines("a\r\nb\rc\nd"), ["a", "b", "c", "d"]);
        assert_eq!(split_lines("a\n"), ["a"]);
        assert_eq!(split_lines("\n"), [""]);
        assert_eq!(split_lines(""), Vec::<&str>::new());
        assert_eq!(lines_with_endings("a\r\nb\rc"), ["a\r\n", "b\r", "c"]);
        assert_eq!(lines_with_endings("a\r\r\nb"), ["a\r", "\r\n", "b"]);
        // Putting the pieces back gives the text again.
        let t = "x\r\n\ny\u{2028}z\n";
        assert_eq!(lines_with_endings(t).concat(), t);
    }

    #[test]
    fn nothing_is_lost_or_added_on_empty_and_long_text() {
        for t in Transform::ALL {
            assert_eq!(t.apply(""), "", "{t:?}");
        }
        // A very long text (a million letters in a few lines) works in one go and keeps its size
        // where the transform doesn't change it.
        let line = "linha com acentuação e ß ";
        let long = line.repeat(40_000) + "\n\n" + &line.repeat(1_000);
        assert!(long.len() > 1_000_000);
        assert_eq!(Trimmed.apply(&long).len(), long.trim().len());
        assert_eq!(NoEmptyLines.apply(&long).len(), long.len() - 1);
        assert_eq!(Quoted.apply(&long).matches("> ").count(), 2);
        assert!(OneLine.apply(&long).len() > 1_000_000);
        assert_eq!(Lower.apply(&long).chars().count(), long.chars().count());
        assert_eq!(Upper.apply(&long).matches("SS").count(), 41_000);
        assert!(Title.apply(&long).starts_with("Linha Com Acentuação E Ss "));
        // Many short lines.
        let many = "a\n".repeat(200_000);
        assert_eq!(Quoted.apply(&many).lines().count(), 200_000);
        assert_eq!(OneLine.apply(&many).split(' ').count(), 200_000);
    }

    #[test]
    fn running_a_transform_twice_changes_nothing_more_where_it_should() {
        let t = "  Olá,\n\n  MUNDO ß  \n";
        for x in [Trimmed, OneLine, Lower, Upper, NoEmptyLines, Title] {
            let once = x.apply(t);
            assert_eq!(x.apply(&once), once, "{x:?}");
        }
    }

    #[test]
    fn letters_are_one_per_transform_and_are_keys() {
        let mut seen = std::collections::HashSet::new();
        for t in Transform::ALL {
            assert!(seen.insert(t.letter()), "{t:?} shares its letter");
            // Each letter is a key egui knows by name.
            assert!(egui::Key::from_name(&t.letter().to_string()).is_some());
        }
    }

    #[test]
    fn the_last_one_used_is_offered_first() {
        assert_eq!(ordered(None), Transform::ALL.to_vec());
        let o = ordered(Some(Quoted));
        assert_eq!(o.len(), 7);
        assert_eq!(o[0], Quoted);
        assert_eq!(o[1], Trimmed);
        assert_eq!(o.iter().filter(|t| **t == Quoted).count(), 1);
        assert_eq!(ordered(Some(Trimmed)), Transform::ALL.to_vec());
    }

    #[test]
    fn a_saved_choice_reads_back() {
        let s = serde_json::to_string(&Some(Title)).unwrap();
        assert_eq!(
            serde_json::from_str::<Option<Transform>>(&s).unwrap(),
            Some(Title)
        );
    }
}
