//! Code support: any text (a history item or a snippet) can be marked as code in a language.
//! It is then shown with syntax colors, and can be tidied with the standard formatter.
//!
//! * `Lang` — the languages offered, and `detect` to guess one from the text.
//! * `highlight` — colors for keywords, strings, numbers, comments (one small tokenizer that
//!   knows each language's comment and string rules; no external grammar files).
//! * `format` — the standard formatter: real formatting for JSON and SQL, brace-based
//!   re-indenting for C-like languages and CSS, and safe clean-up for the rest (Python's
//!   indentation is meaning, so it is never re-indented).

use crate::theme::Pal;
use eframe::egui::{Color32, FontId, TextFormat, text::LayoutJob};

/// The languages and their tables are in `clipcraft-model` (a clip and a snippet save one).
pub use clipcraft_model::Lang;

// ------------------------------------------------------------------ detection

/// A sensible guess at the language of some text (None: looks like plain prose).
pub fn detect(text: &str) -> Option<Lang> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_lowercase();
    let first = lower.lines().next().unwrap_or("").trim().to_string();
    let has = |s: &str| lower.contains(s);
    if (t.starts_with('{') || t.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(t).is_ok()
    {
        return Some(Lang::Json);
    }
    if first.starts_with("#!") {
        return Some(if first.contains("python") {
            Lang::Python
        } else {
            Lang::Shell
        });
    }
    if let Some(l) = detect_markup(t, &lower) {
        return Some(l);
    }
    let sql_start = [
        "select ",
        "insert into",
        "update ",
        "delete from",
        "create table",
        "alter table",
        "with ",
    ];
    if sql_start.iter().any(|s| lower.starts_with(s))
        && (has(" from ") || has(" set ") || has(" values") || has("table"))
    {
        return Some(Lang::Sql);
    }
    if has("fn ") && (has("let ") || has("->") || has("impl ") || has("pub ")) {
        return Some(Lang::Rust);
    }
    if has("package ") && has("func ") {
        return Some(Lang::Go);
    }
    if (has("def ") || has("import ") || has("print("))
        && (has(":\n") || t.ends_with(':') || has("import ") || has("print("))
        && !has("{")
    {
        return Some(Lang::Python);
    }
    if has("interface ") && has(": ") && (has("string") || has("number")) {
        return Some(Lang::TypeScript);
    }
    if has("function ")
        || has("=> ")
        || has("const ")
        || has("console.log")
        || has("let ") && has(";")
    {
        return Some(Lang::JavaScript);
    }
    if has("public class ") || has("system.out.println") {
        return Some(Lang::Java);
    }
    if has("#include") {
        return Some(Lang::Cpp);
    }
    if has("{") && has("}") && has(":") && has(";") && !has("(") {
        return Some(Lang::Css);
    }
    let shell = [
        "git ", "cd ", "npm ", "cargo ", "brew ", "sudo ", "curl ", "docker ", "ls ", "echo ",
        "export ", "pip ", "ssh ", "kubectl ", "make ",
    ];
    if shell.iter().any(|s| first.starts_with(s)) || (first.starts_with("$ ")) {
        return Some(Lang::Shell);
    }
    if t.lines().count() > 1
        && t.lines().all(|l| {
            l.trim().is_empty()
                || l.trim_start().starts_with('#')
                || l.contains(": ")
                || l.trim_end().ends_with(':')
                || l.trim_start().starts_with("- ")
        })
    {
        return Some(Lang::Yaml);
    }
    if t.lines()
        .any(|l| l.starts_with("# ") || l.starts_with("## "))
        && t.lines().count() > 1
    {
        return Some(Lang::Markdown);
    }
    None
}

/// The names of the HTML elements (the WHATWG HTML Standard's index of elements, plus a few
/// obsolete ones pages still use), in lower case and sorted, for `binary_search`. A tag that is
/// not here (`<role>`, `<task>`, `<my-widget>`) is not HTML.
const HTML_ELEMENTS: &[&str] = &[
    "a",
    "abbr",
    "acronym",
    "address",
    "applet",
    "area",
    "article",
    "aside",
    "audio",
    "b",
    "base",
    "basefont",
    "bdi",
    "bdo",
    "big",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "datalist",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "font",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "kbd",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "map",
    "mark",
    "marquee",
    "menu",
    "meta",
    "meter",
    "nav",
    "noframes",
    "noscript",
    "object",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "pre",
    "progress",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "script",
    "search",
    "section",
    "select",
    "slot",
    "small",
    "source",
    "span",
    "strike",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "track",
    "tt",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
];

