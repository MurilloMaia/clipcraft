//! Test helper: send one key press (with modifiers) to a single process, by pid.
//! Usage: post_key <pid> <keycode> <c|a|s|m letters for ctrl/alt/shift/cmd>
#![allow(
    clippy::expect_used,
    reason = "a test helper run by hand from scripts, not part of the shipped app: a failure stops it with a message"
)]
#[cfg(target_os = "macos")]
fn main() {
    use core_graphics::event::{CGEvent, CGEventFlags};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    // Numbers and letters only: a lossy conversion never panics.
    let args: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let pid: i32 = args[1]
        .parse()
        .expect("usage: post_key <pid> <keycode> [mods]");
    let code: u16 = args[2]
        .parse()
        .expect("usage: post_key <pid> <keycode> [mods]");
    let mods = args.get(3).cloned().unwrap_or_default();
    let mut flags = CGEventFlags::empty();
    if mods.contains('c') {
        flags |= CGEventFlags::CGEventFlagControl;
    }
    if mods.contains('a') {
        flags |= CGEventFlags::CGEventFlagAlternate;
    }
    if mods.contains('s') {
        flags |= CGEventFlags::CGEventFlagShift;
    }
    if mods.contains('m') {
        flags |= CGEventFlags::CGEventFlagCommand;
    }
    let src = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).expect("event source");
    for down in [true, false] {
        let ev = CGEvent::new_keyboard_event(src.clone(), code, down).expect("key event");
        ev.set_flags(flags);
        ev.post_to_pid(pid);
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
