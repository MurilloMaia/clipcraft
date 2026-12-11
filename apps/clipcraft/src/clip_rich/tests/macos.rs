use super::super::*;
use objc2_app_kit::NSPasteboard;

/// What is written is read back, on a pasteboard of its own (never the system's general
/// one, so a test can't touch what the person copied).
#[test]
fn html_and_rtf_round_trip_on_a_private_pasteboard() {
    objc2::rc::autoreleasepool(|_| {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        let rich = Rich::new(
            Some("<p>Hello <b>world</b></p>".into()),
            Some("{\\rtf1\\ansi Hello {\\b world}}".into()),
        )
        .unwrap();
        assert!(write_to(&pb, "Hello world", &rich));
        assert_eq!(read_from(&pb), Some(rich));
        // The plain text went with it.
        let plain = pb.stringForType(&objc2_foundation::NSString::from_str(TEXT));
        assert_eq!(plain.map(|s| s.to_string()).as_deref(), Some("Hello world"));
        // Plain text only: nothing to keep.
        pb.clearContents();
        assert_eq!(read_from(&pb), None);
    });
}

/// The change count of a private pasteboard moves with every write, which is what the
/// guard relies on.
#[test]
fn the_change_count_moves_with_each_write() {
    objc2::rc::autoreleasepool(|_| {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        let rich = Rich::new(Some("<i>x</i>".into()), None).unwrap();
        let before = pb.changeCount();
        assert!(write_to(&pb, "x", &rich));
        assert_ne!(pb.changeCount(), before);
    });
}
