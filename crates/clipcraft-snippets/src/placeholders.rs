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
mod tests {
    #[test]
    fn a_report_leaves_what_it_could_not_fill_as_written_and_says_so() {
        let answers = [("Name".to_string(), "Ana".to_string())];
        let env = |clipboard| Env {
            clipboard,
            selection: None,
            now: None,
            answers: &answers,
        };
        let text = "Hi {ask:Name}, order {ask:Order} and {ask:Order}: {clipboard}{cursor}!";
        let r = expand_reporting(text, &env(None));
        assert_eq!(
            r.expanded.text,
            "Hi Ana, order {ask:Order} and {ask:Order}: {clipboard}!"
        );
        assert_eq!(r.unanswered, vec!["Order".to_string()]);
        assert!(r.clipboard_left);
        assert_eq!(r.expanded.back, Some(1));
        // With a clipboard there is nothing left on that side; the answer's own braces are text.
        let r = expand_reporting("{clipboard}|{ask:Name}", &env(Some("{ask:Order}")));
        assert_eq!(r.expanded.text, "{ask:Order}|Ana");
        assert!(r.unanswered.is_empty() && !r.clipboard_left);
        // Without any placeholder it is the text, and nothing is reported.
        let r = expand_reporting("plain ${HOME} {{x}}", &env(None));
        assert_eq!(r.expanded.text, "plain ${HOME} {{x}}");
        assert!(r.unanswered.is_empty() && !r.clipboard_left);
    }

    use super::*;

    fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8, s: i8) -> DateTime {
        DateTime::new(y, mo, d, h, mi, s, 0).unwrap()
    }

    fn env<'a>(
        clipboard: Option<&'a str>,
        now: Option<DateTime>,
        answers: &'a [(String, String)],
    ) -> Env<'a> {
        Env {
            clipboard,
            selection: None,
            now,
            answers,
        }
    }

    fn with_selection(content: &str, selection: Option<&str>) -> Expanded {
        let env = Env {
            selection,
            ..env(Some("CLIP"), None, &[])
        };
        expand(content, &env)
    }

    #[test]
    fn selection_is_filled_from_the_environment_and_is_text() {
        let got = with_selection("> {selection}{cursor} <{selection}", Some("a {date} b"));
        assert_eq!(got.text, "> a {date} b <a {date} b");
        assert_eq!(got.back, Some("a {date} b".chars().count() + 2));
        // None found: empty, and the rest of the snippet still works.
        let got = with_selection("[{selection}]{cursor}!", None);
        assert_eq!(got.text, "[]!");
        assert_eq!(got.back, Some(1));
        assert!(uses_selection("x {selection}"));
        assert!(!uses_selection("{{selection}} {clipboard} {selection:x}"));
        assert!(uses_clipboard("a {clipboard} b"));
        assert!(!uses_clipboard(
            "{{clipboard}} {selection} {ask:clipboard} {clipboard:x}"
        ));
    }

    #[test]
    fn a_report_never_gets_a_selection_and_does_not_ask_for_one() {
        let env = Env {
            selection: None,
            ..env(Some("c"), None, &[])
        };
        let r = expand_reporting("<{selection}>{clipboard}", &env);
        assert_eq!(r.expanded.text, "<>c");
        assert!(r.unanswered.is_empty() && !r.clipboard_left);
    }

    fn run(content: &str) -> String {
        let now = at(2026, 12, 6, 20, 37, 9);
        expand(content, &env(Some("CLIP"), Some(now), &[])).text
    }

    /// What `expand_placeholders` did before #225: three `replace` calls in a row.
    fn legacy(content: &str, clipboard: Option<&str>, now: Option<DateTime>) -> String {
        let (date, time) = match now {
            Some(t) => (
                clipcraft_model::dates::ymd(t.date()),
                clipcraft_model::dates::hm(t),
            ),
            None => ("{date}".into(), "{time}".into()),
        };
        content
            .replace("{date}", &date)
            .replace("{time}", &time)
            .replace("{clipboard}", clipboard.unwrap_or(""))
    }

    /// Snippets that existed before expand exactly as they did: the same text out, no caret.
    #[test]
    fn old_snippets_expand_as_before() {
        let now = at(2026, 12, 6, 20, 37, 9);
        let corpus = [
            "",
            "plain text",
            "{date}",
            "{date} {time}",
            "Report of {date} at {time}: {clipboard}",
            "{clipboard}{clipboard}",
            "{date}{date}{time}",
            "Olá, {clipboard}! Hoje é {date} ☺ até às {time}.",
            "line one\n{date}\n\nline {time}\n",
            "{{name}} ${{ secrets.TOKEN }} {{> header}} {{ date }}",
            "{{#each items}}{{this}}{{/each}} {date}",
            "{Date} {TIME} {Clipboard}",
            "{ date} {time } {date }",
            "{name} ${HOME} {1} {} {x:y}",
            "if (a) { b(); } else { c(); }",
            "{",
            "}",
            "{date",
            "date}",
            "{date}}",
            "}{date}{",
            "{clipboard} is not {date} again",
            "Bearer {token}",
            "<a href=\"{url}\">{date}</a>",
            "{\"key\": \"{date}\"}",
        ];
        for clip in [
            None,
            Some(""),
            Some("pasted"),
            Some("{date} {time} é ünï"),
            Some("{{"),
        ] {
            for content in corpus {
                for now in [Some(now), None] {
                    let got = expand(content, &env(clip, now, &[]));
                    assert_eq!(
                        got.text,
                        legacy(content, clip, now),
                        "{content:?} with {clip:?}"
                    );
                    assert_eq!(got.back, None, "{content:?}");
                }
            }
        }
    }

    #[test]
    fn what_a_placeholder_becomes_is_not_read_again() {
        // The clipboard and an answer are text, never more placeholders.
        let answers = [("Name".to_string(), "{date}{cursor}{clipboard}".to_string())];
        let now = at(2026, 12, 6, 20, 37, 9);
        let got = expand(
            "{ask:Name}|{clipboard}",
            &env(Some("{time}{cursor}"), Some(now), &answers),
        );
        assert_eq!(got.text, "{date}{cursor}{clipboard}|{time}{cursor}");
        assert_eq!(got.back, None);
    }

    #[test]
    fn named_date_formats() {
        assert_eq!(run("{date:iso}"), "2026-12-06");
        assert_eq!(run("{date:long}"), "6 December 2026");
        assert_eq!(run("{date:short}"), "6 Dec 2026");
        assert_eq!(run("{date:LONG}"), "6 December 2026");
        assert_eq!(run("{time:short}"), "20:37");
        assert_eq!(run("{time:long}"), "20:37:09");
        assert_eq!(run("{time:iso}"), "20:37:09");
        // Unknown formats stay as written, whole.
        assert_eq!(run("{date:full}"), "{date:full}");
        assert_eq!(run("{date:}"), "{date:}");
        assert_eq!(run("{time:%H}"), "{time:%H}");
    }

    #[test]
    fn dates_in_portuguese() {
        use clipcraft_i18n::{Language, set_language};
        set_language(Language::Portuguese);
        let long = run("{date:long}");
        let short = run("{date:short}");
        set_language(Language::English);
        assert_eq!(long, "6 de dezembro de 2026");
        assert_eq!(short, "6 de dez. de 2026");
    }

    #[test]
    fn every_month_has_a_portuguese_long_name() {
        use clipcraft_i18n::{Language, set_language};
        set_language(Language::Portuguese);
        let names: Vec<String> = (1..=12)
            .map(|m| clipcraft_model::dates::day_month_year_long(jiff::civil::date(2026, m, 1)))
            .collect();
        set_language(Language::English);
        for (m, name) in names.iter().enumerate() {
            assert!(
                !name.contains(clipcraft_model::dates::LONG_MONTHS[m]),
                "{name}: month {} has no Portuguese name",
                m + 1
            );
        }
    }

    #[test]
    fn offsets() {
        assert_eq!(run("{date+7d}"), "2026-12-13");
        assert_eq!(run("{date-6d}"), "2026-11-30");
        assert_eq!(run("{date+1w}"), "2026-12-13");
        assert_eq!(run("{date+1m}"), "2027-01-06");
        assert_eq!(run("{date-12m}"), "2025-12-06");
        assert_eq!(run("{date+1y}"), "2027-12-06");
        assert_eq!(run("{date+0d}"), "2026-12-06");
        assert_eq!(run("{date+30d:long}"), "5 January 2027");
        assert_eq!(run("{date+7d:iso}"), "2026-12-13");
        assert_eq!(run("{time+2h}"), "22:37");
        assert_eq!(run("{time+4h}"), "00:37");
        assert_eq!(run("{time-90m}"), "19:07");
        assert_eq!(run("{time+30m:long}"), "21:07:09");
        // The end of a month clamps, as a calendar does.
        let now = at(2026, 1, 31, 8, 0, 0);
        assert_eq!(
            expand("{date+1m}", &env(None, Some(now), &[])).text,
            "2026-02-28"
        );
        // Units that don't fit, a missing number or sign, too many digits: as written.
        for bad in [
            "{date+7}",
            "{date+d}",
            "{date7d}",
            "{date+7h}",
            "{time+1d}",
            "{time+2w}",
            "{date+7 d}",
            "{date+7dd}",
            "{date++7d}",
            "{date+123456d}",
            "{date+7D}",
        ] {
            assert_eq!(run(bad), bad, "{bad}");
        }
    }

    #[test]
    fn a_date_out_of_range_stays_as_written() {
        let now = at(9999, 12, 31, 12, 0, 0);
        let e = env(None, Some(now), &[]);
        assert_eq!(expand("{date+1y}", &e).text, "{date+1y}");
        assert_eq!(expand("{date}", &e).text, "9999-12-31");
        // And with no date to tell.
        let e = env(None, None, &[]);
        assert_eq!(
            expand("{date:long} {time+1h} {date}", &e).text,
            "{date:long} {time+1h} {date}"
        );
    }

    #[test]
    fn a_literal_brace() {
        // In front of a known placeholder, `{{` is one literal brace.
        assert_eq!(run("{{date}"), "{date}");
        assert_eq!(run("{{date:long}"), "{date:long}");
        assert_eq!(run("{{date+7d}"), "{date+7d}");
        assert_eq!(run("{{time}"), "{time}");
        assert_eq!(run("{{clipboard}} {clipboard}"), "{clipboard}} CLIP");
        assert_eq!(run("{{ask:Name}"), "{ask:Name}");
        assert_eq!(run("{{cursor}"), "{cursor}");
        // Anywhere else it is text as written.
        assert_eq!(run("{{"), "{{");
        assert_eq!(run("a {{ b"), "a {{ b");
        assert_eq!(run("{{{{"), "{{{{");
        // Templates of other tools paste unchanged.
        for s in [
            "{{name}}",
            "Hello {{ user.name }}!",
            "${{ secrets.TOKEN }}",
            "{{> header}}",
            "{{#each items}}<li>{{this}}</li>{{/each}}",
            "{% if x %}{{ x|upper }}{% endif %}",
            "{{ date }}",
            "{{ clipboard }}",
            "{{Date}}",
            "{{date:full}}",
            "<p>{{ $t('hello') }}</p>",
            "{{}}",
        ] {
            assert_eq!(run(s), s, "{s:?}");
            assert!(asks(s).is_empty(), "{s:?}");
            assert_eq!(expand(s, &env(None, None, &[])).back, None, "{s:?}");
        }
        // A brace that opens nothing, or a closing one alone, is itself.
        assert_eq!(run("{"), "{");
        assert_eq!(run("}"), "}");
        assert_eq!(run("{ {date}"), "{ 2026-12-06");
        assert_eq!(run("{date"), "{date");
        // The escaped text asks nothing and moves nothing.
        assert!(asks("{{ask:Name} {{cursor}").is_empty());
        assert!(asks("{{name}} {{ask:Name}").is_empty());
        assert_eq!(expand("{{cursor}", &env(None, None, &[])).back, None);
    }

    #[test]
    fn unknown_placeholders_stay() {
        for s in [
            "{name}",
            "{}",
            "{ }",
            "{Clipboard}",
            "{DATE}",
            "{date }",
            "{cursor }",
            "{cursor:1}",
            "{clipboard:x}",
            "{ask}",
            "{ask:}",
            "{ask: }",
            "{ask Name}",
            "{ASK:Name}",
            "${HOME}",
            "{a{b}",
            "{\n}",
            "{date\n}",
            "{{}",
        ] {
            assert_eq!(run(s), s, "{s:?}");
            assert!(asks(s).is_empty(), "{s:?}");
            assert_eq!(expand(s, &env(None, None, &[])).back, None, "{s:?}");
        }
    }

    #[test]
    fn the_cursor_counts_what_follows() {
        let none: &[(String, String)] = &[];
        let go = |s: &str| {
            expand(
                s,
                &env(Some("CLIP"), Some(at(2026, 12, 6, 20, 37, 0)), none),
            )
        };
        let got = go("Hello {cursor}, bye");
        assert_eq!(got.text, "Hello , bye");
        assert_eq!(got.back, Some(5));
        assert_eq!(go("{cursor}abc").back, Some(3));
        assert_eq!(go("abc{cursor}").back, Some(0));
        assert_eq!(go("{cursor}").back, Some(0));
        // Counted after the others are filled in.
        let got = go("a{cursor} {date} {clipboard}!");
        assert_eq!(got.text, "a 2026-12-06 CLIP!");
        assert_eq!(got.back, Some(" 2026-12-06 CLIP!".chars().count()));
        // The first one counts, the rest are dropped.
        let got = go("a{cursor}b{cursor}c");
        assert_eq!(got.text, "abc");
        assert_eq!(got.back, Some(2));
        // Line breaks are one step each.
        assert_eq!(go("x{cursor}\ny\nz").back, Some(4));
    }

    #[test]
    fn the_cursor_counts_characters_not_bytes() {
        let none: &[(String, String)] = &[];
        let go = |s: &str| expand(s, &env(None, None, none));
        // Accents: two bytes, one step.
        assert_eq!(go("{cursor}ação").back, Some(4));
        // A letter and its combining accent are one step for the caret.
        assert_eq!(go("{cursor}e\u{301}a").back, Some(2));
        // An emoji with a skin tone, a family, a flag: one each.
        assert_eq!(go("{cursor}\u{1F44D}\u{1F3FD}").back, Some(1));
        assert_eq!(
            go("{cursor}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}x").back,
            Some(2)
        );
        assert_eq!(go("{cursor}\u{1F1E7}\u{1F1F7}").back, Some(1));
        // Wide characters.
        assert_eq!(go("{cursor}日本語").back, Some(3));
        // A CRLF is one step.
        assert_eq!(go("a{cursor}\r\nb").back, Some(2));
        // Before the caret does not matter.
        assert_eq!(go("日本語{cursor}x").back, Some(1));
    }

    #[test]
    fn asks_are_listed_once_in_order() {
        assert_eq!(
            asks("Hi {ask:Name}, {ask:City}. Bye {ask:Name}! {ask: City }"),
            vec!["Name".to_string(), "City".to_string()]
        );
        assert_eq!(
            asks("{ask:Nome do cliente} {ask:Cidade}"),
            vec!["Nome do cliente", "Cidade"]
        );
        assert_eq!(asks("{ask:日本} {ask:日本}"), vec!["日本"]);
        assert_eq!(asks("{ask:a b c}"), vec!["a b c"]);
        assert_eq!(asks("{date} {clipboard} {cursor}"), Vec::<String>::new());
        // A colon in the label is part of it.
        assert_eq!(asks("{ask:Time: hh:mm}"), vec!["Time: hh:mm"]);
        // Different capitals are different fields.
        assert_eq!(asks("{ask:name} {ask:Name}").len(), 2);
    }

    #[test]
    fn one_answer_fills_every_use_of_a_label() {
        let answers = [
            ("Name".to_string(), "Zoë".to_string()),
            ("City".to_string(), "São Paulo".to_string()),
        ];
        let e = env(None, None, &answers);
        let got = expand(
            "Dear {ask:Name}, {ask:City}! {ask: Name } again, {ask:Name}.",
            &e,
        );
        assert_eq!(got.text, "Dear Zoë, São Paulo! Zoë again, Zoë.");
        // An unanswered one is empty; an empty answer is empty.
        assert_eq!(expand("[{ask:Other}]", &e).text, "[]");
        let empty = [("Name".to_string(), String::new())];
        assert_eq!(expand("[{ask:Name}]", &env(None, None, &empty)).text, "[]");
    }

    #[test]
    fn the_cursor_comes_after_the_answers() {
        let answers = [("Name".to_string(), "日本語".to_string())];
        let got = expand("Hi {cursor}{ask:Name}!", &env(None, None, &answers));
        assert_eq!(got.text, "Hi 日本語!");
        assert_eq!(got.back, Some(4));
    }

    #[test]
    fn joined_snippets_move_back_over_what_follows() {
        let texts = vec!["ab".to_string(), "cd".to_string(), "é".to_string()];
        // The cursor 1 from the end of the first one: then "\n" "cd" "\n" "é".
        assert_eq!(back_in_joined(&texts, "\n", 0, 1), 1 + (1 + 2) + (1 + 1));
        assert_eq!(back_in_joined(&texts, "\n", 2, 0), 0);
        assert_eq!(back_in_joined(&texts, ", ", 1, 2), 2 + 3);
        assert_eq!(back_in_joined(&texts, "", 0, 0), 3);
    }

    #[test]
    fn a_far_cursor_is_not_sent() {
        assert_eq!(usable_back(None), 0);
        assert_eq!(usable_back(Some(0)), 0);
        assert_eq!(usable_back(Some(7)), 7);
        assert_eq!(usable_back(Some(MAX_BACK)), MAX_BACK);
        assert_eq!(usable_back(Some(MAX_BACK + 1)), 0);
    }

    #[test]
    fn nothing_here_panics() {
        let now = at(2026, 12, 6, 20, 37, 9);
        let e = env(Some("é"), Some(now), &[]);
        for s in [
            "{",
            "{{",
            "}",
            "{}",
            "{{}}",
            "{date+",
            "{date+9",
            "{date:",
            "{ask:",
            "{ask:é}",
            "é{é}é",
            "{date+99999y}",
            "{time-99999h}",
            "{date:long:long}",
            "{\u{301}}",
            "日{cursor}本{",
            "{cursor}{cursor}",
        ] {
            let _ = expand(s, &e);
            let _ = asks(s);
        }
    }
}