fn is_html_element(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    HTML_ELEMENTS.binary_search(&lower.as_str()).is_ok()
}

/// The name of the first element in markup text, skipping comments, CDATA, processing
/// instructions and a doctype.
fn first_element(t: &str) -> Option<&str> {
    let mut rest = t;
    loop {
        rest = rest.trim_start();
        let after = rest.strip_prefix('<')?;
        let skip = |rest: &'_ str, close: &str| rest.find(close).map(|k| k + close.len());
        let jump = if after.starts_with("!--") {
            skip(rest, "-->")
        } else if after.starts_with("![CDATA[") {
            skip(rest, "]]>")
        } else if after.starts_with('?') {
            skip(rest, "?>")
        } else if after.starts_with('!') {
            skip(rest, ">")
        } else {
            None
        };
        if let Some(j) = jump {
            rest = &rest[j..];
            continue;
        }
        if !after.chars().next().is_some_and(is_name_start) {
            return None;
        }
        // A real XML name, then an opening tag that is well formed up to its `>`: what text
        // like `<https://x/>`, `<john@x.com>` or a generic's `<T extends Foo>` is not.
        let end = after
            .find(|c: char| !is_name_char(c))
            .unwrap_or(after.len());
        let name = &after[..end];
        return valid_open_tag(&after[end..], is_html_element(name)).then_some(name);
    }
}

fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || matches!(c, '.' | '-')
}

/// What follows an element's name: `>`, `/>`, or attributes (`name="value"`, `name='value'`; a
/// bare `name` only in an HTML element, as in `<input disabled>`) up to one of those.
fn valid_open_tag(mut rest: &str, bare_attributes: bool) -> bool {
    loop {
        if rest.starts_with('>') || rest.starts_with("/>") {
            return true;
        }
        // An attribute needs room between it and what came before.
        let trimmed = rest.trim_start();
        if trimmed.len() == rest.len() {
            return false;
        }
        rest = trimmed;
        if rest.starts_with('>') || rest.starts_with("/>") {
            return true;
        }
        let end = rest.find(|c: char| !is_name_char(c)).unwrap_or(rest.len());
        if end == 0 || !rest.starts_with(is_name_start) {
            return false;
        }
        rest = rest[end..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            if bare_attributes {
                continue;
            }
            return false;
        };
        let value = value.trim_start();
        let Some(quote) = value.chars().next().filter(|q| matches!(q, '"' | '\'')) else {
            return false;
        };
        let Some(close) = value[1..].find(quote) else {
            return false;
        };
        rest = &value[close + 2..];
    }
}

/// Markup is XML when it opens with an `<?xml` declaration, or when its first element is not an
/// HTML element (`<role>`, `<task>`, a feed's `<rss>`: what AI prompts and config files use);
/// HTML when that element is one (`<div>`, `<p>`) or the text opens with `<!doctype html` or
/// `<html`. The first element decides, so an XML prompt that mentions `<b>` inside stays XML and
/// a page with a custom element inside a `<div>` stays HTML. `lower` is `t` in lower case.
fn detect_markup(t: &str, lower: &str) -> Option<Lang> {
    let t = t.trim_start_matches('\u{feff}');
    if lower.trim_start_matches('\u{feff}').starts_with("<?xml") {
        return Some(Lang::Xml);
    }
    let html_doctype = lower
        .strip_prefix("<!doctype")
        .is_some_and(|rest| rest.trim_start().starts_with("html"));
    if html_doctype || lower.starts_with("<html") {
        return Some(Lang::Html);
    }
    if !t.starts_with('<') {
        return None;
    }
    let root = first_element(t)?;
    // Something that closes: a prose line that merely starts with "<b" is not markup.
    if !(lower.contains("</") || lower.contains("/>")) || !lower.contains('>') {
        return None;
    }
    Some(if is_html_element(root) {
        Lang::Html
    } else {
        Lang::Xml
    })
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == ':' || !c.is_ascii() && c.is_alphabetic()
}

