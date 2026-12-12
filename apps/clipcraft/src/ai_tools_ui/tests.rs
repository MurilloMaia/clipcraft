use super::*;

#[test]
fn time_left_is_rounded_up_to_the_minute() {
    assert_eq!(left_text(1), "1 min");
    assert_eq!(left_text(60), "1 min");
    assert_eq!(left_text(61), "2 min");
    assert_eq!(left_text(40 * 60), "40 min");
    assert_eq!(left_text(3_600), "1 h 0 min");
    assert_eq!(left_text(3_600 + 5 * 60), "1 h 5 min");
    assert_eq!(left_text(86_400), "1 d 0 h");
    assert_eq!(left_text(26 * 3_600 + 5 * 60), "1 d 2 h");
}

#[test]
fn a_limited_choice_starts_when_it_is_picked() {
    for l in Limited::ALL {
        assert_eq!(Choice::For(l).grant(1_000), Grant::Until(1_000 + l.secs()));
    }
    assert_eq!(Choice::Always.grant(5), Grant::Always);
    assert_eq!(Choice::Never.grant(5), Grant::Never);
}

#[test]
fn approving_without_changes_never_opens_the_history_or_a_write() {
    for s in [
        Scope::HistoryRead,
        Scope::SnippetsWrite,
        Scope::ClipboardWrite,
        Scope::HistoryWrite,
        Scope::Files,
    ] {
        assert_eq!(default_choice(s), Choice::Never, "{s:?}");
    }
    for s in Scope::ALL {
        assert!(!matches!(default_choice(s), Choice::Always), "{s:?}");
    }
}

#[test]
fn the_guide_names_this_computers_program() {
    use std::path::Path;
    // The macOS, Linux and AppImage paths are joined with the system's separator, so they
    // are checked where that separator is `/`.
    #[cfg(unix)]
    {
        let mac = Path::new("/Applications/ClipCraft.app/Contents/MacOS/clipcraft");
        assert_eq!(
            cli_path_for(Some(mac), false),
            "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli"
        );
        let deb = Path::new("/usr/bin/clipcraft");
        assert_eq!(cli_path_for(Some(deb), false), "/usr/bin/clipcraft-cli");
    }
    assert!(cli_path_for(Some(Path::new("/x/clipcraft.exe")), true).ends_with("clipcraft-cli.exe"));
    assert_eq!(cli_path_for(None, false), "clipcraft-cli");
    // An AppImage: the program taken out beside it, never the folder it runs from.
    #[cfg(unix)]
    {
        let (path, extract) = appimage_cli(Path::new("/home/me/Apps/ClipCraft 1.AppImage"));
        assert_eq!(path, "/home/me/Apps/squashfs-root/usr/bin/clipcraft-cli");
        assert_eq!(
            extract,
            "cd /home/me/Apps && '/home/me/Apps/ClipCraft 1.AppImage' --appimage-extract usr/bin/clipcraft-cli"
        );
    }
    assert_eq!(quoted("a\"b c", false), "'a\"b c'");
    assert_eq!(quoted("a$b!`c`", false), "'a$b!`c`'");
    assert_eq!(quoted("it's", false), "'it'\\''s'");
    // On Windows a backslash is a plain character, and a space needs the quotes.
    assert_eq!(
        quoted("C:\\Program Files\\a.exe", true),
        "\"C:\\Program Files\\a.exe\""
    );
    assert_eq!(
        quoted("C:\\Users\\me\\clipcraft-cli.exe", true),
        "C:\\Users\\me\\clipcraft-cli.exe"
    );
}

#[test]
fn the_json_block_is_valid_and_has_no_folders() {
    let text = servers_json("C:\\Program Files\\ClipCraft\\clipcraft-cli.exe");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let server = &v["mcpServers"]["clipcraft"];
    assert_eq!(
        server["command"],
        "C:\\Program Files\\ClipCraft\\clipcraft-cli.exe"
    );
    assert_eq!(server["args"], serde_json::json!(["mcp"]));
    assert!(!text.contains("root"));
}

#[test]
fn a_tools_file_mode_and_a_refused_folder_are_said_without_a_path() {
    assert_eq!(file_mode_lines(None).len(), 1);
    for (mode, refused, n) in [
        (FileMode::Flags, None, 1),
        (FileMode::Roots, None, 1),
        (FileMode::Window, Some(RootRefusal::TooBroad), 2),
        (FileMode::Window, Some(RootRefusal::OverlapsData), 2),
        (FileMode::Window, Some(RootRefusal::NotLocal), 2),
        (FileMode::Window, Some(RootRefusal::NotAFolder), 2),
        (FileMode::Window, Some(RootRefusal::Hidden), 2),
    ] {
        let lines = file_mode_lines(Some(FileModeNote { mode, refused }));
        assert_eq!(lines.len(), n, "{mode:?} {refused:?}");
        assert!(lines.iter().all(|l| !l.contains('/')), "{lines:?}");
    }
}

#[test]
fn every_scope_has_a_label() {
    for s in Scope::ALL {
        assert!(!scope_label(s).is_empty());
    }
}
