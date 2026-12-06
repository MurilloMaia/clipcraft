//! Linux: which app is in front.
//!
//! X11 window managers publish the active window on the root window (`_NET_ACTIVE_WINDOW`,
//! from the EWMH standard); the window carries its process id (`_NET_WM_PID`) and class
//! (`WM_CLASS`). Wayland deliberately keeps other apps' windows private, so there is no
//! general way to tell there: `crate::platform::front_app_support` reports that instead.

use crate::store::AppRef;
use crate::sync::LockExt;
use std::sync::Mutex;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

struct X {
    conn: RustConnection,
    root: Window,
    net_active_window: u32,
    net_wm_pid: u32,
    net_supported: u32,
}

/// One connection, kept between copies (the clipboard watcher asks on every copy).
static CONN: Mutex<Option<X>> = Mutex::new(None);

fn connect() -> Option<X> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &[u8]| {
        conn.intern_atom(false, name)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
    };
    let net_active_window = atom(b"_NET_ACTIVE_WINDOW")?;
    let net_wm_pid = atom(b"_NET_WM_PID")?;
    let net_supported = atom(b"_NET_SUPPORTED")?;
    Some(X {
        conn,
        root,
        net_active_window,
        net_wm_pid,
        net_supported,
    })
}

fn with_x<T>(f: impl FnOnce(&X) -> Result<T, Box<dyn std::error::Error>>) -> Option<T> {
    let mut guard = CONN.lock_or_recover();
    if guard.is_none() {
        *guard = connect();
    }
    let x = guard.as_ref()?;
    match f(x) {
        Ok(v) => Some(v),
        Err(_) => {
            // The window may have just closed, or the X server went away: start afresh next time.
            *guard = None;
            None
        }
    }
}

/// Whether this X server's window manager says which window is active.
pub fn available() -> bool {
    with_x(|x| {
        let reply = x
            .conn
            .get_property(false, x.root, x.net_supported, AtomEnum::ATOM, 0, 4096)?
            .reply()?;
        Ok(reply
            .value32()
            .is_some_and(|mut atoms| atoms.any(|a| a == x.net_active_window)))
    })
    .unwrap_or(false)
}

/// The app that owns the active window: its class name and program path.
pub fn frontmost() -> Option<AppRef> {
    with_x(|x| {
        let active = x
            .conn
            .get_property(false, x.root, x.net_active_window, AtomEnum::WINDOW, 0, 1)?
            .reply()?;
        let Some(win) = active
            .value32()
            .and_then(|mut v| v.next())
            .filter(|w| *w != 0)
        else {
            return Ok(None);
        };
        let class = x
            .conn
            .get_property(false, win, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
            .reply()?;
        let pid = x
            .conn
            .get_property(false, win, x.net_wm_pid, AtomEnum::CARDINAL, 0, 1)?
            .reply()?;
        let pid = pid.value32().and_then(|mut v| v.next()).filter(|p| *p != 0);
        let exe = pid.and_then(|p| std::fs::read_link(format!("/proc/{p}/exe")).ok());
        let comm = pid.and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok());
        Ok(crate::platform::linux_app_ref(
            &class.value,
            exe.as_deref(),
            comm.as_deref(),
        ))
    })
    .flatten()
}

#[cfg(test)]
mod tests {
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
}

/// The modifier keys held down right now (X11 reports them with the pointer): (shift, ctrl,
/// alt, super). None when there is no X server (Wayland without XWayland, a failed call).
pub fn modifiers_held() -> Option<(bool, bool, bool, bool)> {
    with_x(|x| {
        let mask = u16::from(x.conn.query_pointer(x.root)?.reply()?.mask);
        // Shift 0x1, Control 0x4, Mod1 (Alt) 0x8, Mod4 (Super) 0x40.
        Ok((
            mask & 0x1 != 0,
            mask & 0x4 != 0,
            mask & 0x8 != 0,
            mask & 0x40 != 0,
        ))
    })
}
