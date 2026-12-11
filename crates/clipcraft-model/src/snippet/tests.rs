use super::*;

/// A snippets file from before folders in folders (#229) reads, and is written back without
/// any of the tree's fields; a folder that uses them writes them.
#[test]
fn the_trees_fields_are_written_only_when_used() {
    let old = r#"[{"id":1,"name":"Replies","enabled":true,"snippets":[
            {"id":2,"title":"Thanks","content":"Thank you","image":null,"hotkey":"","created":5,"uses":3,"lang":null,"description":""}
        ],"hotkey":"Ctrl+Alt+R"}]"#;
    let folders: Vec<Folder> = serde_json::from_str(old).unwrap();
    assert_eq!(
        (folders[0].parent, folders[0].loose, folders[0].collapsed),
        (None, false, false)
    );
    let written = serde_json::to_string(&folders).unwrap();
    for key in ["parent", "loose", "collapsed"] {
        assert!(!written.contains(key), "{key} in {written}");
    }
    assert!(written.contains(r#""hotkey":"Ctrl+Alt+R""#));

    let sub = Folder {
        id: 9,
        parent: Some(1),
        loose: true,
        collapsed: true,
        ..Folder::default()
    };
    let written = serde_json::to_string(&sub).unwrap();
    assert!(
        written.contains(r#""parent":1,"loose":true,"collapsed":true"#),
        "{written}"
    );
    let back: Folder = serde_json::from_str(&written).unwrap();
    assert_eq!(
        (back.parent, back.loose, back.collapsed),
        (Some(1), true, true)
    );
}

/// #360: `share_with_ai` is written only when the folder is kept away from AI tools, so a
/// file from before (or one that never uses it) is written back byte for byte; it reads as
/// shared when missing, a boolean as it is, and anything else as kept away.
#[test]
fn share_with_ai_is_written_only_when_false() {
    let old = r#"[{"id":1,"name":"Replies","enabled":true,"snippets":[],"hotkey":"Ctrl+Alt+R"}]"#;
    let folders: Vec<Folder> = serde_json::from_str(old).unwrap();
    assert!(folders[0].share_with_ai);
    assert!(Folder::default().share_with_ai);
    let written = serde_json::to_string(&folders).unwrap();
    assert!(!written.contains("share_with_ai"), "{written}");
    assert_eq!(serde_json::to_string(&folders).unwrap(), written);

    let kept = Folder {
        share_with_ai: false,
        ..folders[0].clone()
    };
    let written = serde_json::to_string(&kept).unwrap();
    assert!(written.contains(r#""share_with_ai":false"#), "{written}");
    let back: Folder = serde_json::from_str(&written).unwrap();
    assert!(!back.share_with_ai);

    for (value, shared) in [
        ("true", true),
        ("false", false),
        (r#""no""#, false),
        ("0", false),
        (r#"{"mode":"later"}"#, false),
        ("null", false),
    ] {
        let text = format!(
            r#"{{"id":1,"name":"F","enabled":true,"snippets":[],"share_with_ai":{value}}}"#
        );
        let f: Folder = serde_json::from_str(&text).unwrap();
        assert_eq!(f.share_with_ai, shared, "{value}");
    }
}

/// #368: `kept_by_deletion` is written only when set, survives a round trip, is false in a
/// file from before, and a value this build cannot read never costs the folder.
#[test]
fn kept_by_deletion_is_written_only_when_set() {
    let old = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"hotkey":""}"#;
    let f: Folder = serde_json::from_str(old).unwrap();
    assert!(!f.kept_by_deletion);
    assert!(
        !serde_json::to_string(&f)
            .unwrap()
            .contains("kept_by_deletion")
    );
    let marked = Folder {
        kept_by_deletion: true,
        ..f
    };
    let back: Folder = serde_json::from_str(&serde_json::to_string(&marked).unwrap()).unwrap();
    assert!(back.kept_by_deletion);
    for value in [r#""yes""#, "1", "null", "{}"] {
        let text = format!(
            r#"{{"id":1,"name":"F","enabled":true,"snippets":[],"kept_by_deletion":{value}}}"#
        );
        let f: Folder = serde_json::from_str(&text).unwrap();
        assert!(!f.kept_by_deletion, "{value}");
    }
}

/// #360: a folder's `origin` is written only for a folder an AI tool made, survives a round
/// trip, and a value this build cannot read never costs the folder.
#[test]
fn a_folders_origin_is_written_only_when_set() {
    let old = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"hotkey":""}"#;
    let f: Folder = serde_json::from_str(old).unwrap();
    assert!(f.origin.is_none() && !f.made_by_ai());
    assert!(!serde_json::to_string(&f).unwrap().contains("origin"));
    let made = Folder {
        origin: Some(Origin::ai("Claude Desktop", "c2", 1_700_000_000)),
        ..f
    };
    let back: Folder = serde_json::from_str(&serde_json::to_string(&made).unwrap()).unwrap();
    assert!(back.made_by_ai());
    assert_eq!(back.origin.unwrap().client_id, "c2");
    let odd = r#"{"id":1,"name":"F","enabled":true,"snippets":[],"origin":"later"}"#;
    let f: Folder = serde_json::from_str(odd).unwrap();
    assert!(f.origin.is_none());
}

/// Only a snippet's title and content are required; everything added later reads as empty.
#[test]
fn a_snippet_needs_only_its_title_and_content() {
    let s: Snippet = serde_json::from_str(r#"{"id":4,"title":"Min","content":"c"}"#).unwrap();
    assert_eq!((s.image, s.uses, s.created, s.lang), (None, 0, 0, None));
    assert!(s.hotkey.is_empty() && s.description.is_empty());
    let back: Snippet = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(
        (back.id, back.title, back.content),
        (4, "Min".into(), "c".into())
    );
}

/// A snippet file from before `origin` reads, and is written back with no `origin`; one an AI
/// tool made keeps its origin through a round trip; an origin a newer build wrote differently
/// never loses the snippet.
#[test]
fn origin_is_written_only_for_a_snippet_an_ai_tool_made() {
    let old = r#"{"id":4,"title":"Min","content":"c","image":null,"hotkey":"","created":5,"uses":3,"lang":null,"description":""}"#;
    let s: Snippet = serde_json::from_str(old).unwrap();
    assert!(s.origin.is_none() && !s.made_by_ai());
    assert_eq!(serde_json::to_string(&s).unwrap(), old);

    let ai = Snippet {
        origin: Some(Origin::ai("Claude Desktop", "c2", 1_700_000_000)),
        ..s
    };
    let written = serde_json::to_string(&ai).unwrap();
    assert!(
        written.ends_with(
            r#""origin":{"kind":"ai","client":"Claude Desktop","client_id":"c2","at":1700000000}}"#
        ),
        "{written}"
    );
    let back: Snippet = serde_json::from_str(&written).unwrap();
    assert_eq!(back.origin, ai.origin);
    assert!(back.made_by_ai());

    // The person's edit is remembered, and only on a snippet that has an origin.
    let mut back = back;
    back.mark_edited();
    assert!(
        serde_json::to_string(&back)
            .unwrap()
            .contains(r#""edited":true"#)
    );
    let mut plain: Snippet = serde_json::from_str(old).unwrap();
    plain.mark_edited();
    assert!(plain.origin.is_none());
}

#[test]
fn an_origin_this_build_cannot_read_never_loses_the_snippet() {
    for bad in ["5", r#""ai""#, "[1]", r#"{"kind":7}"#, "null"] {
        let json = format!(r#"{{"id":4,"title":"T","content":"c","origin":{bad}}}"#);
        let s: Snippet = serde_json::from_str(&json).unwrap();
        assert_eq!((s.id, s.title.as_str()), (4, "T"), "{bad}");
        assert!(s.origin.is_none(), "{bad}");
    }
    // A kind this build does not know is kept, and is not an AI tool; extra fields are fine.
    let s: Snippet = serde_json::from_str(
        r#"{"id":4,"title":"T","content":"c","origin":{"kind":"import","client":"x","at":3,"new":true}}"#,
    )
    .unwrap();
    let o = s.origin.as_ref().unwrap();
    assert_eq!((o.kind.as_str(), o.at), ("import", 3));
    assert!(!s.made_by_ai());
}
