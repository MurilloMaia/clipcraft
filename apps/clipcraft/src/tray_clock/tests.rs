use super::*;

/// A solid icon, so the cut-out and the clock both show.
fn solid(n: usize) -> Vec<u8> {
    [10u8, 20, 30, 255].repeat(n * n)
}

/// The summed alpha of the pixels inside the clock's pie (where only the clock draws).
fn pie_ink(rgba: &[u8], n: usize) -> u32 {
    let nf = n as f32;
    let r = nf * (RADIUS - RING - INSET);
    let mut sum = 0;
    for y in 0..n {
        for x in 0..n {
            let d = (x as f32 + 0.5 - nf * CENTER).hypot(y as f32 + 0.5 - nf * CENTER);
            if d <= r - 1.0 {
                sum += u32::from(rgba[(y * n + x) * 4 + 3]);
            }
        }
    }
    sum
}

#[test]
fn the_pie_fills_monotonically_with_the_time_left() {
    for n in [32usize, 44] {
        let mut last = None;
        for steps in 1..=STEPS {
            let mut img = vec![0u8; n * n * 4];
            paint(&mut img, n, steps, [0, 0, 0]);
            let ink = pie_ink(&img, n);
            if let Some(prev) = last {
                assert!(
                    ink > prev,
                    "n={n} steps={steps}: {ink} is not more than {prev}"
                );
            }
            last = Some(ink);
        }
    }
}

#[test]
fn a_quarter_a_half_and_all_are_about_those_fractions() {
    let n = 44;
    let at = |steps| {
        let mut img = vec![0u8; n * n * 4];
        paint(&mut img, n, steps, [0, 0, 0]);
        f64::from(pie_ink(&img, n))
    };
    let full = at(STEPS);
    assert!((at(STEPS / 2) / full - 0.5).abs() < 0.08);
    assert!((at(STEPS / 4) / full - 0.25).abs() < 0.08);
}

#[test]
fn only_the_corner_changes_and_the_mark_is_cut_away_around_the_clock() {
    let n = 44;
    let mut img = solid(n);
    paint(&mut img, n, STEPS, COLOR);
    let before = solid(n);
    let nf = n as f32;
    let mut cleared = 0;
    for y in 0..n {
        for x in 0..n {
            let i = (y * n + x) * 4;
            let d = (x as f32 + 0.5 - nf * CENTER).hypot(y as f32 + 0.5 - nf * CENTER);
            if d > nf * (RADIUS + GAP) + 1.5 {
                assert_eq!(img[i..i + 4], before[i..i + 4], "pixel {x},{y} outside");
            } else if img[i + 3] == 0 {
                cleared += 1;
            }
        }
    }
    assert!(cleared > 0, "a gap is cut between the mark and the clock");
    // The clock stays inside the icon.
    assert!(nf * (CENTER + RADIUS) <= nf);
}

#[test]
fn the_colour_of_the_clock_is_the_one_given() {
    let n = 44;
    let mut img = vec![0u8; n * n * 4];
    paint(&mut img, n, STEPS, [200, 100, 50]);
    let i = ((n as f32 * CENTER) as usize * n + (n as f32 * CENTER) as usize) * 4;
    assert_eq!(img[i..i + 4], [200, 100, 50, 255]);
}

fn store_with(ttl: u32, expires: &[Option<u64>], now: u64) -> Store {
    let mut s = Store::empty(None);
    s.settings.sensitive_ttl_secs = ttl;
    for (k, e) in expires.iter().enumerate() {
        s.add_text_rich(format!("clock item {k} text"), false, None);
        let c = &mut s.clips[0];
        if e.is_some() {
            c.sensitive = Some(clipcraft_model::Sensitive::Manual);
        }
        c.expires_at = e.map(|x| x + now);
    }
    s
}

#[test]
fn the_clock_shows_only_while_a_temporary_item_waits() {
    let now = 1_000;
    assert_eq!(steps_left(&store_with(60, &[], now), now), None);
    assert_eq!(
        steps_left(&store_with(60, &[None, None], now), now),
        None,
        "ordinary items are not waiting"
    );
    assert_eq!(
        steps_left(&store_with(60, &[Some(60)], now), now),
        Some(STEPS)
    );
    let half = steps_left(&store_with(60, &[Some(30)], now), now).unwrap();
    assert!((11..=13).contains(&half), "about half: {half}");
    assert_eq!(
        steps_left(&store_with(60, &[Some(0)], now), now),
        Some(1),
        "the last slice stays until the item is gone"
    );
    // The item that goes first decides.
    let two = steps_left(&store_with(60, &[Some(60), Some(6)], now), now).unwrap();
    assert!(two <= 3, "{two}");
}

#[test]
fn a_pinned_item_is_not_waiting() {
    let now = 1_000;
    let mut s = store_with(60, &[Some(30)], now);
    s.clips[0].set_pinned(true);
    assert_eq!(steps_left(&s, now), None);
}
