use super::*;

/// #342: the one "Import from another app…" button opens the right dialog for a file, by its
/// content: a preview for a source (naming it, and offering the other reader of the same
/// file), Restore for a ClipCraft backup, and "not recognised" for anything else.
#[test]
fn a_picked_file_opens_the_dialog_its_content_calls_for() {
    let dir = std::env::temp_dir().join(format!("clipcraft-test-pick-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    };
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);

    let csv = write("a.csv", b"title,text\nHi,Hello there\n");
    app.open_picked(&ctx, &csv);
    match &app.dialogs.data {
        Some(DataDialog::Import(i)) => {
            assert_eq!(i.source.id(), "csv");
            assert_eq!(i.also.iter().map(|s| s.id()).collect::<Vec<_>>(), ["text"]);
        }
        _ => panic!("a CSV file opens an import preview"),
    }
    // "Read it as…" reads the same file with the other source, and offers the first back.
    app.dialogs.data = None;
    app.open_import(&ctx, &sources::TextLines, &csv, vec![&sources::Csv]);
    assert!(matches!(&app.dialogs.data, Some(DataDialog::Import(i)) if i.source.id() == "text"));

    let backup = write(
        "b.txt",
        br#"{"app":"ClipCraft","settings":{"max_history":9}}"#,
    );
    app.dialogs.data = None;
    app.open_picked(&ctx, &backup);
    assert!(matches!(&app.dialogs.data, Some(DataDialog::Restore(_))));

    let junk = write("c.bin", b"\x00\x01\x02\xff");
    app.dialogs.data = None;
    app.open_picked(&ctx, &junk);
    assert!(matches!(&app.dialogs.data, Some(DataDialog::NotRecognized(n)) if n == "c.bin"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The history lines say what `transfer::preview` found, in the future tense.
#[test]
fn previews_are_in_plain_words() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let h = HistoryPlan {
        total: 6,
        add: 3,
        pinned: 1,
        already: 1,
        hidden: 1,
        ignored: 1,
        ..Default::default()
    };
    let l = history_lines(&h);
    assert_eq!(l[0], "History: 3 items to add, 1 of them pinned.");
    assert_eq!(l[1], "1 already in your history: left as they are.");
    assert!(l[2].contains("kept hidden and temporary"));
    assert!(history_lines(&HistoryPlan::default()).is_empty());
    assert_eq!(
        history_lines(&HistoryPlan {
            total: 2,
            already: 2,
            ..Default::default()
        })[0],
        "History: nothing new to add."
    );
}
