use super::super::*;

#[test]
fn wayland_sessions_are_told_apart() {
    assert!(session_is_wayland(Some("wayland"), None));
    assert!(session_is_wayland(None, Some("wayland-0")));
    assert!(!session_is_wayland(Some("x11"), Some("wayland-0")));
    assert!(!session_is_wayland(Some("tty"), None));
    assert!(!session_is_wayland(None, Some("")));
}

#[test]
fn x11_window_names_its_app() {
    let a = linux_app_ref(
        b"Navigator\0firefox\0",
        Some(std::path::Path::new("/usr/lib/firefox/firefox")),
        Some("firefox\n"),
    )
    .unwrap();
    assert_eq!(
        (a.name.as_str(), a.id.as_str()),
        ("firefox", "/usr/lib/firefox/firefox")
    );
    // No class: the process name, then the program file.
    let a = linux_app_ref(b"", None, Some("keepassxc\n")).unwrap();
    assert_eq!((a.name.as_str(), a.id.as_str()), ("keepassxc", ""));
    let a = linux_app_ref(
        b"",
        Some(std::path::Path::new("/opt/app/bin/tool (deleted)")),
        None,
    )
    .unwrap();
    assert_eq!(
        (a.name.as_str(), a.id.as_str()),
        ("tool", "/opt/app/bin/tool")
    );
    assert!(linux_app_ref(b"", None, None).is_none());
}

#[test]
fn desktop_files_give_name_and_program() {
    let text = "[Desktop Entry]\nName=Text Editor\nName[pt]=Editor de texto\nExec=env GTK_THEME=x gnome-text-editor %U\n[Desktop Action new]\nName=New Window\nExec=other\n";
    assert_eq!(
        desktop_entry(text),
        Some(("Text Editor".into(), Some("gnome-text-editor".into())))
    );
    assert_eq!(
        desktop_entry("[Desktop Entry]\nName=Hidden\nNoDisplay=true\n"),
        None
    );
}
