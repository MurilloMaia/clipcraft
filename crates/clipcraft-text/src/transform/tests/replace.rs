use super::*;

fn plain(find: &str, with: &str) -> Replace {
    Replace {
        find: find.into(),
        with: with.into(),
        regex: false,
    }
}

fn re(find: &str, with: &str) -> Replace {
    Replace {
        find: find.into(),
        with: with.into(),
        regex: true,
    }
}

fn run(r: &Replace, text: &str) -> Result<String, TransformError> {
    SearchReplace.try_apply(text, r)
}

#[test]
fn plain_replaces_every_occurrence_literally() {
    assert_eq!(run(&plain(",", ";"), "a,b,c").unwrap(), "a;b;c");
    assert_eq!(
        run(&plain("cat", "dog"), "cat concat").unwrap(),
        "dog condog"
    );
    // Nothing in a plain pair is special: dots, stars, dollars and backslashes are themselves.
    assert_eq!(run(&plain("a.b", "$1"), "a.b axb").unwrap(), "$1 axb");
    assert_eq!(run(&plain("(*)", "\\n"), "x(*)y").unwrap(), "x\\ny");
    // Case counts, and Unicode is matched as written.
    assert_eq!(run(&plain("Ação", "x"), "ação Ação").unwrap(), "ação x");
    assert_eq!(run(&plain("ß", "ss"), "Straße").unwrap(), "Strasse");
    // The replacement may be empty: the match is deleted.
    assert_eq!(run(&plain(" ", ""), "a b c").unwrap(), "abc");
    // Matches do not overlap or run again over what was written.
    assert_eq!(run(&plain("aa", "a"), "aaaa").unwrap(), "aa");
    assert_eq!(run(&plain("a", "aa"), "aa").unwrap(), "aaaa");
}

#[test]
fn plain_works_across_lines() {
    assert_eq!(run(&plain("\n", ", "), "a\nb\nc").unwrap(), "a, b, c");
    assert_eq!(run(&plain("\r\n", "\n"), "a\r\nb\r\n").unwrap(), "a\nb\n");
}

#[test]
fn an_empty_find_changes_nothing() {
    assert_eq!(run(&plain("", "x"), "abc").unwrap(), "abc");
    assert_eq!(run(&re("", "x"), "abc").unwrap(), "abc");
    assert_eq!(run(&Replace::default(), "abc").unwrap(), "abc");
    assert!(Replace::default().is_empty());
    assert!(!plain("a", "").is_empty());
}

#[test]
fn regex_replaces_with_a_pattern() {
    assert_eq!(run(&re(r"\d+", "#"), "a1 b22 c333").unwrap(), "a# b# c#");
    assert_eq!(run(&re(r"\s+", " "), "a  b \t\n c").unwrap(), "a b c");
    assert_eq!(run(&re("a|b", "-"), "abc").unwrap(), "--c");
    // Case-insensitive through the pattern's own flag.
    assert_eq!(
        run(&re("(?i)hello", "bye"), "Hello HELLO").unwrap(),
        "bye bye"
    );
}

#[test]
fn regex_capture_groups_are_used_in_the_replacement() {
    // Swap two words.
    assert_eq!(
        run(&re(r"(\w+) (\w+)", "$2 $1"), "hello world").unwrap(),
        "world hello"
    );
    // Dates: 2026-12-14 to 14/12/2026, with named groups.
    assert_eq!(
        run(
            &re(r"(?P<y>\d{4})-(?P<m>\d{2})-(?P<d>\d{2})", "${d}/${m}/${y}"),
            "on 2026-12-14 and 2027-01-02"
        )
        .unwrap(),
        "on 14/12/2026 and 02/01/2027"
    );
    // `$$` is a dollar sign, and a group that does not exist is empty.
    assert_eq!(run(&re("a", "$$"), "a").unwrap(), "$");
    assert_eq!(run(&re("a", "[$9]"), "a").unwrap(), "[]");
    // Braces keep a group apart from the text after it.
    assert_eq!(run(&re("(a)", "${1}1"), "a").unwrap(), "a1");
    // In a plain pair `$1` is just text.
    assert_eq!(run(&plain("(a)", "$1"), "(a)").unwrap(), "$1");
}

#[test]
fn regex_replacement_escapes_make_line_breaks_and_tabs() {
    assert_eq!(run(&re(",", r"\n"), "a,b,c").unwrap(), "a\nb\nc");
    assert_eq!(run(&re(",", r"\t"), "a,b").unwrap(), "a\tb");
    assert_eq!(run(&re("/", r"\\"), "a/b").unwrap(), "a\\b");
    // Another backslash stays as it is.
    assert_eq!(run(&re("x", r"\d"), "x").unwrap(), "\\d");
    assert_eq!(run(&re("x", r"end\"), "x").unwrap(), "end\\");
    // In a plain pair a backslash is just a backslash.
    assert_eq!(run(&plain(",", r"\n"), "a,b").unwrap(), "a\\nb");
}

#[test]
fn regex_anchors_work_on_every_line() {
    assert_eq!(run(&re("^", "> "), "a\nb\nc").unwrap(), "> a\n> b\n> c");
    assert_eq!(run(&re("$", ";"), "a\nb").unwrap(), "a;\nb;");
    assert_eq!(run(&re(r"^\s+|\s+$", ""), "  a  \n  b  ").unwrap(), "a\nb");
    // Windows line breaks: `$` stops before the `\r`.
    assert_eq!(run(&re("$", ";"), "a\r\nb").unwrap(), "a;\r\nb;");
}

#[test]
fn regex_matches_unicode_and_leaves_the_rest() {
    assert_eq!(
        run(&re(r"\p{L}+", "w"), "ação, 日本 and 1").unwrap(),
        "w, w w 1"
    );
    assert_eq!(run(&re("é", "e"), "café").unwrap(), "cafe");
}

#[test]
fn an_invalid_pattern_is_an_error_and_says_what() {
    for bad in ["(", "[a-", "a{2,1}", "*a", r"\", "(?<=a)b"] {
        let err = run(&re(bad, "x"), "text").unwrap_err();
        let TransformError::InvalidPattern { reason } = err else {
            panic!("{bad:?}: {err:?}");
        };
        assert!(!reason.is_empty() && !reason.contains('\n'), "{reason:?}");
    }
    // Whatever the text is, even an empty one.
    assert!(run(&re("(", "x"), "").is_err());
    // The same text is fine as a plain search.
    assert_eq!(run(&plain("(", "x"), "a(b").unwrap(), "axb");
}

#[test]
fn a_pattern_that_is_too_big_is_refused_not_run() {
    let err = run(&re(r"(\w{1000}){1000}", "x"), "text").unwrap_err();
    assert!(
        matches!(err, TransformError::InvalidPattern { .. }),
        "{err:?}"
    );
}

#[test]
fn a_long_text_with_a_hard_looking_pattern_still_finishes() {
    // No backtracking: this takes time in proportion to the text.
    let text = "a".repeat(200_000);
    assert_eq!(run(&re("(a+)+$", "b"), &text).unwrap(), "b");
    assert_eq!(run(&plain("a", "bb"), &text).unwrap().len(), 400_000);
}

#[test]
fn the_pair_reads_back_from_settings_and_a_short_one_is_completed() {
    let r = re("a(b)", "$1");
    let s = serde_json::to_string(&r).unwrap();
    assert_eq!(serde_json::from_str::<Replace>(&s).unwrap(), r);
    assert_eq!(
        serde_json::from_str::<Replace>(r#"{"find":"x"}"#).unwrap(),
        plain("x", "")
    );
}
