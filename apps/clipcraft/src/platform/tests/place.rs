use eframe::egui::{Rect, pos2, vec2};

#[test]
fn stays_on_the_pointers_screen() {
    // A second screen to the right of a 1440-wide main screen.
    let second = Rect::from_min_size(pos2(1440.0, 0.0), vec2(1920.0, 1050.0));
    let p = super::super::place_near(pos2(2000.0, 300.0), vec2(400.0, 470.0), Some(second));
    assert!(p.x >= 1440.0, "opened on the main screen instead: {p:?}");
    // Near the right edge it flips to the left of the pointer, still on that screen.
    let p = super::super::place_near(pos2(3300.0, 900.0), vec2(400.0, 470.0), Some(second));
    assert!(p.x + 400.0 <= second.right() && p.x >= second.left());
    assert!(p.y + 470.0 <= second.bottom());
    // A screen above / left of the main one has negative coordinates.
    let left = Rect::from_min_size(pos2(-1920.0, -200.0), vec2(1920.0, 1080.0));
    let p = super::super::place_near(pos2(-1000.0, 0.0), vec2(400.0, 470.0), Some(left));
    assert!(p.x < 0.0 && p.x >= -1920.0);
}
