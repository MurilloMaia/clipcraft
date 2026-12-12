use super::*;

fn create() -> SnippetCreate {
    SnippetCreate {
        title: "Deploy".into(),
        content: "kubectl rollout status".into(),
        folder: None,
        description: None,
        lang: None,
    }
}

#[test]
fn a_create_needs_a_title_and_text_within_the_limits() {
    assert!(create().check().is_ok());
    let long = |n: usize| "x".repeat(n);
    for bad in [
        SnippetCreate {
            title: "  ".into(),
            ..create()
        },
        SnippetCreate {
            content: "\n ".into(),
            ..create()
        },
        SnippetCreate {
            title: long(MAX_TITLE_CHARS + 1),
            ..create()
        },
        SnippetCreate {
            content: long(MAX_CONTENT_CHARS + 1),
            ..create()
        },
        SnippetCreate {
            folder: Some(long(MAX_FOLDER_CHARS + 1)),
            ..create()
        },
        SnippetCreate {
            description: Some(long(MAX_DESCRIPTION_CHARS + 1)),
            ..create()
        },
        SnippetCreate {
            lang: Some(long(MAX_LANG_CHARS + 1)),
            ..create()
        },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let at_the_limit = SnippetCreate {
        title: long(MAX_TITLE_CHARS),
        content: long(MAX_CONTENT_CHARS),
        ..create()
    };
    assert!(at_the_limit.check().is_ok());
}

#[test]
fn a_batch_create_has_from_one_to_fifty_items_that_each_pass_the_single_checks() {
    let batch = |n: usize| SnippetsCreate {
        items: vec![create(); n],
    };
    assert!(batch(1).check().is_ok());
    assert!(batch(MAX_SNIPPETS_CREATE_ITEMS).check().is_ok());
    assert!(batch(0).check().is_err(), "nothing to save");
    assert!(batch(MAX_SNIPPETS_CREATE_ITEMS + 1).check().is_err());
    // An item that is wrong is named by its index, counting from 0.
    let mut items = vec![create(); 3];
    items[2].title = " ".into();
    let e = SnippetsCreate { items }.check().unwrap_err();
    assert!(e.0.starts_with("items[2]: "), "{}", e.0);
    // The texts together stay within one request.
    let big = SnippetCreate {
        content: "x".repeat(MAX_CONTENT_CHARS),
        ..create()
    };
    let many = SnippetsCreate {
        items: vec![big; MAX_SNIPPETS_CREATE_ITEMS],
    };
    assert!(many.check().is_err());
    assert!(serde_json::from_str::<SnippetsCreate>(r#"{"items":[],"x":1}"#).is_err());
    assert!(serde_json::from_str::<SnippetsCreate>(r#"{"items":[{"title":"a"}]}"#).is_err());
}

#[test]
fn an_update_names_something_to_change() {
    let none = SnippetUpdate {
        id: 1,
        title: None,
        content: None,
        description: None,
        lang: None,
        folder: None,
    };
    assert!(none.check().is_err());
    for one in [
        SnippetUpdate {
            title: Some("T".into()),
            ..none.clone()
        },
        SnippetUpdate {
            lang: Some(LANG_PLAIN.into()),
            ..none.clone()
        },
        SnippetUpdate {
            description: Some(String::new()),
            ..none.clone()
        },
        SnippetUpdate {
            folder: Some("A/B".into()),
            ..none.clone()
        },
    ] {
        assert!(one.check().is_ok(), "{one:?}");
    }
    // A title or text cannot be taken away, a description can.
    assert!(
        SnippetUpdate {
            title: Some(" ".into()),
            ..none.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        SnippetUpdate {
            content: Some(String::new()),
            ..none
        }
        .check()
        .is_err()
    );
}

#[test]
fn a_delete_names_ids_or_a_folder_within_the_limits() {
    let ids = |n: usize| SnippetDelete {
        ids: (1..=n as u64).collect(),
        folder: None,
    };
    let folder = |f: &str| SnippetDelete {
        ids: Vec::new(),
        folder: Some(f.into()),
    };
    assert!(ids(1).check().is_ok());
    assert!(ids(MAX_SNIPPET_DELETE_IDS).check().is_ok());
    assert!(ids(MAX_SNIPPET_DELETE_IDS + 1).check().is_err());
    assert!(ids(0).check().is_err(), "nothing named");
    assert!(folder("Support/Mail").check().is_ok());
    assert!(
        folder("  ").check().is_err(),
        "a blank folder names nothing"
    );
    assert!(folder(&"x".repeat(MAX_FOLDER_CHARS + 1)).check().is_err());
    let both = SnippetDelete {
        ids: vec![1],
        folder: Some("A".into()),
    };
    assert!(both.check().is_err(), "ids or a folder, never both");
    assert!(serde_json::from_str::<SnippetDelete>(r#"{"ids":[1],"all":true}"#).is_err());
    assert!(serde_json::from_str::<SnippetDelete>(r#"{"ids":["1"]}"#).is_err());
}

#[test]
fn from_history_limits_and_unknown_fields() {
    let ok = SnippetFromHistory {
        clip_id: 3,
        folder: Some("Notes".into()),
        title: Some("T".into()),
    };
    assert!(ok.check().is_ok());
    assert!(
        SnippetFromHistory {
            title: Some(String::new()),
            ..ok.clone()
        }
        .check()
        .is_err()
    );
    assert!(serde_json::from_str::<SnippetFromHistory>(r#"{"clip_id":1,"text":"x"}"#).is_err());
    assert!(serde_json::from_str::<SnippetCreate>(r#"{"title":"a","content":"b","x":1}"#).is_err());
}
