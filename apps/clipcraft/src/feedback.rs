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
mod tests;
