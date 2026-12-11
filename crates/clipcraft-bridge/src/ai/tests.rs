use super::*;

#[test]
fn the_token_never_shows_in_debug_output() {
    let c = Credentials {
        client_id: "c1".into(),
        token: "sekrit-token".into(),
    };
    assert!(!format!("{c:?}").contains("sekrit"));
    let s = PairStatus::approved("c1".into(), "sekrit-token".into());
    assert!(!format!("{s:?}").contains("sekrit"));
}

#[test]
fn credentials_are_short_plain_words() {
    let ok = |id: &str, token: &str| {
        Credentials {
            client_id: id.into(),
            token: token.into(),
        }
        .is_valid()
    };
    assert!(ok("c1", &"a".repeat(64)));
    assert!(!ok("", "t"));
    assert!(!ok("c1", ""));
    assert!(!ok("c 1", "t"));
    assert!(!ok("c1", "t\n"));
    assert!(!ok("c1", &"a".repeat(MAX_CREDENTIAL_CHARS + 1)));
}

#[test]
fn list_limits_are_checked() {
    let base = ListParams {
        folder: None,
        query: None,
        limit: 20,
        cursor: None,
    };
    assert!(base.check().is_ok());
    for limit in [0, MAX_LIST_LIMIT + 1] {
        assert!(
            ListParams {
                limit,
                ..base.clone()
            }
            .check()
            .is_err()
        );
    }
    assert!(
        ListParams {
            limit: MAX_LIST_LIMIT,
            ..base.clone()
        }
        .check()
        .is_ok()
    );
    let long = Some("x".repeat(MAX_QUERY_CHARS + 1));
    assert!(
        ListParams {
            query: long.clone(),
            ..base.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        ListParams {
            folder: long,
            ..base.clone()
        }
        .check()
        .is_err()
    );
    assert!(
        ListParams {
            cursor: Some("x".repeat(MAX_CURSOR_CHARS + 1)),
            ..base
        }
        .check()
        .is_err()
    );
}

#[test]
fn answers_are_limited() {
    let mut a = Answers::new();
    assert!(check_answers(&a).is_ok());
    a.insert("Name".into(), "x".repeat(MAX_ANSWER_VALUE_CHARS));
    assert!(check_answers(&a).is_ok());
    a.insert("Name".into(), "x".repeat(MAX_ANSWER_VALUE_CHARS + 1));
    assert!(check_answers(&a).is_err());
    let many: Answers = (0..=MAX_ANSWERS)
        .map(|i| (i.to_string(), String::new()))
        .collect();
    assert!(check_answers(&many).is_err());
}
