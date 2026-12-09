//! Linux: the data types on the clipboard, for password managers' marks
//! (`platform::marks_from_types`).
//!
//! arboard reads text and pictures but not the list of types or a type of our choosing, so
//! this asks the clipboard directly: through the Wayland data-control protocol when the
//! compositor offers it (the same route arboard takes), else through X11 (also XWayland).
//! KeePassXC marks a password with the type `x-kde-passwordManagerHint` holding `secret`.

use std::time::{Duration, Instant};

/// The password managers' mark (KDE's convention).
const HINT: &str = "x-kde-passwordManagerHint";
/// The mark's value is one short word; anything longer isn't it.
const HINT_MAX: usize = 64;
/// How long the app that owns the clipboard gets to answer.
const WAIT: Duration = Duration::from_millis(300);

/// Every type on the clipboard, and the mark's data when it is there. Empty when the clipboard
/// can't be asked.
pub fn marker_types() -> (Vec<String>, Option<Vec<u8>>) {
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok_and(|d| !d.trim().is_empty());
    if wayland && let Some(found) = wayland_types() {
        return found;
    }
    x11_types().unwrap_or_default()
}

/// Wayland, through data-control. None when the compositor doesn't offer it (GNOME), so X11 is
/// tried instead; an empty clipboard is an answer.
fn wayland_types() -> Option<(Vec<String>, Option<Vec<u8>>)> {
    use std::io::Read;
    use wl_clipboard_rs::paste::{self, ClipboardType, Error, MimeType, Seat};
    let types = match paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified) {
        Ok(t) => t,
        Err(Error::NoSeats | Error::ClipboardEmpty | Error::NoMimeType) => {
            return Some(Default::default());
        }
        Err(_) => return None,
    };
    let hint = types.iter().any(|t| t == HINT).then(|| {
        let (pipe, _) = paste::get_contents(
            ClipboardType::Regular,
            Seat::Unspecified,
            MimeType::Specific(HINT),
        )
        .ok()?;
        // The app that owns the clipboard writes into the pipe; one that never does (or never
        // closes it) must not stall the watcher, so the read waits at most `WAIT`. A reader
        // left behind ends when that app closes the pipe or exits.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("clipboard-mark".into())
            .spawn(move || {
                let mut buf = Vec::new();
                let read = pipe.take(HINT_MAX as u64).read_to_end(&mut buf);
                let _ = tx.send(read.ok().map(|_| buf));
            })
            .ok()?;
        rx.recv_timeout(WAIT).ok().flatten()
    });
    Some((types, hint.flatten()))
}

/// X11: ask the CLIPBOARD selection's owner for its TARGETS, and for the mark if listed.
fn x11_types() -> Option<(Vec<String>, Option<Vec<u8>>)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, CreateWindowAux, WindowClass};
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &str| {
        conn.intern_atom(false, name.as_bytes())
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
    };
    let clipboard = atom("CLIPBOARD")?;
    let targets = atom("TARGETS")?;
    let hint_atom = atom(HINT)?;
    let prop = atom("XSEL_DATA")?;
    let win = conn.generate_id().ok()?;
    conn.create_window(
        0,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )
    .ok()?;
    let ask = |target: u32| -> Option<x11rb::protocol::xproto::GetPropertyReply> {
        conn.convert_selection(win, clipboard, target, prop, x11rb::CURRENT_TIME)
            .ok()?;
        conn.flush().ok()?;
        let deadline = Instant::now() + WAIT;
        loop {
            match conn.poll_for_event().ok()? {
                Some(x11rb::protocol::Event::SelectionNotify(e)) if e.requestor == win => {
                    if e.property == x11rb::NONE {
                        return None;
                    }
                    break;
                }
                Some(_) => {}
                None if Instant::now() >= deadline => return None,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        conn.get_property(true, win, prop, AtomEnum::ANY, 0, 4096)
            .ok()?
            .reply()
            .ok()
    };
    let found = ask(targets).map(|reply| {
        let atoms: Vec<u32> = reply.value32().map(Iterator::collect).unwrap_or_default();
        let hint = atoms
            .contains(&hint_atom)
            .then(|| ask(hint_atom).map(|r| r.value.into_iter().take(HINT_MAX).collect()))
            .flatten();
        // All the questions first, then the answers: one round trip, not one per type.
        let asked: Vec<_> = atoms
            .iter()
            .filter_map(|a| conn.get_atom_name(*a).ok())
            .collect();
        let names = asked
            .into_iter()
            .filter_map(|c| c.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.name).into_owned())
            .collect();
        (names, hint)
    });
    let _ = conn.destroy_window(win);
    let _ = conn.flush();
    found
}

/// The most of a selection that is read.
const PRIMARY_MAX: u64 = 1_000_000;

/// The PRIMARY selection (#375): the text last selected in any app, without copying it. Under
/// Wayland through the primary-selection protocol when the compositor offers it (data-control),
/// else through X11 (also XWayland). None when there is none, or nobody answered in time.
pub fn primary_text() -> Option<String> {
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok_and(|d| !d.trim().is_empty());
    if wayland && let Some(found) = wayland_primary() {
        return found;
    }
    use arboard::{GetExtLinux, LinuxClipboardKind};
    arboard::Clipboard::new()
        .ok()?
        .get()
        .clipboard(LinuxClipboardKind::Primary)
        .text()
        .ok()
}

/// Wayland's primary selection. `None` when the compositor has no such protocol (the caller
/// tries X11); `Some(None)` when it has and nothing is selected.
fn wayland_primary() -> Option<Option<String>> {
    use std::io::Read;
    use wl_clipboard_rs::paste::{self, ClipboardType, Error, MimeType, Seat};
    let (pipe, _) =
        match paste::get_contents(ClipboardType::Primary, Seat::Unspecified, MimeType::Text) {
            Ok(got) => got,
            Err(Error::NoSeats | Error::ClipboardEmpty | Error::NoMimeType) => return Some(None),
            Err(_) => return None,
        };
    // The app that owns the selection writes into the pipe; one that never does must not stall
    // the read, so it waits at most `WAIT` (as the marks' read does).
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("primary-selection".into())
        .spawn(move || {
            let mut buf = Vec::new();
            let read = pipe.take(PRIMARY_MAX).read_to_end(&mut buf);
            let _ = tx.send(read.ok().map(|_| buf));
        })
        .ok()?;
    let bytes = rx.recv_timeout(WAIT).ok().flatten();
    Some(bytes.map(|b| String::from_utf8_lossy(&b).into_owned()))
}
