use super::*;

#[test]
fn the_limits_of_each_request() {
    assert!(ExportParams { folder: None }.check().is_ok());
    assert!(
        ExportParams {
            folder: Some("x".repeat(MAX_FOLDER_CHARS + 1))
        }
        .check()
        .is_err()
    );
    let import = |name: &str, text: &str| ImportParams {
        name: name.into(),
        text: text.into(),
        dry_run: true,
    };
    assert!(import("a.json", "[]").check().is_ok());
    assert!(import(" ", "[]").check().is_err());
    assert!(import("a.json", "  \n").check().is_err());
    assert!(
        import("a.json", &"x".repeat(MAX_FILE_BYTES + 1))
            .check()
            .is_err()
    );
    let cleanup = |what, days| CleanupParams { what, days };
    assert!(
        cleanup(CleanupWhat::UnusedSnippets, Some(30))
            .check()
            .is_ok()
    );
    assert!(
        cleanup(CleanupWhat::UnusedSnippets, Some(0))
            .check()
            .is_err()
    );
    assert!(
        cleanup(CleanupWhat::UnusedSnippets, Some(MAX_UNUSED_DAYS + 1))
            .check()
            .is_err()
    );
    assert!(
        cleanup(CleanupWhat::EmptyFolders, Some(30))
            .check()
            .is_err()
    );
    assert!(DeleteParams { ids: vec![] }.check().is_err());
    assert!(DeleteParams { ids: vec![1; 21] }.check().is_err());
    assert!(DeleteParams { ids: vec![1; 20] }.check().is_ok());
}

#[test]
fn an_import_never_shows_its_text_in_a_debug_line() {
    let p = ImportParams {
        name: "a.json".into(),
        text: "the person's own words".into(),
        dry_run: false,
    };
    let shown = format!("{p:?}");
    assert!(!shown.contains("own words"), "{shown}");
    assert!(shown.contains("a.json"));
}
