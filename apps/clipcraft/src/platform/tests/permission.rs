use super::super::PermissionPane;

/// Apple renamed the pane twice: macOS 27 and again 27.3.
#[test]
fn the_permission_pane_follows_the_macos_version() {
    use PermissionPane::{Accessibility, DeviceControl, ProtectionOverride};
    for (major, minor, pane) in [
        (11, 0, Accessibility),
        (26, 7, Accessibility),
        (27, 0, DeviceControl),
        (27, 2, DeviceControl),
        (27, 3, ProtectionOverride),
        (27, 4, ProtectionOverride),
        (28, 0, ProtectionOverride),
    ] {
        assert_eq!(
            PermissionPane::for_macos(major, minor),
            pane,
            "{major}.{minor}"
        );
    }
}

/// The names go through `t()` by way of a `match`, which the source check does not follow.
#[test]
fn every_permission_pane_name_is_translated() {
    for pane in [
        PermissionPane::Accessibility,
        PermissionPane::DeviceControl,
        PermissionPane::ProtectionOverride,
    ] {
        let en = pane.english_name();
        assert!(crate::i18n::translated_in_every_language(en), "{en}");
    }
}
