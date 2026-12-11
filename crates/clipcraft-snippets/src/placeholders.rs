//! What a snippet's text may hold between braces, and what it becomes when it is pasted (#225).
//!
//! | Placeholder            | Becomes                                                          |
//! |------------------------|------------------------------------------------------------------|
//! | `{date}` `{time}`      | Today's date (2026-11-25) or the time (14:05), local             |
//! | `{date:long}`          | 25 November 2026 (in the language of the app); `short`, `iso`    |
//! | `{time:long}`          | 14:05:09; `short` is the default, `iso` is like `long`           |
//! | `{date+7d}` `{date-1m}`| A day, week (`w`), month (`m`) or year (`y`) away; with a format |
//! | `{time+2h}` `{time-30m}`| Hours (`h`) or minutes (`m`) away                                |
//! | `{clipboard}`          | The text on the clipboard                                        |
//! | `{selection}`          | The text selected in the app that was in front (#375)           |
//! | `{ask:Label}`          | What you type for "Label" in the small sheet before pasting      |
//! | `{cursor}`             | Nothing: after pasting, the caret goes back to this point        |
//! | `{{`                   | One literal `{`                                                  |
//!
//! Anything else between braces is left as it is written, so a snippet with `{name}` or a
//! shell's `${HOME}` pastes unchanged. The text is read once, left to right: what a
//! placeholder becomes (the clipboard, an answer) is never read for placeholders again.
//!
//! Snippets written before #225 (`{date}`, `{time}`, `{clipboard}`) expand exactly as they
//! did; the one change is that `{{` is now a literal `{`.

use jiff::civil::DateTime;
use unicode_segmentation::UnicodeSegmentation;

/// The most the caret is sent back: a text with more after `{cursor}` is pasted and the caret
/// left at its end, rather than hundreds of key presses into someone else's app.
pub const MAX_BACK: usize = 400;

/// What a snippet is expanded with.
pub struct Env<'a> {
    /// The text on the clipboard now (`{clipboard}`); nothing when it holds no text.
    pub clipboard: Option<&'a str>,
    /// The text selected in the app that was in front when the snippet was chosen
    /// (`{selection}`, #375); nothing when none was found or the person's rules forbid reading
    /// it. Only the person's own paste fills it: what an AI tool renders never has one.
    pub selection: Option<&'a str>,
    /// Local date and time now. `None` when they can't be told: `{date}` and `{time}` then stay
    /// as written.
    pub now: Option<DateTime>,
    /// What was typed for each `{ask:Label}`: (label, value). A label with no answer is empty.
    pub answers: &'a [(String, String)],
}

/// A snippet's text, expanded.
#[derive(Debug, PartialEq, Eq)]
pub struct Expanded {
    pub text: String,
    /// Where `{cursor}` was: how many characters (grapheme clusters, as a caret steps over
    /// them) come after it. `None` without a `{cursor}`; only the first one counts, the others
    /// are dropped.
    pub back: Option<usize>,
}

/// A piece of a snippet's text.
#[derive(Debug, PartialEq, Eq)]
enum Part {
    /// Text to paste as it is (also an unknown `{name}`).
    Text(String),
    Clipboard,
    Selection,
    Cursor,
    Ask(String),
    When {
        time: bool,
        offset: Option<(i64, Unit)>,
        format: Format,
        /// As written, for when the date can't be told.
        raw: String,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Format {
    /// `{date}` is 2026-11-25, `{time}` is 14:05.
    Default,
    Short,
    Long,
    Iso,
}

/// Read a snippet's text into its pieces.
fn parse(content: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut rest = content;
    while let Some(i) = rest.find('{') {
        text.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        // `{{` writes one brace, but only in front of a placeholder that would otherwise be
        // filled in (`{{date}` is the text `{date}`): any other `{{` is text as written, so
        // Mustache, Handlebars, Jinja, Vue and GitHub Actions templates paste unchanged.
        if let Some(plain) = after.strip_prefix('{') {
            let known = plain
                .find('}')
                .map(|j| &plain[..j])
                .filter(|b| !b.contains(['{', '\n', '\r']))
                .is_some_and(|b| parse_body(b, "").is_some());
            text.push('{');
            rest = if known { plain } else { after };
            continue;
        }
        // A placeholder: up to the next `}`, with no other `{` or line break in it.
        let body = after
            .find('}')
            .map(|j| &after[..j])
            .filter(|b| !b.contains(['{', '\n', '\r']));
        let Some(body) = body else {
            text.push('{');
            rest = after;
            continue;
        };
        let raw = &rest[i..i + body.len() + 2];
        match parse_body(body, raw) {
            Some(part) => {
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text)));
                }
                parts.push(part);
            }
            None => text.push_str(raw),
        }
        rest = &after[body.len() + 1..];
    }
    text.push_str(rest);
    if !text.is_empty() {
        parts.push(Part::Text(text));
    }
    parts
}

