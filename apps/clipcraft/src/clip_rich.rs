//! The formatting of a copy, read from the system clipboard and put back on it (#220).
//!
//! What is read is text: the HTML and, where the system offers it, the RTF that sit beside the
//! plain text. Nothing here renders or parses either one, and nothing in them is ever fetched:
//! they are held as strings, size-checked (`Rich::new`) and written back as they were.
//!
//! Per system:
//! * macOS: the general pasteboard's `public.html` and `public.rtf`, read and written with
//!   AppKit (arboard has no RTF, and wraps the HTML it writes in a document of its own).
//! * Windows and Linux: HTML through arboard (Windows "HTML Format", X11 and Wayland
//!   `text/html`). RTF is not read or written there yet, so a copy from a word processor keeps
//!   its HTML only.

use clipcraft_model::Rich;

/// The clipboard as the formatting read needs it: the forms beside the text, and a number that
/// changes whenever the clipboard does (#327).
trait Board {
    /// The change counter, or None where the system has none.
    fn generation(&self) -> Option<u64>;
    /// The formatting now on the clipboard.
    fn read_rich(&mut self) -> Option<Rich>;
}

/// The system clipboard.
struct System<'a>(&'a mut arboard::Clipboard);

impl Board for System<'_> {
    fn generation(&self) -> Option<u64> {
        crate::platform::clipboard_generation()
    }

    fn read_rich(&mut self) -> Option<Rich> {
        #[cfg(target_os = "macos")]
        {
            return objc2::rc::autoreleasepool(|_| {
                read_from(&objc2_app_kit::NSPasteboard::generalPasteboard())
            });
        }
        #[allow(
            unreachable_code,
            reason = "the fallback for the systems with no branch above; unreachable on macOS"
        )]
        Rich::new(self.0.get().html().ok(), None)
    }
}

/// The formatting on the clipboard beside its text, within the size caps: None when it is
/// plain text only, or the forms are too big or unusable (see [`Rich::new`]).
///
/// `generation` is [`generation`] taken before the text was read. If the clipboard changed since,
/// the text and these forms may belong to different copies, so the formatting is dropped for
/// this pass; the next pass sees the new copy whole (#327).
pub fn read(cb: &mut arboard::Clipboard, generation: Option<u64>) -> Option<Rich> {
    read_if_unchanged(&mut System(cb), generation)
}

/// The clipboard's change counter now, to hand to [`read`] before reading the text.
pub fn generation() -> Option<u64> {
    crate::platform::clipboard_generation()
}

/// [`read`] on any [`Board`]: the formatting only when the counter is the same before and after.
fn read_if_unchanged(board: &mut impl Board, before: Option<u64>) -> Option<Rich> {
    let rich = board.read_rich();
    match (before, board.generation()) {
        (Some(b), Some(a)) if a != b => None,
        _ => rich,
    }
}

/// Put `text` and its formatting on the clipboard, replacing what was there. False when the
/// system refused; the caller then falls back to the text alone.
pub fn write(cb: &mut arboard::Clipboard, text: &str, rich: &Rich) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = cb;
        return objc2::rc::autoreleasepool(|_| {
            write_to(
                &objc2_app_kit::NSPasteboard::generalPasteboard(),
                text,
                rich,
            )
        });
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for the systems with no branch above; unreachable on macOS"
    )]
    match &rich.html {
        Some(html) => cb.set().html(html.as_ref(), Some(text)).is_ok(),
        None => false,
    }
}

#[cfg(target_os = "macos")]
const HTML: &str = "public.html";
#[cfg(target_os = "macos")]
const RTF: &str = "public.rtf";
#[cfg(target_os = "macos")]
const TEXT: &str = "public.utf8-plain-text";

