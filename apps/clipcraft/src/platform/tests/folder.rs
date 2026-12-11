#[test]
fn opens_only_existing_folders() {
    let dir = std::env::temp_dir().join(format!("clipcraft-open-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notes.txt");
    std::fs::write(&file, "x").unwrap();
    assert!(super::super::is_plain_folder(&dir));
    assert!(!super::super::is_plain_folder(&file));
    assert!(!super::super::is_plain_folder(&dir.join("missing")));
    assert!(!super::super::open_folder(&file));
    assert!(!super::super::open_folder(&dir.join("missing")));
    // A bundle is a directory, but opening it would launch it.
    #[cfg(target_os = "macos")]
    {
        let app = dir.join("Something.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        assert!(!super::super::is_plain_folder(&app));
        assert!(!super::super::open_folder(&app));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
