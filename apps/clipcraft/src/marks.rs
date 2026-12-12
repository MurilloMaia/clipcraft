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
mod tests;