/// The HTML and RTF on `pb`.
#[cfg(target_os = "macos")]
fn read_from(pb: &objc2_app_kit::NSPasteboard) -> Option<Rich> {
    use objc2_foundation::NSString;
    let html = pb
        .stringForType(&NSString::from_str(HTML))
        .map(|s| s.to_string());
    // RTF is 7-bit text by design; bytes that are not UTF-8 are not an RTF we can keep.
    let rtf = pb
        .dataForType(&NSString::from_str(RTF))
        .and_then(|d| String::from_utf8(d.to_vec()).ok());
    Rich::new(html, rtf)
}

/// `text`, its HTML and its RTF, as the contents of `pb`.
#[cfg(target_os = "macos")]
fn write_to(pb: &objc2_app_kit::NSPasteboard, text: &str, rich: &Rich) -> bool {
    use objc2_foundation::{NSData, NSString};
    pb.clearContents();
    let mut ok = pb.setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT));
    if let Some(html) = &rich.html {
        ok &= pb.setString_forType(&NSString::from_str(html), &NSString::from_str(HTML));
    }
    if let Some(rtf) = &rich.rtf {
        ok &= pb.setData_forType(
            Some(&NSData::with_bytes(rtf.as_bytes())),
            &NSString::from_str(RTF),
        );
    }
    ok
}

#[cfg(test)]
mod generation_tests {
    use super::*;

    /// A clipboard whose copy changes while the formatting is being read.
    struct Fake {
        gen_now: Option<u64>,
        /// The counter a copy leaves when it lands during the read.
        lands: Option<u64>,
        rich: Option<Rich>,
    }

    impl Board for Fake {
        fn generation(&self) -> Option<u64> {
            self.gen_now
        }
        fn read_rich(&mut self) -> Option<Rich> {
            if let Some(g) = self.lands.take() {
                self.gen_now = Some(g);
            }
            self.rich.clone()
        }
    }

    fn rich() -> Option<Rich> {
        Rich::new(Some("<b>old</b>".into()), None)
    }

    /// Formatting read after another copy landed is not stored with the text read before it.
    #[test]
    fn formatting_is_dropped_when_the_clipboard_moved() {
        let mut b = Fake {
            gen_now: Some(7),
            lands: Some(8),
            rich: rich(),
        };
        assert_eq!(read_if_unchanged(&mut b, Some(7)), None);
    }

    /// The same copy keeps its formatting; a system with no counter cannot tell, and keeps it.
    #[test]
    fn formatting_is_kept_when_the_clipboard_did_not_move() {
        let mut b = Fake {
            gen_now: Some(7),
            lands: None,
            rich: rich(),
        };
        assert_eq!(read_if_unchanged(&mut b, Some(7)), rich());
        let mut b = Fake {
            gen_now: None,
            lands: None,
            rich: rich(),
        };
        assert_eq!(read_if_unchanged(&mut b, None), rich());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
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
}

/// Which form is put on the clipboard (#220): Settings decides what Enter does, and the two
/// explicit choices do what they say; a hidden item and a plain one never have any.
#[cfg(test)]
mod paste_tests {
    use crate::app::tests::test_app;
    use crate::app::{Format, How, Pick};
    use crate::sync::LockExt as _;
    use clipcraft_model::Rich;
    use eframe::egui;

    fn setup(paste_formatting: bool) -> (egui::Context, crate::app::ShelfApp, u64) {
        let ctx = egui::Context::default();
        let app = test_app(&ctx);
        let id = {
            let mut s = app.store.lock_or_recover();
            s.settings.paste_formatting = paste_formatting;
            s.settings.hide_after_use = false;
            s.add_text_rich(
                "Hello world".into(),
                false,
                Rich::new(
                    Some("<b>Hello</b> world".into()),
                    Some("{\\rtf1 {\\b Hello} world}".into()),
                ),
            );
            s.clips[0].id
        };
        (ctx, app, id)
    }

    fn put(
        app: &mut crate::app::ShelfApp,
        ctx: &egui::Context,
        id: u64,
        f: Format,
    ) -> (String, bool) {
        app.clipboard.last_text = None;
        app.clipboard.last_rich = None;
        app.pick_as(ctx, Pick::Clip(id), How::CopyOnly, f);
        (
            app.clipboard.last_text.clone().unwrap_or_default(),
            app.clipboard.last_rich.is_some(),
        )
    }

