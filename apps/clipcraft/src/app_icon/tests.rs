use super::*;

fn check(icon: &Rgba, size: u32) {
    assert_eq!(icon.size, size);
    assert_eq!(icon.rgba.len(), (size * size * 4) as usize);
    let alpha = |x: u32, y: u32| icon.rgba[((y * size + x) * 4 + 3) as usize];
    for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
        assert_eq!(alpha(x, y), 0, "corner {x},{y} is clear");
    }
    assert_eq!(alpha(size / 2, size / 2), 255, "the middle is solid");
}

/// #280: bytes that are not a PNG give a plain, valid square instead of a panic.
#[test]
fn an_icon_that_will_not_decode_is_a_plain_square() {
    assert!(try_decode(b"not a png").is_err());
    let icon = decode(b"not a png");
    assert_eq!(icon.rgba.len(), (icon.size * icon.size * 4) as usize);
    assert!(icon.rgba.chunks(4).all(|px| px[3] == 255), "solid");
}

#[test]
fn window_icon_is_the_packaged_icon() {
    let size = if cfg!(target_os = "macos") { 256 } else { 48 };
    check(&window(), size);
}

/// macOS: a 44 px canvas with the tile about 36 px across, a clear margin round it and solid
/// colour inside. Elsewhere the 48 px window icon, whose body fills its square.
#[test]
fn tray_icon_is_the_colour_icon() {
    let icon = tray();
    let n = icon.size;
    let alpha = |x: u32, y: u32| icon.rgba[((y * n + x) * 4 + 3) as usize];
    if cfg!(target_os = "macos") {
        assert_eq!(n, 44);
        for i in 0..n {
            for edge in [0, 1, 2, n - 3, n - 2, n - 1] {
                assert_eq!(alpha(i, edge), 0, "clear margin at {i},{edge}");
                assert_eq!(alpha(edge, i), 0, "clear margin at {edge},{i}");
            }
        }
        assert_eq!(alpha(n / 2, n / 2), 255, "the middle is solid");
        assert_eq!(alpha(7, n / 2), 255, "the tile reaches its side");
        let solid = (0..n).filter(|&x| alpha(x, n / 2) > 127).count();
        assert!((34..=38).contains(&solid), "the tile is {solid} px across");
        // Colour, not a template mask: the tile is the coral of the app icon.
        let i = ((n / 2 * n + 7) * 4) as usize;
        assert!(icon.rgba[i] > 180 && icon.rgba[i + 2] < 140, "coral tile");
    } else {
        assert_eq!(n, 48);
        assert_eq!(icon.rgba, window().rgba, "the hand-tuned 48 px icon");
    }
}

/// The body's width along the middle row (alpha over half), as a share of the square.
fn body_share(icon: &Rgba) -> f32 {
    let n = icon.size;
    let solid = (0..n)
        .filter(|&x| icon.rgba[(((n / 2) * n + x) * 4 + 3) as usize] > 127)
        .count();
    solid as f32 / n as f32
}

#[test]
fn about_art_is_what_it_claims() {
    for a in ART {
        let icon = decode(a.png);
        assert_eq!(icon.size, a.px);
        let share = body_share(&icon);
        assert!(
            (share - a.body).abs() < 1.5 / a.px as f32,
            "{} px: the body fills {share} of the square, not {}",
            a.px,
            a.body
        );
    }
    assert!(ART.windows(2).all(|w| w[0].px < w[1].px), "smallest first");
}

#[test]
fn about_icon_is_never_drawn_bigger_than_its_png() {
    // Every Windows display setting (100 to 300 %, 350 % and 400 % on 4K and 8K laptops),
    // and Retina's 2x.
    for ppp in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5, 4.0, 4.5] {
        let (i, side) = pick(48.0, ppp);
        assert!(
            ART[i].px as f32 + 0.5 >= side * ppp,
            "{ppp}x: {} px drawn at {} px",
            ART[i].px,
            side * ppp
        );
        assert!(
            (side * ART[i].body - 45.0).abs() < 0.01,
            "the same 45-point body at {ppp}x"
        );
    }
    // Past the biggest PNG, the biggest one.
    assert_eq!(pick(48.0, 8.0).0, ART.len() - 1);
}

#[test]
fn about_icon_picks_the_closest_png() {
    let px = |ppp| ART[pick(48.0, ppp).0].px;
    if cfg!(target_os = "macos") {
        assert_eq!(ART.len(), 1, "only the window icon, nothing added");
        assert_eq!(px(1.0), 256);
        assert_eq!(px(2.0), 256);
    } else {
        assert_eq!(px(1.0), 48, "the hand-tuned icon, at 1:1");
        assert_eq!(px(1.25), 256);
        assert_eq!(px(2.0), 256);
        assert_eq!(px(3.0), 256);
    }
}
