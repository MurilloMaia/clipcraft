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
mod tests;
