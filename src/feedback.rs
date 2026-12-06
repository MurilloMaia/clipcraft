//! A quiet sign that a copy was seen (#232): the menu-bar or tray icon changes for a moment, and
//! on request a short sound plays. No notification and no text, so nothing about the copy shows
//! on screen (a screen being shared included).
//!
//! The watcher notes what happened to each copy (`Store::note_feedback`); the window turns that
//! into the icon's look over the next half second (`look`). Both Settings are off by default.

/// What happened to a copy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// It was saved: a dot blinks on the icon.
    Saved,
    /// It was left out (an excluded app, a pattern, saving paused, "Ignore next copy"): the
    /// icon dims once, calmer than the blink.
    Skipped,
}

/// The newest copy that has something to show: a counter that grows with each one, so the same
/// kind twice in a row is still seen as new.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Last {
    pub seq: u64,
    pub kind: Option<Kind>,
}

impl Last {
    pub fn note(&mut self, kind: Kind) {
        self.seq += 1;
        self.kind = Some(kind);
    }
}

/// What the icon looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Normal,
    /// The copy was saved: the icon with a dot.
    Dot,
    /// The copy was left out: the icon dimmed.
    Dim,
}

/// How long a static change lasts when "Reduce motion" is on: one short, steady change, no
/// flicker.
pub const STEADY_SECS: f64 = 0.9;

/// The blink of a saved copy: (from, to) seconds with the dot, twice.
const BLINK: [(f64, f64); 2] = [(0.0, 0.18), (0.32, 0.5)];

/// How long the dim of a left-out copy lasts.
const DIM_SECS: f64 = 0.4;

/// The icon `elapsed` seconds after a copy of this `kind`. With `reduce_motion` the change is
/// one steady look for `STEADY_SECS` instead of a blink.
pub fn look(kind: Kind, elapsed: f64, reduce_motion: bool) -> Look {
    let mark = match kind {
        Kind::Saved => Look::Dot,
        Kind::Skipped => Look::Dim,
    };
    if elapsed < 0.0 {
        return Look::Normal;
    }
    if reduce_motion {
        return if elapsed < STEADY_SECS {
            mark
        } else {
            Look::Normal
        };
    }
    match kind {
        Kind::Saved if BLINK.iter().any(|(a, b)| (*a..*b).contains(&elapsed)) => mark,
        Kind::Skipped if elapsed < DIM_SECS => mark,
        _ => Look::Normal,
    }
}

/// Seconds after which the icon is back to normal for good.
pub fn total_secs(kind: Kind, reduce_motion: bool) -> f64 {
    if reduce_motion {
        return STEADY_SECS;
    }
    match kind {
        Kind::Saved => BLINK[BLINK.len() - 1].1,
        Kind::Skipped => DIM_SECS,
    }
}

/// What the window does about feedback, frame by frame: it remembers the last copy it has seen,
/// starts a blink for a new one, and says what the icon should look like now.
#[derive(Default)]
pub struct Reactor {
    /// The counter of the last copy seen; None before the first frame, so what was already
    /// there when the app started is not reacted to.
    seen: Option<u64>,
    blink: Option<(std::time::Instant, Kind)>,
}

/// What `Reactor::step` decides for one frame.
#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    /// The icon's look for this frame.
    pub look: Look,
    /// Play the sound now (a copy was saved, and the sound is on).
    pub sound: bool,
    /// Draw again after this long, to carry the blink on.
    pub again_in: Option<std::time::Duration>,
}

impl Reactor {
    pub fn step(
        &mut self,
        last: Last,
        blink_on: bool,
        sound_on: bool,
        reduce_motion: bool,
        now: std::time::Instant,
    ) -> Step {
        let fresh = self.seen.is_some_and(|s| s != last.seq);
        self.seen = Some(last.seq);
        let mut sound = false;
        if let (true, Some(kind)) = (fresh, last.kind) {
            sound = sound_on && kind == Kind::Saved;
            if blink_on {
                self.blink = Some((now, kind));
            }
        }
        if !blink_on {
            self.blink = None;
        }
        let Some((t0, kind)) = self.blink else {
            return Step {
                look: Look::Normal,
                sound,
                again_in: None,
            };
        };
        let elapsed = now.saturating_duration_since(t0).as_secs_f64();
        if elapsed >= total_secs(kind, reduce_motion) {
            self.blink = None;
            return Step {
                look: Look::Normal,
                sound,
                again_in: None,
            };
        }
        Step {
            look: look(kind, elapsed, reduce_motion),
            sound,
            again_in: Some(std::time::Duration::from_millis(40)),
        }
    }
}

/// Paint the mark of `look` onto an icon of `n` × `n` RGBA pixels: a dot (`dot` colour) with a
/// clear ring around it in a corner, or the whole icon at 40 % opacity. `Normal` changes nothing.
pub fn paint(rgba: &mut [u8], n: usize, look: Look, dot: [u8; 3]) {
    debug_assert_eq!(rgba.len(), n * n * 4);
    match look {
        Look::Normal => {}
        Look::Dim => {
            for px in rgba.as_chunks_mut::<4>().0 {
                px[3] = (u16::from(px[3]) * 4 / 10) as u8;
            }
        }
        Look::Dot => {
            let nf = n as f32;
            let (cx, cy, r) = (nf * 0.74, nf * 0.74, nf * 0.17);
            for y in 0..n {
                for x in 0..n {
                    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                    let i = (y * n + x) * 4;
                    if d <= r {
                        rgba[i..i + 4].copy_from_slice(&[dot[0], dot[1], dot[2], 255]);
                    } else if d <= r + nf * 0.06 {
                        // A clear ring, so the dot stands out from the icon behind it.
                        rgba[i + 3] = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
        let px =
            |buf: &[u8], x: usize, y: usize| buf[(y * n + x) * 4..(y * n + x) * 4 + 4].to_vec();
        assert_eq!(px(&dot, 15, 15), vec![0, 200, 0, 255]);
        assert_eq!(px(&dot, 0, 0), px(&opaque, 0, 0));
        // A clear ring surrounds the dot.
        assert!(dot.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
        // A transparent icon still gets its dot.
        let mut empty = vec![0u8; n * n * 4];
        paint(&mut empty, n, Look::Dot, [0, 200, 0]);
        assert_eq!(px(&empty, 15, 15), vec![0, 200, 0, 255]);
    }
}
