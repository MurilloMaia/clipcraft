use super::*;

#[test]
fn blanks_between_tokens_go_and_nothing_else_changes() {
    let pretty = "{\n  \"b\": [1, 2.0, 1E5],\n  \"a\": {\"x y\": \"  keep  this \\\" and \\\\ \"},\n  \"n\": null\n}\n";
    assert_eq!(
        minify(pretty).as_deref(),
        Some(r#"{"b":[1,2.0,1E5],"a":{"x y":"  keep  this \" and \\ "},"n":null}"#)
    );
    assert_eq!(minify("[ 1 , 2 ]").as_deref(), Some("[1,2]"));
    assert_eq!(minify(" \"a b\" ").as_deref(), Some("\"a b\""));
    assert_eq!(minify("\r\n{ }\r\n").as_deref(), Some("{}"));
    assert_eq!(
        minify("{\"é\": \"日本 語\"}").as_deref(),
        Some("{\"é\":\"日本 語\"}")
    );
}

#[test]
fn what_is_not_json_or_is_already_minified_gives_nothing() {
    for t in [
        "",
        "{",
        "{'a': 1}",
        "{\"a\": 1,}",
        "[1, 2] [3]",
        "{\"a\": 1} trailing",
        "hello world",
        "{a: 1}",
        "// comment\n{}",
        "NaN",
    ] {
        assert_eq!(minify(t), None, "{t:?}");
    }
    for t in ["{}", "[1,2]", "\"a b\"", "{\"a\":[true,false,null]}", "42"] {
        assert_eq!(minify(t), None, "already minimal: {t:?}");
    }
}
