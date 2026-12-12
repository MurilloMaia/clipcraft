#[test]
fn only_https_links_are_opened() {
    assert!(super::super::is_web_link(
        "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.4.2"
    ));
    assert!(!super::super::is_web_link("http://example.com"));
    assert!(!super::super::is_web_link("file:///etc/passwd"));
    assert!(!super::super::is_web_link(
        "x-apple.systempreferences:com.apple.preference.security"
    ));
    assert!(!super::super::is_web_link(" https://example.com"));
}

#[test]
fn wide_string_ends_with_one_nul() {
    let w = super::super::wide_nul("open").expect("plain text");
    assert_eq!(w, [0x6f, 0x70, 0x65, 0x6e, 0]);
    assert_eq!(super::super::wide_nul(""), Some(vec![0]));
    // Outside the BMP: a surrogate pair, still one NUL at the end.
    let w = super::super::wide_nul("a\u{1F600}").expect("plain text");
    assert_eq!(w, [0x61, 0xD83D, 0xDE00, 0]);
    assert_eq!(w.iter().filter(|&&u| u == 0).count(), 1);
}

#[test]
fn wide_string_refuses_an_embedded_nul() {
    assert_eq!(super::super::wide_nul("https://a.example/\0evil"), None);
}

#[test]
fn links_that_are_not_web_links_are_refused_before_any_launch() {
    assert!(!super::super::open_url("http://example.com"));
    assert!(!super::super::open_url("file:///etc/passwd"));
    assert!(!super::super::open_link("file:///etc/passwd"));
    assert!(!super::super::open_link("javascript:alert(1)"));
    assert!(!super::super::open_link("https://user:pw@example.com/"));
    assert!(!super::super::open_link("https://example.com/a b"));
    assert!(!super::super::open_link(" https://example.com"));
    assert!(!super::super::open_link("https://example.com/\0"));
}

#[test]
fn accessibility_settings_link_points_at_the_privacy_pane() {
    let url = super::super::ACCESSIBILITY_SETTINGS_URL;
    assert!(url.starts_with("x-apple.systempreferences:com.apple.preference.security"));
    assert!(url.ends_with("?Privacy_Accessibility"));
}

/// NSURL must accept both kinds of link, or NSWorkspace is never asked to open them.
#[cfg(target_os = "macos")]
#[test]
fn nsurl_parses_the_links_we_open() {
    use objc2_foundation::{NSString, NSURL};
    for url in [
        super::super::ACCESSIBILITY_SETTINGS_URL,
        "https://github.com/MurilloMaia/clipcraft/releases/latest",
    ] {
        let u = NSURL::URLWithString(&NSString::from_str(url)).expect(url);
        assert_eq!(
            u.absoluteString().map(|s| s.to_string()).as_deref(),
            Some(url)
        );
    }
    let dir = std::env::temp_dir();
    let u = NSURL::from_directory_path(&dir).expect("folder url");
    assert_eq!(u.scheme().map(|s| s.to_string()).as_deref(), Some("file"));
}
