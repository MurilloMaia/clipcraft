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
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    Python,
    JavaScript,
    TypeScript,
    Json,
    Sql,
    Shell,
    Rust,
    Go,
    Java,
    C,
    Cpp,
    CSharp,
    Swift,
    Kotlin,
    Php,
    Ruby,
    Html,
    Css,
    Yaml,
    Toml,
    Markdown,
}

impl Lang {
    pub const ALL: [Lang; 21] = [
        Lang::Python,
        Lang::JavaScript,
        Lang::TypeScript,
        Lang::Json,
        Lang::Sql,
        Lang::Shell,
        Lang::Rust,
        Lang::Go,
        Lang::Java,
        Lang::C,
        Lang::Cpp,
        Lang::CSharp,
        Lang::Swift,
        Lang::Kotlin,
        Lang::Php,
        Lang::Ruby,
        Lang::Html,
        Lang::Css,
        Lang::Yaml,
        Lang::Toml,
        Lang::Markdown,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Lang::Python => "Python",
            Lang::JavaScript => "JavaScript",
            Lang::TypeScript => "TypeScript",
            Lang::Json => "JSON",
            Lang::Sql => "SQL",
            Lang::Shell => "Shell",
            Lang::Rust => "Rust",
            Lang::Go => "Go",
            Lang::Java => "Java",
            Lang::C => "C",
            Lang::Cpp => "C++",
            Lang::CSharp => "C#",
            Lang::Swift => "Swift",
            Lang::Kotlin => "Kotlin",
            Lang::Php => "PHP",
            Lang::Ruby => "Ruby",
            Lang::Html => "HTML",
            Lang::Css => "CSS",
            Lang::Yaml => "YAML",
            Lang::Toml => "TOML",
            Lang::Markdown => "Markdown",
        }
    }

    /// Short tag shown on rows ("py", "js"…).
    pub fn tag(self) -> &'static str {
        match self {
            Lang::Python => "py",
            Lang::JavaScript => "js",
            Lang::TypeScript => "ts",
            Lang::Json => "json",
            Lang::Sql => "sql",
            Lang::Shell => "sh",
            Lang::Rust => "rs",
            Lang::Go => "go",
            Lang::Java => "java",
            Lang::C => "c",
            Lang::Cpp => "c++",
            Lang::CSharp => "c#",
            Lang::Swift => "swift",
            Lang::Kotlin => "kt",
            Lang::Php => "php",
            Lang::Ruby => "rb",
            Lang::Html => "html",
            Lang::Css => "css",
            Lang::Yaml => "yaml",
            Lang::Toml => "toml",
            Lang::Markdown => "md",
        }
    }

    /// How the standard formatter treats this language (shown next to the Format button).
    pub fn formatter_note(self) -> &'static str {
        match self {
            Lang::Json => "Re-indents the whole document (it must be valid JSON).",
            Lang::Sql => "Upper-cases keywords and puts each clause on its own line.",
            l if l.braces() => "Re-indents by { } and tidies spaces at line ends.",
            Lang::Python => "Tidies spaces and blank lines; indentation is left as it is.",
            _ => "Tidies spaces at line ends and extra blank lines.",
        }
    }

    fn braces(self) -> bool {
        matches!(
            self,
            Lang::JavaScript
                | Lang::TypeScript
                | Lang::Rust
                | Lang::Go
                | Lang::Java
                | Lang::C
                | Lang::Cpp
                | Lang::CSharp
                | Lang::Swift
                | Lang::Kotlin
                | Lang::Php
                | Lang::Css
        )
    }

    fn line_comment(self) -> &'static [&'static str] {
        match self {
            Lang::Python | Lang::Shell | Lang::Ruby | Lang::Yaml | Lang::Toml => &["#"],
            Lang::Sql => &["--"],
            Lang::Php => &["//", "#"],
            Lang::Json | Lang::Html | Lang::Css | Lang::Markdown => &[],
            _ => &["//"],
        }
    }

    fn block_comment(self) -> Option<(&'static str, &'static str)> {
        match self {
            Lang::Html | Lang::Markdown => Some(("<!--", "-->")),
            Lang::Python | Lang::Shell | Lang::Ruby | Lang::Yaml | Lang::Toml | Lang::Json => None,
            _ => Some(("/*", "*/")),
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Lang::Python => &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def",
                "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
                "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
                "try", "while", "with", "yield", "match", "case",
            ],
            Lang::JavaScript | Lang::TypeScript => &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "export",
                "extends",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "import",
                "in",
                "instanceof",
                "let",
                "new",
                "of",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "try",
                "typeof",
                "var",
                "void",
                "while",
                "yield",
                "interface",
                "type",
                "enum",
                "implements",
                "readonly",
                "public",
                "private",
                "protected",
                "as",
            ],
            Lang::Sql => &[
                "select",
                "from",
                "where",
                "and",
                "or",
                "not",
                "insert",
                "into",
                "values",
                "update",
                "set",
                "delete",
                "create",
                "table",
                "alter",
                "drop",
                "index",
                "view",
                "join",
                "inner",
                "left",
                "right",
                "full",
                "outer",
                "cross",
                "on",
                "group",
                "by",
                "order",
                "having",
                "limit",
                "offset",
                "union",
                "all",
                "distinct",
                "as",
                "in",
                "is",
                "null",
                "like",
                "between",
                "exists",
                "case",
                "when",
                "then",
                "else",
                "end",
                "asc",
                "desc",
                "primary",
                "key",
                "foreign",
                "references",
                "default",
                "with",
                "returning",
            ],
            Lang::Shell => &[
                "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until",
                "case", "esac", "function", "return", "export", "local", "readonly", "exit",
                "echo", "cd", "set", "unset", "source",
            ],
            Lang::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
                "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
                "trait", "type", "unsafe", "use", "where", "while",
            ],
            Lang::Go => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "type",
                "var",
            ],
            Lang::Java | Lang::CSharp | Lang::Kotlin | Lang::Swift => &[
                "abstract",
                "as",
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "do",
                "else",
                "enum",
                "extends",
                "final",
                "finally",
                "for",
                "fun",
                "func",
                "guard",
                "if",
                "implements",
                "import",
                "in",
                "interface",
                "internal",
                "is",
                "let",
                "namespace",
                "new",
                "object",
                "override",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "static",
                "struct",
                "super",
                "switch",
                "this",
                "throw",
                "throws",
                "try",
                "using",
                "val",
                "var",
                "void",
                "when",
                "while",
            ],
            Lang::C | Lang::Cpp => &[
                "auto",
                "break",
                "case",
                "class",
                "const",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "extern",
                "for",
                "goto",
                "if",
                "inline",
                "namespace",
                "new",
                "private",
                "protected",
                "public",
                "return",
                "sizeof",
                "static",
                "struct",
                "switch",
                "template",
                "this",
                "throw",
                "try",
                "typedef",
                "union",
                "using",
                "virtual",
                "void",
                "volatile",
                "while",
                "#include",
                "#define",
            ],
            Lang::Php => &[
                "abstract",
                "as",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "do",
                "echo",
                "else",
                "elseif",
                "extends",
                "final",
                "finally",
                "fn",
                "for",
                "foreach",
                "function",
                "if",
                "implements",
                "interface",
                "namespace",
                "new",
                "private",
                "protected",
                "public",
                "return",
                "static",
                "switch",
                "throw",
                "trait",
                "try",
                "use",
                "var",
                "while",
            ],
            Lang::Ruby => &[
                "alias", "and", "begin", "break", "case", "class", "def", "do", "else", "elsif",
                "end", "ensure", "for", "if", "in", "module", "next", "not", "or", "redo",
                "rescue", "retry", "return", "self", "super", "then", "unless", "until", "when",
                "while", "yield", "require",
            ],
            Lang::Css => &[
                "important",
                "media",
                "import",
                "keyframes",
                "from",
                "to",
                "and",
                "not",
                "only",
            ],
            _ => &[],
        }
    }

    fn constants(self) -> &'static [&'static str] {
        match self {
            Lang::Python => &[
                "True", "False", "None", "self", "print", "len", "range", "str", "int", "float",
                "list", "dict", "set", "tuple", "open",
            ],
            Lang::Json | Lang::JavaScript | Lang::TypeScript => &[
                "true",
                "false",
                "null",
                "undefined",
                "NaN",
                "console",
                "string",
                "number",
                "boolean",
                "any",
                "Promise",
            ],
            Lang::Yaml | Lang::Toml => &["true", "false", "null", "yes", "no"],
            Lang::Sql => &[
                "true",
                "false",
                "int",
                "integer",
                "text",
                "varchar",
                "boolean",
                "date",
                "timestamp",
                "count",
                "sum",
                "avg",
                "min",
                "max",
                "coalesce",
            ],
            Lang::Rust => &[
                "true", "false", "None", "Some", "Ok", "Err", "String", "Vec", "Option", "Result",
                "u8", "u16", "u32", "u64", "usize", "i32", "i64", "f32", "f64", "bool", "str",
            ],
            Lang::Go => &[
                "true", "false", "nil", "string", "int", "int64", "float64", "bool", "error",
                "byte",
            ],
            _ => &[
                "true", "false", "null", "nil", "int", "float", "double", "bool", "boolean",
                "string", "String", "char", "long",
            ],
        }
    }

    fn case_insensitive(self) -> bool {
        self == Lang::Sql
    }
}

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
    if first.starts_with("<!doctype")
        || first.starts_with("<html")
        || (t.starts_with('<') && has("</") && has(">"))
    {
        return Some(Lang::Html);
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
mod tests {
    use super::*;

    #[test]
    fn detects_common_languages() {
        assert_eq!(detect(r#"{"a": 1, "b": [true, null]}"#), Some(Lang::Json));
        assert_eq!(
            detect("SELECT name FROM users WHERE active = 1"),
            Some(Lang::Sql)
        );
        assert_eq!(detect("def main():\n    print('hi')"), Some(Lang::Python));
        assert_eq!(detect("fn main() {\n    let x = 1;\n}"), Some(Lang::Rust));
        assert_eq!(
            detect("const add = (a, b) => a + b;"),
            Some(Lang::JavaScript)
        );
        assert_eq!(detect("git commit -m \"Fix\""), Some(Lang::Shell));
        assert_eq!(detect("<div class=\"a\">hi</div>"), Some(Lang::Html));
        assert_eq!(detect("Meeting notes: move the review to Thursday."), None);
        assert_eq!(detect("Don't forget the milk"), None);
    }

    #[test]
    fn tokens_cover_the_whole_text() {
        for (code, lang) in [
            ("def f(x):\n    return \"é\" + 'b'  # olá\n", Lang::Python),
            ("{\"key\": [1, 2.5, \"v\"], \"ç\": null}", Lang::Json),
            ("select * from t where a = 'x' -- note", Lang::Sql),
            ("let s = `a ${b}`; /* c */ // d", Lang::JavaScript),
            ("it's a don't test", Lang::Markdown),
            ("\"\"\"doc\nstring\"\"\"\nx = 1", Lang::Python),
        ] {
            let toks = tokenize(code, lang);
            let mut at = 0;
            for (_, r) in &toks {
                assert_eq!(r.start, at, "gap in {code:?}");
                assert!(code.is_char_boundary(r.end));
                at = r.end;
            }
            assert_eq!(at, code.len(), "not covered: {code:?}");
        }
        let toks = tokenize("def f(): return 'a'  # c", Lang::Python);
        assert!(toks.iter().any(|(t, r)| *t == Tok::Keyword && &"def f(): return 'a'  # c"[r.clone()] == "def"));
        assert!(toks.iter().any(|(t, _)| *t == Tok::Str));
        assert!(toks.iter().any(|(t, _)| *t == Tok::Comment));
        // JSON keys are told apart from values.
        let j = r#"{"name": "x"}"#;
        let jt = tokenize(j, Lang::Json);
        assert!(
            jt.iter()
                .any(|(t, r)| *t == Tok::Key && &j[r.clone()] == "\"name\"")
        );
        assert!(
            jt.iter()
                .any(|(t, r)| *t == Tok::Str && &j[r.clone()] == "\"x\"")
        );
    }

    #[test]
    fn formats_json_sql_and_braces() {
        assert_eq!(
            format(r#"{"b":1,"a":[true,null]}"#, Lang::Json, 2).unwrap(),
            "{\n  \"b\": 1,\n  \"a\": [\n    true,\n    null\n  ]\n}"
        );
        assert!(format("{not json", Lang::Json, 2).is_err());
        assert_eq!(
            format(
                "select name, email from users where active = 1 and age > 18 order by name",
                Lang::Sql,
                4
            )
            .unwrap(),
            "SELECT name, email\nFROM users\nWHERE active = 1\n    AND age > 18\nORDER BY name"
        );
        // Words inside a string are left alone.
        assert_eq!(
            format("select 'from where' from t", Lang::Sql, 2).unwrap(),
            "SELECT 'from where'\nFROM t"
        );
        assert_eq!(
            format(
                "function f(a){\nif(a){\nreturn [1,\n2];\n}\n}",
                Lang::JavaScript,
                2
            )
            .unwrap(),
            "function f(a){\n  if(a){\n    return [1,\n      2];\n  }\n}"
        );
        // A brace inside a string or comment doesn't change the indent.
        assert_eq!(
            format("a {\nb = \"}\"; // }\nc\n}", Lang::Rust, 4).unwrap(),
            "a {\n    b = \"}\"; // }\n    c\n}"
        );
        // Python keeps its indentation; only spaces at line ends and extra blank lines go.
        assert_eq!(
            format(
                "def f():   \n\tx = 1\n\n\n\n    return x  \n",
                Lang::Python,
                4
            )
            .unwrap(),
            "def f():\n    x = 1\n\n    return x"
        );
    }
}
