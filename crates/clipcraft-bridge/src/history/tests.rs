use super::*;

fn base() -> HistorySearch {
    HistorySearch {
        query: None,
        mode: None,
        since: None,
        until: None,
        source_app: None,
        pinned: None,
        limit: DEFAULT_HISTORY_LIMIT,
        cursor: None,
    }
}

#[test]
fn the_limits_of_a_search_are_checked() {
    assert!(base().check().is_ok());
    for limit in [0, MAX_HISTORY_LIMIT + 1] {
        assert!(HistorySearch { limit, ..base() }.check().is_err());
    }
    assert!(
        HistorySearch {
            limit: MAX_HISTORY_LIMIT,
            ..base()
        }
        .check()
        .is_ok()
    );
    let long = |n: usize| Some("x".repeat(n + 1));
    let bad = [
        HistorySearch {
            query: long(MAX_QUERY_CHARS),
            ..base()
        },
        HistorySearch {
            since: long(MAX_DATE_CHARS),
            ..base()
        },
        HistorySearch {
            until: long(MAX_DATE_CHARS),
            ..base()
        },
        HistorySearch {
            source_app: long(MAX_SOURCE_CHARS),
            ..base()
        },
        HistorySearch {
            cursor: long(MAX_CURSOR_CHARS),
            ..base()
        },
    ];
    for b in bad {
        assert!(b.check().is_err());
    }
}

#[test]
fn max_chars_is_capped() {
    assert!(check_max_chars(1).is_ok());
    assert!(check_max_chars(MAX_GET_CHARS).is_ok());
    assert!(check_max_chars(0).is_err());
    assert!(check_max_chars(MAX_GET_CHARS + 1).is_err());
}

#[test]
fn an_unknown_search_field_is_refused() {
    assert!(serde_json::from_str::<HistorySearch>(r#"{"limit":3,"extra":1}"#).is_err());
    let ok: HistorySearch = serde_json::from_str(r#"{"mode":"pattern"}"#).unwrap_or(base());
    assert_eq!(ok.mode, Some(HistoryMode::Pattern));
    assert_eq!(ok.limit, DEFAULT_HISTORY_LIMIT);
}