// ------------------------------------------------------------------ highlighting

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tok {
    Plain,
    Keyword,
    Constant,
    Str,
    Number,
    Comment,
    Punct,
    Key,
}

/// Split code into colored pieces. Every byte of the input is in exactly one piece.
pub fn tokenize(code: &str, lang: Lang) -> Vec<(Tok, std::ops::Range<usize>)> {
    if lang == Lang::Xml {
        return tokenize_xml(code);
    }
    let b = code.as_bytes();
    let n = b.len();
    let mut out: Vec<(Tok, std::ops::Range<usize>)> = Vec::new();
    let mut push = |tok: Tok, r: std::ops::Range<usize>| {
        if r.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((t, last)) if *t == tok && last.end == r.start => last.end = r.end,
            _ => out.push((tok, r)),
        }
    };
    let starts = |i: usize, s: &str| code[i..].starts_with(s);
    let mut i = 0;
    while i < n {
        if !code.is_char_boundary(i) {
            i += 1;
            continue;
        }
        // Comments.
        if let Some((open, close)) = lang.block_comment()
            && starts(i, open)
        {
            let end = code[i + open.len()..]
                .find(close)
                .map(|k| i + open.len() + k + close.len())
                .unwrap_or(n);
            push(Tok::Comment, i..end);
            i = end;
            continue;
        }
        if lang.line_comment().iter().any(|c| starts(i, c)) {
            let end = code[i..].find('\n').map(|k| i + k).unwrap_or(n);
            push(Tok::Comment, i..end);
            i = end;
            continue;
        }
        let c = b[i];
        // Strings.
        if c == b'"' || c == b'\'' || (c == b'`' && lang != Lang::Markdown && lang != Lang::Sql) {
            // Python triple quotes.
            let triple = lang == Lang::Python && i + 2 < n && b[i + 1] == c && b[i + 2] == c;
            let start = i;
            let mut j = if triple { i + 3 } else { i + 1 };
            let mut closed = false;
            while j < n {
                if b[j] == b'\\' {
                    j += 2;
                    continue;
                }
                if triple {
                    if j + 2 < n && b[j] == c && j + 2 < n && b[j + 1] == c && b[j + 2] == c {
                        j += 3;
                        closed = true;
                        break;
                    }
                } else if b[j] == c {
                    j += 1;
                    closed = true;
                    break;
                } else if b[j] == b'\n' && c != b'`' {
                    break; // an unclosed quote ends at the line end
                }
                j += 1;
            }
            let mut end = j.min(n);
            while end < n && !code.is_char_boundary(end) {
                end += 1;
            }
            // An apostrophe in prose (don't) isn't a string.
            if !closed && c == b'\'' {
                push(Tok::Plain, start..start + 1);
                i = start + 1;
                continue;
            }
            // In JSON / YAML a string followed by ':' is a key.
            let is_key = matches!(lang, Lang::Json) && code[end..].trim_start().starts_with(':');
            push(if is_key { Tok::Key } else { Tok::Str }, start..end);
            i = end;
            continue;
        }
        // Numbers.
        if c.is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
        {
            let mut j = i;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b'_') {
                j += 1;
            }
            push(Tok::Number, i..j);
            i = j;
            continue;
        }
        // Words.
        if c.is_ascii_alphabetic() || c == b'_' || c == b'#' || c == b'$' || c == b'@' {
            let mut j = i + 1;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            let word = &code[i..j];
            let probe = if lang.case_insensitive() {
                word.to_lowercase()
            } else {
                word.to_string()
            };
            let tok = if lang.keywords().contains(&probe.as_str()) {
                Tok::Keyword
            } else if lang.constants().contains(&probe.as_str()) {
                Tok::Constant
            } else if matches!(lang, Lang::Yaml | Lang::Toml) && code[j..].starts_with(':')
                || (lang == Lang::Toml && code[j..].trim_start().starts_with('='))
            {
                Tok::Key
            } else {
                Tok::Plain
            };
            push(tok, i..j);
            i = j;
            continue;
        }
        if b"{}[]()<>=+-*/%!&|^~?:;,.".contains(&c) {
            push(Tok::Punct, i..i + 1);
            i += 1;
            continue;
        }
        // Anything else (spaces, other characters): plain, one whole character at a time.
        let mut j = i + 1;
        while j < n && !code.is_char_boundary(j) {
            j += 1;
        }
        push(Tok::Plain, i..j);
        i = j;
    }
    out
}