    /// Enter follows the setting; "Paste as plain text" and "Paste with formatting" do not.
    #[test]
    fn the_setting_decides_enter_and_the_choices_decide_themselves() {
        let (ctx, mut app, id) = setup(true);
        assert_eq!(
            put(&mut app, &ctx, id, Format::Default),
            ("Hello world".into(), true)
        );
        assert_eq!(
            put(&mut app, &ctx, id, Format::Plain),
            ("Hello world".into(), false)
        );
        assert_eq!(
            put(&mut app, &ctx, id, Format::Formatted),
            ("Hello world".into(), true)
        );
        // Both forms go together.
        let r = app.clipboard.last_rich.clone().unwrap();
        assert!(r.html.is_some() && r.rtf.is_some());

        app.store.lock_or_recover().settings.paste_formatting = false;
        assert_eq!(
            put(&mut app, &ctx, id, Format::Default),
            ("Hello world".into(), false)
        );
        assert_eq!(
            put(&mut app, &ctx, id, Format::Plain),
            ("Hello world".into(), false)
        );
        assert_eq!(
            put(&mut app, &ctx, id, Format::Formatted),
            ("Hello world".into(), true)
        );
        // The item itself is as it was.
        assert!(app.store.lock_or_recover().clips[0].is_formatted());
    }

    /// An item with nothing kept, and a hidden one, paste as plain text whatever is asked; so do
    /// several items joined.
    #[test]
    fn items_without_formatting_and_hidden_ones_paste_plain() {
        let (ctx, mut app, id) = setup(true);
        let (plain, hidden) = {
            let mut s = app.store.lock_or_recover();
            s.add_text("just text".into());
            let plain = s.clips[0].id;
            s.add_text_rich(
                "secret words".into(),
                false,
                Rich::new(Some("<b>s</b>".into()), None),
            );
            let hidden = s.clips[0].id;
            // Formatting that was somehow still in memory when the item was hidden.
            s.set_clip_temporary(hidden, true);
            s.clips[0].rich = Rich::new(Some("<b>s</b>".into()), None);
            (plain, hidden)
        };
        assert_eq!(
            put(&mut app, &ctx, plain, Format::Formatted),
            ("just text".into(), false)
        );
        assert_eq!(
            put(&mut app, &ctx, hidden, Format::Formatted),
            ("secret words".into(), false)
        );
        assert_eq!(
            put(&mut app, &ctx, hidden, Format::Default),
            ("secret words".into(), false)
        );
        app.clipboard.last_rich = None;
        app.use_clips_joined(&ctx, &[id, plain], How::CopyOnly);
        assert!(
            app.clipboard
                .last_text
                .as_deref()
                .is_some_and(|t| t.contains("Hello world"))
        );
        assert!(app.clipboard.last_rich.is_none(), "joined items are text");
    }

    /// Using the item counts as a use, as before, whichever form.
    #[test]
    fn a_plain_paste_is_still_a_use() {
        let (ctx, mut app, id) = setup(true);
        put(&mut app, &ctx, id, Format::Plain);
        assert_eq!(app.store.lock_or_recover().clips[0].uses, 1);
    }

    /// What `Format` says, without an app.
    #[test]
    fn the_format_rule() {
        let mut s = crate::store::Store::empty(None);
        s.add_text_rich("a".into(), false, Rich::new(Some("<i>a</i>".into()), None));
        let c = s.clips[0].clone();
        for (f, setting, want) in [
            (Format::Default, true, true),
            (Format::Default, false, false),
            (Format::Plain, true, false),
            (Format::Formatted, false, true),
        ] {
            assert_eq!(f.rich_for(&c, setting).is_some(), want, "{f:?} {setting}");
        }
    }
}
