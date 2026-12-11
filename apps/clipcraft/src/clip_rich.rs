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
mod tests;