/// XML: tags and their names (keyword), attribute names (key), attribute values and CDATA
/// (string), comments, processing instructions and doctypes and entities (constant), and the
/// angle brackets, slashes and `=` (punctuation). Text between tags stays plain. Every byte is in
/// exactly one piece, and an unclosed construct runs to the end of the text.
fn tokenize_xml(code: &str) -> Vec<(Tok, std::ops::Range<usize>)> {
    use std::ops::Range;
    let n = code.len();
    let mut out: Vec<(Tok, Range<usize>)> = Vec::new();
    fn push(out: &mut Vec<(Tok, Range<usize>)>, tok: Tok, r: Range<usize>) {
        if r.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((t, last)) if *t == tok && last.end == r.start => last.end = r.end,
            _ => out.push((tok, r)),
        }
    }
    // The end of a construct that closes with `close` (or the end of the text).
    let until = |from: usize, close: &str| {
        code[from..]
            .find(close)
            .map_or(n, |k| from + k + close.len())
    };
    // The end of the run of characters starting at `from` that satisfy `keep`.
    let run = |from: usize, keep: &dyn Fn(char) -> bool| {
        code[from..]
            .char_indices()
            .find(|&(_, c)| !keep(c))
            .map_or(n, |(k, _)| from + k)
    };
    let name_char =
        |c: char| !(c.is_whitespace() || matches!(c, '<' | '>' | '/' | '=' | '"' | '\''));
    let mut i = 0;
    while i < n {
        let rest = &code[i..];
        if rest.starts_with("<!--") {
            let end = until(i + 4, "-->");
            push(&mut out, Tok::Comment, i..end);
            i = end;
        } else if rest.starts_with("<![CDATA[") {
            let end = until(i + 9, "]]>");
            push(&mut out, Tok::Str, i..end);
            i = end;
        } else if rest.starts_with("<?") {
            let end = until(i + 2, "?>");
            push(&mut out, Tok::Constant, i..end);
            i = end;
        } else if rest.starts_with("<!") {
            let end = until(i + 2, ">");
            push(&mut out, Tok::Constant, i..end);
            i = end;
        } else if rest.starts_with('<')
            && rest[1..]
                .strip_prefix('/')
                .unwrap_or(&rest[1..])
                .chars()
                .next()
                .is_some_and(is_name_start)
        {
            // A tag: `<` or `</`, the name, then attributes up to `>` or `/>`.
            let open = if rest.starts_with("</") { 2 } else { 1 };
            push(&mut out, Tok::Punct, i..i + open);
            let name_end = run(i + open, &name_char);
            push(&mut out, Tok::Keyword, i + open..name_end);
            i = name_end;
            while i < n {
                let rest = &code[i..];
                let Some(c) = rest.chars().next() else { break };
                let len = c.len_utf8();
                if rest.starts_with("/>") {
                    push(&mut out, Tok::Punct, i..i + 2);
                    i += 2;
                    break;
                } else if c == '>' {
                    push(&mut out, Tok::Punct, i..i + 1);
                    i += 1;
                    break;
                } else if c == '<' {
                    break; // an unclosed tag: the next one starts here
                } else if c == '"' || c == '\'' {
                    let end = code[i + 1..].find(c).map_or(n, |k| i + 1 + k + 1);
                    push(&mut out, Tok::Str, i..end);
                    i = end;
                } else if c == '=' || c == '/' {
                    push(&mut out, Tok::Punct, i..i + len);
                    i += len;
                } else if c.is_whitespace() {
                    let end = run(i, &|c: char| c.is_whitespace());
                    push(&mut out, Tok::Plain, i..end);
                    i = end;
                } else {
                    let end = run(i, &name_char).max(i + len);
                    push(&mut out, Tok::Key, i..end);
                    i = end;
                }
            }
        } else if let Some(after) = rest.strip_prefix('&') {
            // An entity: `&amp;`, `&#10;`, `&#x1F;`; a lone `&` is plain.
            let body = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
                .unwrap_or(after.len());
            if body > 0 && body <= 10 && after[body..].starts_with(';') {
                push(&mut out, Tok::Constant, i..i + body + 2);
                i += body + 2;
            } else {
                push(&mut out, Tok::Plain, i..i + 1);
                i += 1;
            }
        } else {
            // Text up to the next `<` or `&` (at least one character, so a lone `<` is plain).
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let end = rest[first..].find(['<', '&']).map_or(n, |k| i + first + k);
            push(&mut out, Tok::Plain, i..end);
            i = end;
        }
    }
    out
}

