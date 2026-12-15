#[test]
fn reads_app_bundle_name_and_id() {
    let app =
        super::super::app_from_path(std::path::Path::new("/System/Applications/Calculator.app"));
    assert_eq!(app.id, "com.apple.calculator");
    assert!(!app.name.is_empty());
}

/// #368: a banner left by an earlier run names an item that may be another one now, so it
/// is never read as an item of this run; an item of this run is.
#[test]
fn a_notice_of_an_earlier_run_is_never_taken_for_an_item_of_this_one() {
    use super::super::{NoticeOf, notice_id, notice_of, run_nonce};
    let now = run_nonce();
    assert_eq!(notice_of(&notice_id(now, 7), now), NoticeOf::Item(7));
    let before = now ^ 1;
    assert_eq!(notice_of(&notice_id(before, 7), now), NoticeOf::Stale);
    // The identifier of 0.14.0 had no run number.
    assert_eq!(notice_of("clipcraft.temp.7", now), NoticeOf::Stale);
    assert_eq!(notice_of("something.else.7", now), NoticeOf::Other);
}

/// #348: the Dock icon goes back to AppKit only for the program of an `.app`; a bare binary
/// (`target/release/clipcraft`, a test, `cargo run`) has no icon of its own to go back to.
#[test]
fn only_the_program_of_an_app_bundle_hands_the_dock_icon_back() {
    use super::super::is_app_bundle_exe;
    use std::path::Path;
    assert!(is_app_bundle_exe(Path::new(
        "/Applications/ClipCraft.app/Contents/MacOS/clipcraft"
    )));
    assert!(is_app_bundle_exe(Path::new(
        "/x/y/Foo.APP/Contents/MacOS/foo"
    )));
    for no in [
        "/repo/target/release/clipcraft",
        "/repo/target/debug/deps/clipcraft-1a2b",
        "/Applications/ClipCraft.app/Contents/Resources/clipcraft",
        "/Applications/ClipCraft.app/Contents/MacOS",
        "/Applications/ClipCraft/Contents/MacOS/clipcraft",
        "/Applications/ClipCraft.app/MacOS/clipcraft",
        "clipcraft",
        "",
    ] {
        assert!(!is_app_bundle_exe(Path::new(no)), "{no}");
    }
}

/// #348: the unit tests run as a bare binary, so the call changes nothing and says so.
#[test]
fn outside_a_bundle_the_dock_icon_is_left_alone() {
    assert!(!super::super::hand_dock_icon_to_bundle());
}

/// #348: the drawables let go while hidden get back only a size wgpu has not replaced.
mod drawables {
    use crate::platform::drawables::{TINY, size_to_restore};
    use objc2_foundation::NSSize;

    fn size(width: f64, height: f64) -> NSSize {
        NSSize { width, height }
    }

    #[test]
    fn a_layer_still_shrunk_gets_its_saved_size_back() {
        let full = size(1800.0, 1200.0);
        assert_eq!(size_to_restore(TINY, Some(full)), Some(full));
    }

    #[test]
    fn a_layer_resized_while_hidden_keeps_the_size_wgpu_gave_it() {
        let full = size(1800.0, 1200.0);
        assert_eq!(size_to_restore(size(1440.0, 960.0), Some(full)), None);
    }

    #[test]
    fn nothing_is_restored_without_a_saved_size() {
        assert_eq!(size_to_restore(TINY, None), None);
        assert_eq!(size_to_restore(TINY, Some(TINY)), None);
    }
}