/// What is between the braces, if ClipCraft knows it.
fn parse_body(body: &str, raw: &str) -> Option<Part> {
    match body {
        "clipboard" => return Some(Part::Clipboard),
        "selection" => return Some(Part::Selection),
        "cursor" => return Some(Part::Cursor),
        _ => {}
    }
    if let Some(label) = body.strip_prefix("ask:") {
        let label = label.trim();
        return (!label.is_empty()).then(|| Part::Ask(label.to_string()));
    }
    let (time, rest) = if let Some(r) = body.strip_prefix("date") {
        (false, r)
    } else {
        (true, body.strip_prefix("time")?)
    };
    // [+-N unit] [:format]
    let (offset_text, format_text) = match rest.split_once(':') {
        Some((o, f)) => (o, Some(f)),
        None => (rest, None),
    };
    let offset = if offset_text.is_empty() {
        None
    } else {
        Some(parse_offset(offset_text, time)?)
    };
    let format = match format_text.map(|f| f.trim().to_ascii_lowercase()) {
        None => Format::Default,
        Some(f) => match f.as_str() {
            "short" => Format::Short,
            "long" => Format::Long,
            "iso" => Format::Iso,
            _ => return None,
        },
    };
    Some(Part::When {
        time,
        offset,
        format,
        raw: raw.to_string(),
    })
}

/// `+7d`, `-1m`: a sign, up to five digits and a unit that fits (days, weeks, months and years
/// for a date; hours and minutes for a time).
fn parse_offset(text: &str, time: bool) -> Option<(i64, Unit)> {
    let sign = match text.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let body = &text[1..];
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 5 {
        return None;
    }
    let n: i64 = body[..digits].parse().ok()?;
    let unit = match (time, &body[digits..]) {
        (false, "d") => Unit::Day,
        (false, "w") => Unit::Week,
        (false, "m") => Unit::Month,
        (false, "y") => Unit::Year,
        (true, "h") => Unit::Hour,
        (true, "m") => Unit::Minute,
        _ => return None,
    };
    Some((sign * n, unit))
}

/// `now` moved by `n` of `unit`; `None` when that is outside the years jiff covers.
fn shifted(now: DateTime, n: i64, unit: Unit) -> Option<DateTime> {
    use jiff::Span;
    let span = match unit {
        Unit::Minute => Span::new().try_minutes(n),
        Unit::Hour => Span::new().try_hours(n),
        Unit::Day => Span::new().try_days(n),
        Unit::Week => Span::new().try_weeks(n),
        Unit::Month => Span::new().try_months(n),
        Unit::Year => Span::new().try_years(n),
    }
    .ok()?;
    now.checked_add(span).ok()
}

/// A date or time placeholder, written out.
fn when_text(
    now: DateTime,
    time: bool,
    offset: Option<(i64, Unit)>,
    format: Format,
) -> Option<String> {
    let at = match offset {
        Some((n, unit)) => shifted(now, n, unit)?,
        None => now,
    };
    Some(if time {
        match format {
            Format::Default | Format::Short => clipcraft_model::dates::hm(at),
            Format::Long | Format::Iso => {
                format!("{}:{:02}", clipcraft_model::dates::hm(at), at.second())
            }
        }
    } else {
        match format {
            Format::Default | Format::Iso => clipcraft_model::dates::ymd(at.date()),
            Format::Short => clipcraft_model::dates::day_month_year(at.date()),
            Format::Long => clipcraft_model::dates::day_month_year_long(at.date()),
        }
    })
}

/// The `{ask:Label}` labels of a snippet, each once, in the order they first appear (the
/// fields of the sheet shown before pasting). Two with the same label are one field.
pub fn asks(content: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parse(content) {
        if let Part::Ask(label) = part
            && !out.contains(&label)
        {
            out.push(label);
        }
    }
    out
}

