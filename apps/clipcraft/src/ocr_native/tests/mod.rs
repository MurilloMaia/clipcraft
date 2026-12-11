mod linux;

use super::*;

#[test]
fn a_picture_becomes_a_png_of_the_same_size() {
    let (w, h, rgba) = sample_picture("Hi");
    let bytes = png(&Picture {
        width: w,
        height: h,
        rgba: &rgba,
    })
    .unwrap();
    let back = image::load_from_memory(&bytes).unwrap();
    assert_eq!((back.width() as usize, back.height() as usize), (w, h));
    assert!(
        png(&Picture {
            width: 3,
            height: 3,
            rgba: &[0; 4]
        })
        .is_err()
    );
}

#[test]
fn the_power_state_can_be_asked() {
    // Only that it answers without a crash: the answer depends on the computer.
    let _ = on_battery();
}
