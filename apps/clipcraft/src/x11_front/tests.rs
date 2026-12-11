/// Needs a running X server with a window manager, so it only checks when asked:
/// CLIPCRAFT_TEST_X11_FRONT=<expected WM_CLASS class of the focused window>.
/// (CI's Linux packaging job sets this up with Xvfb, Openbox and xterm.)
#[test]
fn reads_the_active_window_when_asked() {
    let Ok(expected) = std::env::var("CLIPCRAFT_TEST_X11_FRONT") else {
        return;
    };
    assert!(
        super::available(),
        "the window manager does not publish _NET_ACTIVE_WINDOW"
    );
    let app = super::frontmost().expect("an app in front");
    assert_eq!(app.name, expected);
    assert!(app.id.starts_with('/'), "program path, got {:?}", app.id);
}
