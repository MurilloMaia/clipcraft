//! See what is really in the text (#232): the spaces, tabs, line breaks and invisible
//! characters at the two ends of a copied text, drawn as quiet marks in rows and in the detail
//! panel when Settings → Appearance asks for it. Display only: the text itself is never changed,
//! and the marks are never put on the clipboard.
//!
//! Only the ends are marked. A space inside a line is a space; the question this answers is
//! "why does this paste with a blank line after it?".

use eframe::egui::{
    Color32, FontId,
    text::{LayoutJob, TextFormat},
};

/// A space.
pub const SPACE: char = '␣';
/// A tab.
pub const TAB: char = '⇥';
/// A line break (`\n`, `\r\n` or a lone `\r`).
pub const LINE: char = '↵';
/// A non-breaking space (and the other fixed-width spaces that never wrap).
pub const NBSP: char = '⍽';
/// A character with no width at all (zero-width space, joiner, word joiner, byte-order mark).
pub const ZERO_WIDTH: char = '∅';

/// The most marks one end shows; a longer run ends in "…".
pub const MAX_MARKS: usize = 12;

/// Is `c` drawn as nothing, or as blank space, so it can hide at the end of a text?
fn is_blank(c: char) -> bool {
    c.is_whitespace() || zero_width(c)
}

fn zero_width(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200D | 0x2060 | 0xFEFF | 0x180E)
}

/// The mark that stands for `c`, or None when `c` is not blank. (Code points are written as
/// numbers: these characters are never drawn themselves, only their marks are.)
pub fn mark_of(c: char) -> Option<char> {
    Some(match c {
        ' ' => SPACE,
        '\t' => TAB,
        '\n' | '\r' => LINE,
        c if matches!(c as u32, 0x0B | 0x0C | 0x85 | 0x2028 | 0x2029) => LINE,
        c if matches!(c as u32, 0xA0 | 0x2007 | 0x202F) => NBSP,
        c if zero_width(c) => ZERO_WIDTH,
        c if c.is_whitespace() => SPACE,
        _ => return None,
    })
}

/// A text cut into the blank run at its start, the rest, and the blank run at its end. A text
/// that is blank all through is all `lead`.
#[derive(Debug, PartialEq, Eq)]
pub struct Ends<'a> {
    pub lead: &'a str,
    pub body: &'a str,
    pub trail: &'a str,
}

impl Ends<'_> {
    /// Is there anything to mark?
    pub fn any(&self) -> bool {
        !self.lead.is_empty() || !self.trail.is_empty()
    }
}

pub fn split(text: &str) -> Ends<'_> {
    let body = text.trim_matches(is_blank);
    if body.is_empty() {
        return Ends {
            lead: text,
            body: "",
            trail: "",
        };
    }
    let start = text.len() - text.trim_start_matches(is_blank).len();
    let end = text.trim_end_matches(is_blank).len();
    Ends {
        lead: &text[..start],
        body: &text[start..end],
        trail: &text[end..],
    }
}

/// Does the text end with a line break (a newline, possibly after spaces)? A text of nothing but
/// blanks doesn't count.
pub fn ends_with_line_break(text: &str) -> bool {
    let e = split(text);
    e.trail.chars().any(|c| mark_of(c) == Some(LINE))
}

/// The marks for a blank run, `\r\n` as one line break, at most `MAX_MARKS` and then "…". With
/// `breaks`, each line mark is followed by the line break itself, so the text keeps its shape in
/// the detail panel; without it the marks run together on one line, for a row.
pub fn glyphs(run: &str, breaks: bool) -> String {
    let mut out = String::new();
    let mut shown = 0;
    let mut chars = run.chars().peekable();
    while let Some(c) = chars.next() {
        let Some(m) = mark_of(c) else { continue };
        if c == '\r' && chars.peek() == Some(&'\n') {
            continue; // the \n after it is the line break
        }
        if shown == MAX_MARKS {
            out.push('…');
            break;
        }
        out.push(m);
        if breaks && m == LINE {
            out.push('\n');
        }
        shown += 1;
    }
    out
}

/// `job` (the text between the ends) with the marks `lead` and `trail` (as `glyphs` made them)
/// in `color` around it, in the font of the text. The sections of `job` keep their own formats.
pub fn wrap_job(
    body: LayoutJob,
    lead: &str,
    trail: &str,
    font: &FontId,
    color: Color32,
) -> LayoutJob {
    let mut out = LayoutJob {
        wrap: body.wrap.clone(),
        halign: body.halign,
        justify: body.justify,
        ..LayoutJob::default()
    };
    let quiet = TextFormat::simple(font.clone(), color);
    if !lead.is_empty() {
        out.append(lead, 0.0, quiet.clone());
    }
    for s in &body.sections {
        let text = &body.text[s.byte_range.start.0..s.byte_range.end.0];
        out.append(text, s.leading_space, s.format.clone());
    }
    if !trail.is_empty() {
        out.append(trail, 0.0, quiet);
    }
    out
}

