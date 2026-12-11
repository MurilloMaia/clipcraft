use super::*;

fn copy(text: Option<&str>, id: Option<u64>, keep: Option<KeepCopy>) -> ClipboardCopy {
    ClipboardCopy {
        text: text.map(str::to_string),
        clip_id: id,
        keep,
    }
}

#[test]
fn a_copy_names_text_or_an_item_and_nothing_else() {
    assert!(copy(Some("x"), None, None).check().is_ok());
    assert!(copy(Some("x"), None, Some(KeepCopy::None)).check().is_ok());
    assert!(copy(None, Some(3), None).check().is_ok());
    for bad in [
        copy(None, None, None),
        copy(Some("x"), Some(3), None),
        copy(Some(" \n"), None, None),
        copy(None, Some(3), Some(KeepCopy::History)),
        copy(Some(&"x".repeat(MAX_COPY_CHARS + 1)), None, None),
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    assert!(
        copy(Some(&"x".repeat(MAX_COPY_CHARS)), None, None)
            .check()
            .is_ok()
    );
}

#[test]
fn a_queue_has_two_to_twenty_of_one_kind() {
    let ids = |n: u64| QueueLoad {
        ids: (1..=n).collect(),
        items: vec![],
    };
    assert!(ids(2).check().is_ok() && ids(MAX_QUEUE as u64).check().is_ok());
    assert!(ids(1).check().is_err() && ids(MAX_QUEUE as u64 + 1).check().is_err());
    let both = QueueLoad {
        ids: vec![1, 2],
        items: vec!["a".into(), "b".into()],
    };
    assert!(both.check().is_err());
    assert!(QueueLoad::default_empty().check().is_err());
    let texts = QueueLoad {
        ids: vec![],
        items: vec!["a".into(), " ".into()],
    };
    assert!(texts.check().is_err());
}

#[test]
fn a_pin_title_goes_with_a_pin() {
    let pin = |pinned, title: Option<&str>| HistoryPin {
        id: 1,
        pinned,
        title: title.map(str::to_string),
    };
    assert!(pin(true, Some("Wi-Fi")).check().is_ok());
    assert!(pin(false, None).check().is_ok());
    assert!(pin(false, Some("Wi-Fi")).check().is_err());
    assert!(pin(true, Some(" ")).check().is_err());
    assert!(
        pin(true, Some(&"t".repeat(MAX_PIN_TITLE_CHARS + 1)))
            .check()
            .is_err()
    );
}

#[test]
fn unknown_fields_and_empty_names_are_refused() {
    assert!(serde_json::from_str::<ClipboardCopy>(r#"{"text":"a","x":1}"#).is_err());
    assert!(serde_json::from_str::<QueueLoad>(r#"{"ids":[1,2],"x":1}"#).is_err());
    assert!(serde_json::from_str::<SecretOpen>(r#"{"name":"a","value":"b"}"#).is_err());
    assert!(
        SecretOpen { name: " ".into() }.check().is_err()
            && SecretOpen {
                name: "n".repeat(MAX_SECRET_NAME_CHARS + 1)
            }
            .check()
            .is_err()
            && SecretOpen {
                name: "Wi-Fi".into()
            }
            .check()
            .is_ok()
    );
}

impl QueueLoad {
    fn default_empty() -> Self {
        QueueLoad {
            ids: vec![],
            items: vec![],
        }
    }
}
