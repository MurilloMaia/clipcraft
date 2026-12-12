use super::*;

fn at(kind: Kind, t: f64, reduce: bool) -> Look {
    look(kind, t, reduce)
}

#[test]
fn a_saved_copy_blinks_twice_and_settles() {
    assert_eq!(at(Kind::Saved, 0.0, false), Look::Dot);
    assert_eq!(at(Kind::Saved, 0.1, false), Look::Dot);
    assert_eq!(at(Kind::Saved, 0.25, false), Look::Normal);
    assert_eq!(at(Kind::Saved, 0.4, false), Look::Dot);
    assert_eq!(at(Kind::Saved, 0.5, false), Look::Normal);
    assert_eq!(at(Kind::Saved, 30.0, false), Look::Normal);
    assert_eq!(at(Kind::Saved, -1.0, false), Look::Normal);
    assert!((total_secs(Kind::Saved, false) - 0.5).abs() < 1e-9);
}

#[test]
fn a_left_out_copy_gets_a_calmer_mark_than_a_saved_one() {
    assert_eq!(at(Kind::Skipped, 0.0, false), Look::Dim);
    assert_eq!(
        at(Kind::Skipped, 0.2, false),
        Look::Dim,
        "dimmed once, no blink"
    );
    assert_eq!(at(Kind::Skipped, 0.5, false), Look::Normal);
    assert_ne!(Look::Dim, Look::Dot);
    assert!(total_secs(Kind::Skipped, false) < total_secs(Kind::Saved, false) + 0.2);
}

/// Reduce motion: one steady change for a moment, with no flicker in between.
#[test]
fn reduce_motion_turns_the_blink_into_one_steady_change() {
    for kind in [Kind::Saved, Kind::Skipped] {
        let want = if kind == Kind::Saved {
            Look::Dot
        } else {
            Look::Dim
        };
        let mut t = 0.0;
        while t < STEADY_SECS - 0.01 {
            assert_eq!(at(kind, t, true), want, "{kind:?} at {t}");
            t += 0.01;
        }
        assert_eq!(at(kind, STEADY_SECS, true), Look::Normal);
        assert_eq!(total_secs(kind, true), STEADY_SECS);
    }
    // The blink does flicker without it (Normal between the two Dots).
    let looks: Vec<Look> = (0..50)
        .map(|i| at(Kind::Saved, f64::from(i) * 0.01, false))
        .collect();
    assert!(looks.windows(2).any(|w| w[0] != w[1]));
}

#[test]
fn each_copy_counts_even_when_it_is_the_same_kind() {
    let mut last = Last::default();
    assert_eq!(last.kind, None);
    last.note(Kind::Saved);
    let first = last;
    last.note(Kind::Saved);
    assert_ne!(first, last);
    assert_eq!(last.seq, 2);
    last.note(Kind::Skipped);
    assert_eq!(last.kind, Some(Kind::Skipped));
}

#[test]
fn the_reactor_blinks_for_a_new_copy_only_and_only_when_asked() {
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);
    let quiet = Step {
        look: Look::Normal,
        sound: false,
        again_in: None,
    };
    let mut r = Reactor::default();
    let mut last = Last::default();
    last.note(Kind::Saved); // already there at start-up
    assert_eq!(r.step(last, true, true, false, ms(0)), quiet);
    // A new copy: the dot, and a sound; drawing goes on while it lasts.
    last.note(Kind::Saved);
    let s = r.step(last, true, true, false, ms(10));
    assert_eq!((s.look, s.sound), (Look::Dot, true));
    assert!(s.again_in.is_some());
    // The same copy on the next frame: no second sound; the blink goes on.
    let s = r.step(last, true, true, false, ms(60));
    assert_eq!((s.look, s.sound), (Look::Dot, false));
    let s = r.step(last, true, true, false, ms(10 + 250));
    assert_eq!(s.look, Look::Normal, "between the two blinks");
    assert!(s.again_in.is_some());
    assert_eq!(
        r.step(last, true, true, false, ms(10 + 400)).look,
        Look::Dot
    );
    assert_eq!(r.step(last, true, true, false, ms(10 + 600)), quiet);
    // A left-out copy: the calm dim, and never a sound.
    last.note(Kind::Skipped);
    let s = r.step(last, true, true, false, ms(1000));
    assert_eq!((s.look, s.sound), (Look::Dim, false));
    // Both settings off (the default): nothing at all.
    let mut r = Reactor::default();
    let mut last = Last::default();
    r.step(last, false, false, false, ms(0));
    last.note(Kind::Saved);
    assert_eq!(r.step(last, false, false, false, ms(5)), quiet);
    // The sound alone, with no blink.
    last.note(Kind::Saved);
    let s = r.step(last, false, true, false, ms(9));
    assert_eq!((s.look, s.sound), (Look::Normal, true));
    // Turning the blink off in the middle of one stops it.
    let mut r = Reactor::default();
    let mut last = Last::default();
    r.step(last, true, false, false, ms(0));
    last.note(Kind::Saved);
    assert_eq!(r.step(last, true, false, false, ms(5)).look, Look::Dot);
    assert_eq!(r.step(last, false, false, false, ms(6)).look, Look::Normal);
    // Reduce motion: one steady look, held, then gone.
    last.note(Kind::Saved);
    let t = ms(2000);
    assert_eq!(r.step(last, true, false, true, t).look, Look::Dot);
    for k in [100, 250, 500, 800] {
        let at = t + Duration::from_millis(k);
        assert_eq!(
            r.step(last, true, false, true, at).look,
            Look::Dot,
            "{k} ms"
        );
    }
    let at = t + Duration::from_millis(950);
    assert_eq!(r.step(last, true, false, true, at).look, Look::Normal);
}

#[test]
fn the_marks_paint_only_what_they_should() {
    let n = 20;
    let opaque = vec![[10u8, 10, 10, 255]; n * n].concat();
    // Normal: untouched.
    let mut same = opaque.clone();
    paint(&mut same, n, Look::Normal, [0, 200, 0]);
    assert_eq!(same, opaque);
    // Dim: every pixel keeps its colour and drops to 40 % opacity.
    let mut dim = opaque.clone();
    paint(&mut dim, n, Look::Dim, [0, 200, 0]);
    assert!(
        dim.as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3] == [10, 10, 10] && p[3] == 102)
    );
    // Dot: the centre of the dot has its colour; the far corner (top left) is untouched.
    let mut dot = opaque.clone();
    paint(&mut dot, n, Look::Dot, [0, 200, 0]);
    let px = |buf: &[u8], x: usize, y: usize| buf[(y * n + x) * 4..(y * n + x) * 4 + 4].to_vec();
    assert_eq!(px(&dot, 15, 15), vec![0, 200, 0, 255]);
    assert_eq!(px(&dot, 0, 0), px(&opaque, 0, 0));
    // A clear ring surrounds the dot.
    assert!(dot.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    // A transparent icon still gets its dot.
    let mut empty = vec![0u8; n * n * 4];
    paint(&mut empty, n, Look::Dot, [0, 200, 0]);
    assert_eq!(px(&empty, 15, 15), vec![0, 200, 0, 255]);
}