/// What a row draws before and after its title for the marks: the start's marks, and, for a
/// text of one line, the end's. (The title itself is the trimmed first line, as always.)
pub fn row_marks(text: &str) -> (String, String) {
    let e = split(text);
    if !e.any() {
        return (String::new(), String::new());
    }
    let single = e.body.lines().count() <= 1;
    let lead = glyphs(e.lead, false);
    let trail = if single {
        glyphs(e.trail, false)
    } else {
        String::new()
    };
    (lead, trail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_are_cut_off_and_the_middle_is_left_alone() {
        let e = split("  \tfoo bar\n baz \n\n");
        assert_eq!(e.lead, "  \t");
        assert_eq!(e.body, "foo bar\n baz");
        assert_eq!(e.trail, " \n\n");
        assert!(e.any());
        let plain = split("no blanks");
        assert_eq!((plain.lead, plain.body, plain.trail), ("", "no blanks", ""));
        assert!(!plain.any());
        // All blank: one run, never marked twice.
        let blank = split(" \n ");
        assert_eq!((blank.lead, blank.body, blank.trail), (" \n ", "", ""));
        let e = split("");
        assert_eq!((e.lead, e.body, e.trail), ("", "", ""));
        // Pieces always add up to the text.
        for t in ["a", " a", "a ", "\u{a0}a\u{200b}", "\r\na\r\n", "é \u{85}"] {
            let e = split(t);
            assert_eq!(format!("{}{}{}", e.lead, e.body, e.trail), t);
        }
    }

    #[test]
    fn every_kind_of_blank_has_its_mark() {
        assert_eq!(mark_of(' '), Some(SPACE));
        assert_eq!(mark_of('\t'), Some(TAB));
        assert_eq!(mark_of('\n'), Some(LINE));
        assert_eq!(mark_of('\r'), Some(LINE));
        assert_eq!(mark_of('\u{a0}'), Some(NBSP));
        assert_eq!(mark_of('\u{202f}'), Some(NBSP));
        assert_eq!(mark_of('\u{200b}'), Some(ZERO_WIDTH));
        assert_eq!(mark_of('\u{feff}'), Some(ZERO_WIDTH));
        assert_eq!(mark_of('\u{3000}'), Some(SPACE), "an ideographic space");
        assert_eq!(mark_of('a'), None);
        assert_eq!(mark_of('-'), None);
    }

    #[test]
    fn a_trailing_line_break_is_found() {
        assert!(ends_with_line_break("echo hi\n"));
        assert!(ends_with_line_break("echo hi\r\n"));
        assert!(ends_with_line_break("echo hi \n "));
        assert!(!ends_with_line_break("echo hi"));
        assert!(!ends_with_line_break("echo hi  "));
        assert!(!ends_with_line_break("a\nb"));
        assert!(!ends_with_line_break("\n"), "only blanks: nothing to end");
        assert!(!ends_with_line_break(""));
    }

    #[test]
    fn marks_run_together_in_a_row_and_keep_the_lines_in_the_detail() {
        assert_eq!(glyphs("  \t", false), "␣␣⇥");
        assert_eq!(glyphs(" \r\n\n", false), "␣↵↵", "CRLF is one line break");
        assert_eq!(glyphs(" \r\n\n", true), "␣↵\n↵\n");
        assert_eq!(glyphs("\u{a0}\u{200b}", false), "⍽∅");
        assert_eq!(glyphs("", true), "");
        let long = " ".repeat(30);
        let g = glyphs(&long, false);
        assert_eq!(g.chars().count(), MAX_MARKS + 1);
        assert!(g.ends_with('…'));
        // Exactly the cap: no "…".
        assert_eq!(
            glyphs(&" ".repeat(MAX_MARKS), false).chars().count(),
            MAX_MARKS
        );
    }

    #[test]
    fn a_row_marks_the_start_and_the_end_of_a_single_line() {
        assert_eq!(row_marks("  hello \n"), ("␣␣".into(), "␣↵".into()));
        assert_eq!(row_marks("hello"), (String::new(), String::new()));
        assert_eq!(row_marks("\thello"), ("⇥".into(), String::new()));
        // More than one line: the end belongs to the last line, which the row doesn't show.
        assert_eq!(row_marks(" a\nb \n"), ("␣".into(), String::new()));
    }

    #[test]
    fn wrapping_a_job_keeps_the_text_and_adds_only_the_marks() {
        let font = FontId::proportional(13.0);
        let body = LayoutJob::simple("foo".into(), font.clone(), Color32::WHITE, 100.0);
        let job = wrap_job(
            body,
            &glyphs("  ", true),
            &glyphs(" \n", true),
            &font,
            Color32::GRAY,
        );
        assert_eq!(job.text, "␣␣foo␣↵\n");
        assert_eq!(job.sections.len(), 3);
        let mid = &job.sections[1].byte_range;
        assert_eq!(&job.text[mid.start.0..mid.end.0], "foo");
        assert_eq!(job.sections[0].format.color, Color32::GRAY);
        assert_eq!(job.sections[1].format.color, Color32::WHITE);
        assert_eq!(job.sections[2].format.color, Color32::GRAY);
        // Sections cover the text exactly, in order.
        let mut at = 0;
        for s in &job.sections {
            assert_eq!(s.byte_range.start.0, at);
            at = s.byte_range.end.0;
        }
        assert_eq!(at, job.text.len());
        // Nothing to mark: the job is the body.
        let body = LayoutJob::simple("foo".into(), font.clone(), Color32::WHITE, 100.0);
        let same = wrap_job(body, "", "", &font, Color32::GRAY);
        assert_eq!(same.text, "foo");
        assert_eq!(same.sections.len(), 1);
    }
}
