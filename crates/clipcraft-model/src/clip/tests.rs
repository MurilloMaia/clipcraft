use super::*;

/// The oldest rows had only these four fields: the rest read as their defaults, and unknown
/// fields (a later build's) are ignored.
#[test]
fn an_old_row_reads_with_defaults() {
    let c: Clip = serde_json::from_str(
        r#"{"id":1,"data":{"Text":"hello"},"hash":42,"created":100,"future":{"a":1}}"#,
    )
    .unwrap();
    assert_eq!((c.text(), c.hash, c.created), (Some("hello"), 42, 100));
    assert_eq!(
        (c.last_used, c.uses, c.copies, c.first_copied),
        (0, 0, 0, 0)
    );
    assert!(!c.pinned && c.sensitive.is_none() && c.expires_at.is_none());
    assert!(c.name.is_none() && c.source.is_none() && c.lang.is_none());
}

/// A pin's place is not written while 0, so a row nobody ordered is written as it always was.
#[test]
fn a_pin_place_is_written_only_when_set() {
    let mut c: Clip =
        serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
    assert!(!serde_json::to_string(&c).unwrap().contains("pin_order"));
    assert!(c.set_pinned(true));
    c.pin_order = 3;
    assert!(
        serde_json::to_string(&c)
            .unwrap()
            .contains(r#""pin_order":3"#)
    );
    assert!(c.set_pinned(false));
    assert_eq!(c.pin_order, 0);
}

/// The formatting is a field of the row that older rows lack and a row without it doesn't
/// write, and what can't be read in it never fails the row (#220).
#[test]
fn formatting_is_optional_in_a_row() {
    let mut c: Clip =
        serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
    assert!(c.rich.is_none() && !c.is_formatted());
    assert!(!serde_json::to_string(&c).unwrap().contains("rich"));
    c.rich = Rich::new(Some("<b>x</b>".into()), None);
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains(r#""rich":{"html":"<b>x</b>"}"#));
    let back: Clip = serde_json::from_str(&json).unwrap();
    assert_eq!(back.rich, c.rich);
    assert!(back.is_formatted());
    // Damaged: the item and its text load, with no formatting.
    let bad: Clip = serde_json::from_str(
        r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1,"rich":{"z":"@@"}}"#,
    )
    .unwrap();
    assert_eq!(bad.text(), Some("x"));
    assert!(bad.rich.is_none());
}

/// The snippet link (#373) packs the id and the kept mark in eight bytes and writes them as
/// two keys; whatever is in the row can't be read is no link, and never fails the row (every
/// row must read for `history.db` to open).
#[test]
fn a_snippet_link_round_trips_and_a_bad_one_is_no_link() {
    let max = (1u64 << 63) - 1;
    for (id, kept) in [(1, false), (1, true), (42, true), (max, false), (max, true)] {
        let r = SnippetRef::new(id, kept).unwrap();
        assert_eq!((r.id(), r.kept()), (id, kept));
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<SnippetRef>(&json).unwrap(), r);
    }
    assert_eq!(SnippetRef::new(0, false), None);
    assert_eq!(SnippetRef::new(1 << 63, false), None);
    assert_eq!(SnippetRef::new(u64::MAX, true), None);
    let row = |v: &str| {
        serde_json::from_str::<Clip>(&format!(
            r#"{{"id":1,"data":{{"Text":"x"}},"hash":1,"created":1,"snippet":{v}}}"#
        ))
    };
    assert_eq!(
        row(r#"{"id":7,"kept":true}"#).unwrap().snippet,
        SnippetRef::new(7, true)
    );
    for bad in [
        r#"{"id":0}"#,
        r#"{"id":9223372036854775808}"#,
        r#"{"id":18446744073709551615,"kept":true}"#,
        r#"{"id":-3}"#,
        r#"{"id":"7"}"#,
        r#"{"kept":true}"#,
        r#""x""#,
        "null",
        "[]",
    ] {
        let c = row(bad).unwrap_or_else(|e| panic!("{bad}: {e}"));
        assert_eq!(c.text(), Some("x"), "{bad}");
        assert!(c.snippet.is_none(), "{bad}");
    }
}

/// A Files item reads back as it was written, in a row with the usual fields.
#[test]
fn a_files_item_round_trips() {
    let json = r#"{"id":4,"data":{"Files":{"paths":["/Users/a/My File.txt","/tmp/b"]}},"hash":9,"created":5}"#;
    let c: Clip = serde_json::from_str(json).unwrap();
    assert_eq!(c.files().unwrap(), ["/Users/a/My File.txt", "/tmp/b"]);
    assert!(c.text().is_none() && !c.is_image() && c.secret_id().is_none());
    let again: Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(again.files(), c.files());
}

/// What each kind of item is stored as.
#[test]
fn the_kinds_of_item_are_stored_by_name() {
    let w = |d: ClipData| serde_json::to_string(&d).unwrap();
    assert_eq!(w(ClipData::Text("a".into())), r#"{"Text":"a"}"#);
    assert_eq!(
        w(ClipData::Image {
            width: 2,
            height: 3
        }),
        r#"{"Image":{"width":2,"height":3}}"#
    );
    assert_eq!(
        w(ClipData::Secret { secret_id: 7 }),
        r#"{"Secret":{"secret_id":7}}"#
    );
    assert_eq!(
        w(ClipData::Files {
            paths: vec!["/a/b.txt".into(), "C:\\x\\y.txt".into()]
        }),
        r#"{"Files":{"paths":["/a/b.txt","C:\\x\\y.txt"]}}"#
    );
    assert_eq!(
        serde_json::to_string(&Sensitive::SecretKey).unwrap(),
        r#""SecretKey""#
    );
}