/// Text above this size is shown without colors (to stay quick).
const MAX_HIGHLIGHT: usize = 40_000;

/// The code as colored text, in the app's palette.
pub fn highlight(code: &str, lang: Lang, pal: &Pal, size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(size);
    let fmt = |color: Color32, italics: bool| TextFormat {
        font_id: font.clone(),
        color,
        italics,
        ..Default::default()
    };
    if code.len() > MAX_HIGHLIGHT {
        job.append(code, 0.0, fmt(pal.text_secondary, false));
        return job;
    }
    for (tok, r) in tokenize(code, lang) {
        let f = match tok {
            Tok::Plain => fmt(pal.text_primary, false),
            Tok::Keyword => fmt(pal.accent_fill, false),
            Tok::Constant => fmt(pal.secret, false),
            Tok::Str => fmt(pal.success, false),
            Tok::Number => fmt(pal.pinned, false),
            Tok::Comment => fmt(pal.text_tertiary, true),
            Tok::Punct => fmt(pal.text_secondary, false),
            Tok::Key => fmt(pal.accent_fill, false),
        };
        job.append(&code[r], 0.0, f);
    }
    job
}

// ------------------------------------------------------------------ formatting

fn tidy_lines(code: &str, indent: usize, expand_tabs: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut blank = 0;
    for line in code.replace("\r\n", "\n").lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            blank += 1;
            if blank <= 1 && !out.is_empty() {
                out.push(String::new());
            }
            continue;
        }
        blank = 0;
        if expand_tabs {
            let lead: String = trimmed
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let rest = &trimmed[lead.len()..];
            let spaces: usize = lead
                .chars()
                .map(|c| if c == '\t' { indent } else { 1 })
                .sum();
            out.push(format!("{}{}", " ".repeat(spaces), rest));
        } else {
            out.push(trimmed.to_string());
        }
    }
    while out.last().is_some_and(std::string::String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

/// Net change in nesting on a line, and how many closers it starts with (ignoring strings
/// and comments).
fn brace_delta(line: &str, lang: Lang) -> (i32, i32) {
    let mut depth = 0;
    let mut leading_close = 0;
    let mut seen_other = false;
    for (tok, r) in tokenize(line, lang) {
        if tok == Tok::Punct {
            // Neighboring punctuation comes as one piece ("){"), so look at each character.
            for ch in line[r].chars() {
                match ch {
                    '{' | '[' | '(' => {
                        depth += 1;
                        seen_other = true;
                    }
                    '}' | ']' | ')' => {
                        depth -= 1;
                        if !seen_other {
                            leading_close += 1;
                        }
                    }
                    _ => seen_other = true,
                }
            }
        } else if tok != Tok::Comment && !line[r.clone()].trim().is_empty() {
            seen_other = true;
        }
    }
    (depth, leading_close)
}

fn format_braces(code: &str, lang: Lang, indent: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut depth: i32 = 0;
    let mut blank = 0;
    for raw in code.replace("\r\n", "\n").lines() {
        let line = raw.trim();
        if line.is_empty() {
            blank += 1;
            if blank <= 1 && !out.is_empty() {
                out.push(String::new());
            }
            continue;
        }
        blank = 0;
        let (delta, leading_close) = brace_delta(line, lang);
        let level = (depth - leading_close).max(0) as usize;
        out.push(format!("{}{}", " ".repeat(level * indent), line));
        depth = (depth + delta).max(0);
    }
    while out.last().is_some_and(std::string::String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

/// Why the formatter couldn't tidy a text (the parser's own words; the text is kept).
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Utf8(#[from] std::string::FromUtf8Error),
}

fn format_json(code: &str, indent: usize) -> Result<String, FormatError> {
    use serde::Serialize;
    let value: serde_json::Value = serde_json::from_str(code)?;
    let pad = " ".repeat(indent);
    let fmt = serde_json::ser::PrettyFormatter::with_indent(pad.as_bytes());
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    value.serialize(&mut ser)?;
    Ok(String::from_utf8(buf)?)
}

fn format_sql(code: &str, indent: usize) -> String {
    // Words outside strings: upper-case keywords, collapse spaces, break before clauses.
    let lang = Lang::Sql;
    let mut flat = String::new();
    for (tok, r) in tokenize(code, lang) {
        let piece = &code[r];
        match tok {
            Tok::Keyword => flat.push_str(&piece.to_uppercase()),
            Tok::Comment => {
                flat.push_str(piece);
                flat.push('\n');
            }
            Tok::Str | Tok::Number | Tok::Constant | Tok::Key | Tok::Punct => flat.push_str(piece),
            Tok::Plain => {
                if piece.trim().is_empty() {
                    if !flat.ends_with(' ') && !flat.ends_with('\n') {
                        flat.push(' ');
                    }
                } else {
                    flat.push_str(piece);
                }
            }
        }
    }
    let clauses = [
        "SELECT",
        "FROM",
        "WHERE",
        "GROUP BY",
        "ORDER BY",
        "HAVING",
        "LIMIT",
        "OFFSET",
        "UNION ALL",
        "UNION",
        "INSERT INTO",
        "VALUES",
        "UPDATE",
        "SET",
        "DELETE FROM",
        "LEFT JOIN",
        "RIGHT JOIN",
        "INNER JOIN",
        "FULL JOIN",
        "CROSS JOIN",
        "JOIN",
        "RETURNING",
    ];
    let pad = " ".repeat(indent);
    let mut out = String::new();
    let mut rest = flat.trim();
    'outer: while !rest.is_empty() {
        // A quoted string is copied whole, so words inside it are never treated as clauses.
        if rest.starts_with('\'') || rest.starts_with('"') {
            let q = rest.as_bytes()[0] as char;
            let end = rest[1..].find(q).map(|k| k + 2).unwrap_or(rest.len());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let at_word_start =
            out.is_empty() || out.ends_with(' ') || out.ends_with('\n') || out.ends_with('(');
        if at_word_start {
            for c in clauses {
                if rest.starts_with(c)
                    && rest[c.len()..]
                        .chars()
                        .next()
                        .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_')
                {
                    let trimmed = out.trim_end().len();
                    out.truncate(trimmed);
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(c);
                    rest = &rest[c.len()..];
                    continue 'outer;
                }
            }
            for c in ["AND", "OR"] {
                if rest.starts_with(c) && rest[c.len()..].starts_with(' ') {
                    let trimmed = out.trim_end().len();
                    out.truncate(trimmed);
                    out.push('\n');
                    out.push_str(&pad);
                    out.push_str(c);
                    rest = &rest[c.len()..];
                    continue 'outer;
                }
            }
        }
        // (`rest` isn't empty: the loop checks.)
        let Some(ch) = rest.chars().next() else {
            break;
        };
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The standard formatter. `indent` is the number of spaces per level.
pub fn format(code: &str, lang: Lang, indent: usize) -> Result<String, FormatError> {
    let indent = indent.clamp(1, 8);
    Ok(match lang {
        Lang::Json => format_json(code, indent)?,
        Lang::Sql => format_sql(code, indent),
        l if l.braces() => format_braces(code, l, indent),
        // Indentation is meaning in these: only tidy.
        Lang::Python | Lang::Yaml => tidy_lines(code, indent, true),
        _ => tidy_lines(code, indent, false),
    })
}

#[cfg(test)]
mod tests;
