//! The languages a text can be marked as ("Show as code"), with what the tokenizer and the standard
//! formatter in the app's `code.rs` know about each: its tags, comments and keywords. Saved in
//! `Clip` and `Snippet` (`lang`) by the variant's name.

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
            Lang::Json | Lang::Html | Lang::Css | Lang::Markdown => &[],
            _ => &["//"],
        }
    }

    pub fn block_comment(self) -> Option<(&'static str, &'static str)> {
        match self {
            Lang::Html | Lang::Markdown => Some(("<!--", "-->")),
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
}
