/// Building the Cmd+V event off the main thread must not crash (it is not posted here).
#[test]
fn paste_event_builds_off_main_thread() {
    std::thread::spawn(|| {
        use core_graphics::event::{CGEvent, CGEventFlags};
        use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
        let src = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).unwrap();
        let ev = CGEvent::new_keyboard_event(src, 9, true).unwrap();
        ev.set_flags(CGEventFlags::CGEventFlagCommand);
        assert!(ev.get_flags().contains(CGEventFlags::CGEventFlagCommand));
    })
    .join()
    .unwrap();
}
