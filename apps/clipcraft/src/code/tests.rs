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
fn xml_is_told_from_html_by_the_declaration_and_the_element_names() {
    // A declaration, whatever follows.
    assert_eq!(
        detect("<?xml version=\"1.0\"?>\n<div>x</div>"),
        Some(Lang::Xml)
    );
    // Tags that are not HTML elements: what AI prompts are written in.
    for text in [
        "<role>You are a reviewer.</role>\n<task>Check the diff.</task>",
        "<constraints>\n  <rule>Be brief.</rule>\n</constraints>",
        "<rss version=\"2.0\"><channel/></rss>",
        "<my-widget>x</my-widget>",
        "<empty-element />",
        "<!-- note --><config><a b=\"1\"/></config>",
    ] {
        assert_eq!(detect(text), Some(Lang::Xml), "{text}");
    }
    // Real HTML elements, as a document or as a fragment.
    for text in [
        "<!DOCTYPE html>\n<html><body><p>hi</p></body></html>",
        "<!doctype html>",
        "<html lang=\"en\">",
        "<div class=\"a\">hi</div>",
        "<p>One</p>\n<p>Two</p>",
        "<DIV>shout</DIV>",
        "<ul><li>a</li></ul>",
        "<br/>",
    ] {
        assert_eq!(detect(text), Some(Lang::Html), "{text}");
    }
    // Mixed: the first element decides.
    assert_eq!(
        detect("<instructions>Use <code>x</code> and <b>y</b>.</instructions>"),
        Some(Lang::Xml)
    );
    assert_eq!(
        detect("<div><my-widget>w</my-widget></div>"),
        Some(Lang::Html)
    );
    // Text that starts with `<` but not with a tag (#381 review): a link in angle brackets,
    // an address in a quoted mail, a generic's type parameters.
    for text in [
        "<https://example.com/>",
        "<https://example.com/> and </more>",
        "<john@example.com> wrote:\n> hi\n</quote>",
        "<T extends Foo>(x: T) => <Bar/>",
    ] {
        assert_ne!(detect(text), Some(Lang::Xml), "{text}");
        assert_ne!(detect(text), Some(Lang::Html), "{text}");
    }
    // A bare attribute is fine in an HTML element only; names may hold digits, dots, dashes.
    assert_eq!(detect("<input disabled>x</input>"), Some(Lang::Html));
    assert_eq!(detect("<a.b-c1 x='1'/>"), Some(Lang::Xml));
    assert_eq!(detect("<ns:item id = \"1\">x</ns:item>"), Some(Lang::Xml));
    // An angle bracket in prose, or an opening tag nothing closes, is not markup.
    assert_eq!(detect("<role> is what the prompt starts with"), None);
    assert_eq!(detect("1 < 2 and 3 > 2 </ok>"), None);
}

#[test]
fn the_html_element_list_is_sorted_and_lower_case() {
    assert!(HTML_ELEMENTS.windows(2).all(|w| w[0] < w[1]));
    assert!(HTML_ELEMENTS.iter().all(|e| {
        e.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    }));
    for e in ["div", "H1", "Table", "svg-not"] {
        assert_eq!(is_html_element(e), e != "svg-not", "{e}");
    }
}

/// The text of the pieces of one kind.
fn pieces(code: &str, lang: Lang, kind: Tok) -> Vec<&str> {
    tokenize(code, lang)
        .into_iter()
        .filter(|(t, _)| *t == kind)
        .map(|(_, r)| &code[r])
        .collect()
}

#[test]
fn xml_tokens_tell_tags_attributes_values_comments_and_entities_apart() {
    let code = "<?xml version=\"1.0\"?>\n<!DOCTYPE note>\n<!-- c -->\n<note id=\"7\" lang='en' flag>\n  Tom &amp; Jerry &#38; co &lt;3\n  <![CDATA[<raw> & text]]>\n  <br/>\n</note>";
    let x = Lang::Xml;
    assert_eq!(pieces(code, x, Tok::Keyword), ["note", "br", "note"]);
    assert_eq!(pieces(code, x, Tok::Key), ["id", "lang", "flag"]);
    assert_eq!(
        pieces(code, x, Tok::Str),
        ["\"7\"", "'en'", "<![CDATA[<raw> & text]]>"]
    );
    assert_eq!(pieces(code, x, Tok::Comment), ["<!-- c -->"]);
    assert_eq!(
        pieces(code, x, Tok::Constant),
        [
            "<?xml version=\"1.0\"?>",
            "<!DOCTYPE note>",
            "&amp;",
            "&#38;",
            "&lt;"
        ]
    );
    // Text between tags is plain, and a quote there is not a string.
    let tokens = tokenize("<a>it's \"q\"</a>", x);
    assert!(
        tokens
            .iter()
            .any(|(t, r)| *t == Tok::Plain && "<a>it's \"q\"</a>"[r.clone()].contains("it's"))
    );
    assert!(!tokens.iter().any(|(t, _)| *t == Tok::Str));
}

#[test]
fn xml_tokens_cover_any_text_even_when_it_is_broken() {
    for code in [
        "",
        "<",
        "</",
        "a < b && c > d &",
        "<a",
        "<a b=\"unclosed",
        "<a b='x'",
        "<a <b>c</b>",
        "<!-- never closed",
        "<![CDATA[ never",
        "<?xml",
        "<!DOCTYPE",
        "&;&#;&verylongentityname;",
        "<é ç=\"ü\">ö &é; </é>",
        "<a b=>/ = />",
    ] {
        let toks = tokenize(code, Lang::Xml);
        let mut at = 0;
        for (_, r) in &toks {
            assert_eq!(r.start, at, "gap in {code:?}");
            assert!(code.is_char_boundary(r.end), "{code:?}");
            at = r.end;
        }
        assert_eq!(at, code.len(), "not covered: {code:?}");
    }
    // An unclosed comment colors to the end, nothing after it escapes.
    let code = "<a/><!-- x <b>";
    assert_eq!(pieces(code, Lang::Xml, Tok::Comment), ["<!-- x <b>"]);
}

#[test]
fn xml_has_no_formatter_of_its_own_and_only_tidies() {
    assert_eq!(
        format("<a>  \n\n\n\n<b/>   \n</a>\n", Lang::Xml, 2).unwrap(),
        "<a>\n\n<b/>\n</a>"
    );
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
    assert!(
        toks.iter()
            .any(|(t, r)| *t == Tok::Keyword && &"def f(): return 'a'  # c"[r.clone()] == "def")
    );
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