/// Whether a snippet has a `{selection}` to fill in: only then is the selection of the app in
/// front read at all (#375).
pub fn uses_selection(content: &str) -> bool {
    parse(content).iter().any(|p| matches!(p, Part::Selection))
}

/// Whether a snippet has a `{clipboard}` to fill in: what it pastes then holds whatever was on
/// the clipboard, which decides whether the paste may be kept in the history (#373).
pub fn uses_clipboard(content: &str) -> bool {
    parse(content).iter().any(|p| matches!(p, Part::Clipboard))
}

/// Fill in a snippet.
pub fn expand(content: &str, env: &Env) -> Expanded {
    let mut text = String::new();
    let mut cursor_at = None;
    for part in parse(content) {
        match part {
            Part::Text(t) => text.push_str(&t),
            Part::Clipboard => text.push_str(env.clipboard.unwrap_or("")),
            Part::Selection => text.push_str(env.selection.unwrap_or("")),
            Part::Cursor => {
                cursor_at.get_or_insert(text.len());
            }
            Part::Ask(label) => {
                if let Some((_, value)) = env.answers.iter().find(|(l, _)| *l == label) {
                    text.push_str(value);
                }
            }
            Part::When {
                time,
                offset,
                format,
                raw,
            } => match env.now.and_then(|now| when_text(now, time, offset, format)) {
                Some(t) => text.push_str(&t),
                None => text.push_str(&raw),
            },
        }
    }
    let back = cursor_at.map(|at| text[at..].graphemes(true).count());
    Expanded { text, back }
}

/// A snippet filled in for a program that is not the person (an AI tool, #315), and what could
/// not be filled.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub expanded: Expanded,
    /// The `{ask:Label}` labels that got no answer, once each, in the order they appear.
    pub unanswered: Vec<String>,
    /// `{clipboard}` was left as written: the environment has no clipboard to give.
    pub clipboard_left: bool,
}

/// Like [`expand`], but nothing is silently emptied: an `{ask:Label}` with no answer, and a
/// `{clipboard}` when `env.clipboard` is `None`, stay as written in the text and are reported.
/// ([`expand`] fills the first with nothing and the second with nothing, which is right for the
/// person pasting and wrong for a program that should be told what it still has to supply.)
pub fn expand_reporting(content: &str, env: &Env) -> Report {
    let mut text = String::new();
    let mut cursor_at = None;
    let mut unanswered: Vec<String> = Vec::new();
    let mut clipboard_left = false;
    for part in parse(content) {
        match part {
            Part::Text(t) => text.push_str(&t),
            Part::Clipboard => match env.clipboard {
                Some(c) => text.push_str(c),
                None => {
                    clipboard_left = true;
                    text.push_str("{clipboard}");
                }
            },
            // An AI tool never gets the person's selection: it is empty there, not reported
            // as missing, because the tool can't supply it.
            Part::Selection => text.push_str(env.selection.unwrap_or("")),
            Part::Cursor => {
                cursor_at.get_or_insert(text.len());
            }
            Part::Ask(label) => match env.answers.iter().find(|(l, _)| *l == label) {
                Some((_, value)) => text.push_str(value),
                None => {
                    text.push_str(&format!("{{ask:{label}}}"));
                    if !unanswered.contains(&label) {
                        unanswered.push(label);
                    }
                }
            },
            Part::When {
                time,
                offset,
                format,
                raw,
            } => match env.now.and_then(|now| when_text(now, time, offset, format)) {
                Some(t) => text.push_str(&t),
                None => text.push_str(&raw),
            },
        }
    }
    let back = cursor_at.map(|at| text[at..].graphemes(true).count());
    Report {
        expanded: Expanded { text, back },
        unanswered,
        clipboard_left,
    }
}

/// How many presses of the left arrow take the caret back after pasting `joined`, which is
/// the snippets `texts` joined with `sep`, when snippet `i` holds the `{cursor}` that is
/// `back_in` characters from its own end: those, and the separator and snippets after it.
pub fn back_in_joined(texts: &[String], sep: &str, i: usize, back_in: usize) -> usize {
    let after: usize = texts
        .iter()
        .skip(i + 1)
        .map(|t| sep.graphemes(true).count() + t.graphemes(true).count())
        .sum();
    back_in + after
}

/// Is a caret move of `back` characters worth sending? (`None` or too far: no.)
pub fn usable_back(back: Option<usize>) -> usize {
    match back {
        Some(n) if n <= MAX_BACK => n,
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
