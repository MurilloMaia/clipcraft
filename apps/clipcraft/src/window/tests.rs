use super::*;

/// Screen points (what the person's display shows) of a minimum given in egui points.
fn on_screen(zoom: f32, pts: egui::Vec2) -> egui::Vec2 {
    pts * zoom
}

#[test]
fn min_window_grows_with_interface_size_on_a_big_screen() {
    // 1920x1080 at 100%: the monitor is 1920x1080 screen points, divided by the zoom.
    for zoom in [0.8, 1.0, 1.15, 1.3, 1.4] {
        let m = egui::vec2(1920.0, 1080.0) / zoom;
        assert_eq!(
            min_inner_size(zoom, Some(m)),
            egui::vec2(760.0, 480.0),
            "zoom {zoom}"
        );
    }
    // Unknown monitor (first frame): as before #64.
    assert_eq!(min_inner_size(1.3, None), egui::vec2(760.0, 480.0));
    assert_eq!(
        min_inner_size(1.3, Some(egui::Vec2::ZERO)),
        egui::vec2(760.0, 480.0)
    );
}

#[test]
fn min_window_fits_a_small_laptop_at_larger() {
    // 1366x768 at 125% is 1093x614 screen points; "Larger" is zoom 1.3.
    let zoom = 1.3;
    let screen = egui::vec2(1366.0, 768.0) / 1.25;
    let min = on_screen(zoom, min_inner_size(zoom, Some(screen / zoom)));
    // Before: 988x624, taller than the screen.
    assert!(
        min.x <= screen.x - 40.0 + 0.01 && min.y <= screen.y - 120.0 + 0.01,
        "{min:?} on {screen:?}"
    );
    assert!(
        (min.x - 988.0).abs() < 0.01,
        "the width still fits, so it still grows: {min:?}"
    );
    assert!(min.y >= 480.0, "never below the base size: {min:?}");
}

#[test]
fn min_window_never_goes_below_the_base_size() {
    // A tiny 800x500 screen at "Larger": the base 760x480 stays, even if it is tight.
    let zoom = 1.3;
    let min = on_screen(
        zoom,
        min_inner_size(zoom, Some(egui::vec2(800.0, 500.0) / zoom)),
    );
    assert!(
        (min.x - 760.0).abs() < 0.01 && (min.y - 480.0).abs() < 0.01,
        "{min:?}"
    );
    // At "Normal" nothing changes on any screen.
    let min = min_inner_size(1.0, Some(egui::vec2(800.0, 500.0)));
    assert_eq!(min, egui::vec2(760.0, 480.0));
}

#[test]
fn window_size_hook_reads_width_by_height() {
    assert_eq!(parse_size("760x480"), Some([760.0, 480.0]));
    assert_eq!(parse_size(" 900X600 "), Some([900.0, 600.0]));
    assert_eq!(parse_size("760"), None);
    assert_eq!(parse_size("ax480"), None);
    assert_eq!(parse_size("10x10"), None);
}

/// #14: closing the window with "keep running" on said nothing. The first close now says
/// where ClipCraft went, once, and remembers that in the settings.
#[test]
fn closing_the_window_explains_once() {
    let mut st = store::Settings::default();
    assert!(st.close_to_tray, "keep running is the default");
    assert!(!st.close_hint_shown);
    assert!(first_close(&mut st), "the first close explains");
    assert!(st.close_hint_shown);
    assert!(!first_close(&mut st), "later closes just hide the window");
    // Remembered across restarts: it is part of the saved settings.
    let back: store::Settings = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert!(back.close_hint_shown);
    // Settings files from before this change read as "not told yet".
    let old: store::Settings = serde_json::from_str("{}").unwrap();
    assert!(!old.close_hint_shown);
}
