//! The languages a text can be marked as ("Show as code"), with what the tokenizer and the standard
//! formatter in the app's `code.rs` know about each: its tags, comments and keywords. Saved in
//! `Clip` and `Snippet` (`lang`) by the variant's name.

use serde::{Deserialize, Serialize};

/// A language is saved by the variant's name. A name this build does not know (a language a newer
/// ClipCraft added, or a hand-edited file) must not make the item, the snippet file or the
/// settings unreadable: the fields that hold one read it with [`lenient_lang`], as plain text.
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
    Xml,
    Css,
    Yaml,
    Toml,
    Markdown,
}

/// An optional language read leniently: a name this build does not know, or a value of another
/// type, is no language (plain text) instead of an error.
pub fn lenient_lang<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Lang>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value::<Option<Lang>>(v).ok().flatten())
}

impl Lang {
    pub const ALL: [Lang; 22] = [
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
        Lang::Xml,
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
            Lang::Xml => "XML",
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
            Lang::Xml => "xml",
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

    pub fn braces(self) -> bool {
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

    pub fn line_comment(self) -> &'static [&'static str] {
        match self {
            Lang::Python | Lang::Shell | Lang::Ruby | Lang::Yaml | Lang::Toml => &["#"],
            Lang::Sql => &["--"],
            Lang::Php => &["//", "#"],
            Lang::Json | Lang::Html | Lang::Xml | Lang::Css | Lang::Markdown => &[],
            _ => &["//"],
        }
    }

    pub fn block_comment(self) -> Option<(&'static str, &'static str)> {
        match self {
            Lang::Html | Lang::Xml | Lang::Markdown => Some(("<!--", "-->")),
            Lang::Python | Lang::Shell | Lang::Ruby | Lang::Yaml | Lang::Toml | Lang::Json => None,
            _ => Some(("/*", "*/")),
        }
    }

    pub fn keywords(self) -> &'static [&'static str] {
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

    pub fn constants(self) -> &'static [&'static str] {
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

    pub fn case_insensitive(self) -> bool {
        self == Lang::Sql
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clip or snippet stores its language by the variant's name, and the list offers every one
    /// once, each with its own tag.
    #[test]
    fn every_language_is_listed_once_and_stored_by_name() {
        let mut tags = std::collections::BTreeSet::new();
        for (i, l) in Lang::ALL.into_iter().enumerate() {
            assert!(!Lang::ALL[..i].contains(&l), "{l:?} twice");
            assert!(tags.insert(l.tag()), "{} twice", l.tag());
            assert_eq!(serde_json::to_string(&l).unwrap(), format!("\"{l:?}\""));
        }
        assert_eq!(serde_json::to_string(&Lang::CSharp).unwrap(), r#""CSharp""#);
    }

    /// XML is a language of its own, written and read by name, with the HTML comment form.
    #[test]
    fn xml_is_saved_by_name_and_has_its_own_tag() {
        assert_eq!(serde_json::to_string(&Lang::Xml).unwrap(), r#""Xml""#);
        assert_eq!(serde_json::from_str::<Lang>(r#""Xml""#).unwrap(), Lang::Xml);
        assert_ne!(Lang::Xml.tag(), Lang::Html.tag());
        assert_eq!(Lang::Xml.block_comment(), Lang::Html.block_comment());
    }

    /// The three places a language is stored (a history item, a snippet, the settings) keep
    /// loading when they name a language this build lacks: the item, the snippet and the other
    /// settings are all there, shown as plain text. `Xml` round-trips.
    #[test]
    fn items_snippets_and_settings_with_an_unknown_language_still_load() {
        let clip = |lang: &str| {
            format!(r#"{{"id":1,"data":{{"Text":"t"}},"hash":1,"created":1,"lang":"{lang}"}}"#)
        };
        let c: crate::Clip = serde_json::from_str(&clip("Klingon")).unwrap();
        assert_eq!((c.text(), c.lang), (Some("t"), None));
        let c: crate::Clip = serde_json::from_str(&clip("Xml")).unwrap();
        assert_eq!(c.lang, Some(Lang::Xml));
        let back: crate::Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.lang, Some(Lang::Xml));

        let snippet = |lang: &str| {
            format!(r#"{{"id":2,"title":"T","content":"c","uses":4,"lang":"{lang}"}}"#)
        };
        let s: crate::Snippet = serde_json::from_str(&snippet("Klingon")).unwrap();
        assert_eq!((s.content.as_str(), s.uses, s.lang), ("c", 4, None));
        let s: crate::Snippet = serde_json::from_str(&snippet("Xml")).unwrap();
        assert_eq!(s.lang, Some(Lang::Xml));

        let settings = |lang: &str| {
            format!(r#"{{"code_indent":3,"code_default_lang":"{lang}"}}"#).into_bytes()
        };
        let st = crate::Settings::from_file(&settings("Klingon")).unwrap();
        assert_eq!((st.code_indent, st.code_default_lang), (3, None));
        let st = crate::Settings::from_file(&settings("Xml")).unwrap();
        assert_eq!(st.code_default_lang, Some(Lang::Xml));
    }

    #[derive(Deserialize)]
    struct Holder {
        #[serde(default, deserialize_with = "lenient_lang")]
        lang: Option<Lang>,
    }

    /// A name this build does not know reads as plain text; known names, null and a missing field
    /// read as they always did.
    #[test]
    fn an_unknown_language_name_reads_as_plain_text() {
        let read = |j: &str| serde_json::from_str::<Holder>(j).unwrap().lang;
        assert_eq!(read(r#"{"lang":"Xml"}"#), Some(Lang::Xml));
        assert_eq!(read(r#"{"lang":"Rust"}"#), Some(Lang::Rust));
        assert_eq!(read(r#"{"lang":"Klingon"}"#), None);
        assert_eq!(read(r#"{"lang":42}"#), None);
        assert_eq!(read(r#"{"lang":null}"#), None);
        assert_eq!(read("{}"), None);
    }
}
