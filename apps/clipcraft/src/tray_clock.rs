//! The small clock on the menu-bar / tray icon while a temporary item is waiting (#364): a round
//! clock in the bottom-right corner, cut out of the mark with a thin gap, whose pie slice is the
//! time left. It is drawn into the icon's pixels, so it is the same on every mark: black on the
//! macOS template marks (the system tints it with the rest of the icon) and a colour on the
//! others.
//!
//! The clock is quantised to `STEPS` slices, so the icon is sent to the system only when it
//! looks different, and `steps_left` never says "gone" while the item is still there (the last
//! slice stays until the item goes).

use crate::store::Store;

/// How many pie slices the clock can show. 24 is a quarter every 6 steps; with the default
/// 60 s it moves every 2.5 s.
pub const STEPS: u8 = 24;

/// The colour the clock takes where the icon is not a template (it shows on a light and on a
/// dark bar).
pub const COLOR: [u8; 3] = [255, 149, 0];

/// Where the clock sits, as fractions of the icon's side: its centre and its outer radius (10 px
/// in the 44 px icon).
const CENTER: f32 = 0.76;
const RADIUS: f32 = 10.0 / 44.0;
/// The clear gap around the clock, and the ring's width, as fractions of the side.
const GAP: f32 = 0.045;
const RING: f32 = 0.045;
/// The space between the ring and the pie.
const INSET: f32 = 0.035;
/// Sub-samples per side for smooth edges.
const SUPER: usize = 4;

/// How full the clock should be now, in `1..=STEPS`, or `None` when no temporary item is waiting
/// (nothing to show). The item that goes first decides. An item that is pinned, or has no time,
/// is not waiting.
pub fn steps_left(store: &Store, now: u64) -> Option<u8> {
    let ttl = u64::from(store.settings.sensitive_ttl_secs).max(1);
    let left = store
        .clips
        .iter()
        .filter(|c| !c.pinned && c.sensitive.is_some())
        .filter_map(|c| c.expires_at)
        .map(|at| at.saturating_sub(now))
        .min()?;
    let frac = (left as f32 / ttl.max(left) as f32).clamp(0.0, 1.0);
    Some(((frac * f32::from(STEPS)).ceil() as u8).clamp(1, STEPS))
}

/// Draw the clock with `steps` slices (`1..=STEPS`) into straight-alpha RGBA `rgba`, an `n` ×
/// `n` icon, in `color`: the corner is cleared first, so the mark never touches the clock.
pub fn paint(rgba: &mut [u8], n: usize, steps: u8, color: [u8; 3]) {
    debug_assert_eq!(rgba.len(), n * n * 4);
    let nf = n as f32;
    let (cx, cy) = (nf * CENTER, nf * CENTER);
    let outer = nf * RADIUS;
    let clear = outer + nf * GAP;
    let pie_r = outer - nf * (RING + INSET);
    let frac = f32::from(steps.min(STEPS)) / f32::from(STEPS);
    // Only the corner box can change.
    let lo = ((cx - clear - 1.0).floor().max(0.0)) as usize;
    let hi = ((cx + clear + 1.0).ceil() as usize).min(n);
    for y in lo..hi {
        for x in lo..hi {
            let (mut cut, mut ink) = (0usize, 0usize);
            for sy in 0..SUPER {
                for sx in 0..SUPER {
                    let px = x as f32 + (sx as f32 + 0.5) / SUPER as f32 - cx;
                    let py = y as f32 + (sy as f32 + 0.5) / SUPER as f32 - cy;
                    let d = px.hypot(py);
                    if d <= clear {
                        cut += 1;
                    }
                    let in_ring = d <= outer && d >= outer - nf * RING;
                    // Clockwise from 12 o'clock, as a fraction of the full turn.
                    let turn = (px.atan2(-py) / std::f32::consts::TAU).rem_euclid(1.0);
                    if in_ring || (d <= pie_r && turn < frac) {
                        ink += 1;
                    }
                }
            }
            if cut == 0 {
                continue;
            }
            let total = (SUPER * SUPER) as f32;
            let i = (y * n + x) * 4;
            let bg_a = f32::from(rgba[i + 3]) / 255.0 * (1.0 - cut as f32 / total);
            let fg_a = ink as f32 / total;
            let out_a = fg_a + bg_a * (1.0 - fg_a);
            if out_a > 0.0 {
                for k in 0..3 {
                    let c = (f32::from(color[k]) * fg_a
                        + f32::from(rgba[i + k]) * bg_a * (1.0 - fg_a))
                        / out_a;
                    rgba[i + k] = c.round() as u8;
                }
            }
            rgba[i + 3] = (out_a * 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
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
}
