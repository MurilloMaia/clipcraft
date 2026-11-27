//! The ClipCraft icon (a blue clipboard with three white lines), drawn at any size.
//!
//! The shapes live on a 64×64 grid; other sizes are sampled 4×4 per pixel, so 64 px gives
//! exactly the original pixels and the large sizes used for app icons stay sharp.
//! This file has no dependencies so `examples/make_icons.rs` can include it as well.

const BLUE: [u8; 3] = [64, 120, 255];
const CLIP: [u8; 3] = [200, 215, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// Color of the point (x, y) on the 64-unit grid, or None when it is outside the icon.
fn color_at(x: f32, y: f32) -> Option<[u8; 3]> {
    let within = |v: f32, lo: f32, hi: f32| v >= lo && v < hi;
    let inside = within(x, 8.0, 56.0) && within(y, 6.0, 60.0);
    let clip = within(x, 22.0, 42.0) && within(y, 2.0, 12.0);
    let line = inside
        && within(x, 16.0, 48.0)
        && [24.0, 34.0, 44.0].iter().any(|l| within(y, *l, *l + 3.0));
    if line {
        Some(WHITE)
    } else if clip {
        Some(CLIP)
    } else if inside {
        Some(BLUE)
    } else {
        None
    }
}

/// The icon as straight (not premultiplied) RGBA, `n` × `n` pixels.
pub fn rgba(n: u32) -> Vec<u8> {
    const S: u32 = 4;
    let n_us = n as usize;
    let mut out = vec![0u8; n_us * n_us * 4];
    let scale = 64.0 / n as f32;
    for py in 0..n {
        for px in 0..n {
            let (mut r, mut g, mut b, mut hits) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..S {
                for sx in 0..S {
                    let x = (px as f32 + (sx as f32 + 0.5) / S as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / S as f32) * scale;
                    if let Some(c) = color_at(x, y) {
                        r += c[0] as u32;
                        g += c[1] as u32;
                        b += c[2] as u32;
                        hits += 1;
                    }
                }
            }
            // No sample hit the shape: the pixel stays transparent.
            if let (Some(r), Some(g), Some(b)) = (
                r.checked_div(hits),
                g.checked_div(hits),
                b.checked_div(hits),
            ) {
                let i = (py as usize * n_us + px as usize) * 4;
                out[i] = r as u8;
                out[i + 1] = g as u8;
                out[i + 2] = b as u8;
                out[i + 3] = (hits * 255 / (S * S)) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// The window icon as it was drawn before this module existed, pixel by pixel.
    fn original_64() -> Vec<u8> {
        let n = 64usize;
        let mut rgba = vec![0u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let i = (y * n + x) * 4;
                let inside = (8..56).contains(&x) && (6..60).contains(&y);
                let clip = (22..42).contains(&x) && (2..12).contains(&y);
                let line = inside
                    && (16..48).contains(&x)
                    && [24, 34, 44].iter().any(|l| (*l..*l + 3).contains(&y));
                let px: [u8; 4] = if line {
                    [255, 255, 255, 255]
                } else if clip {
                    [200, 215, 255, 255]
                } else if inside {
                    [64, 120, 255, 255]
                } else {
                    [0, 0, 0, 0]
                };
                rgba[i..i + 4].copy_from_slice(&px);
            }
        }
        rgba
    }

    #[test]
    fn sixty_four_pixels_match_the_original_icon() {
        assert_eq!(super::rgba(64), original_64());
    }

    #[test]
    fn big_sizes_scale_the_same_shapes() {
        let big = super::rgba(1024);
        let small = original_64();
        // The center of every 16×16 block of the big icon has the color of the small pixel.
        for y in 0..64 {
            for x in 0..64 {
                let b = ((y * 16 + 8) * 1024 + (x * 16 + 8)) * 4;
                let s = (y * 64 + x) * 4;
                assert_eq!(&big[b..b + 4], &small[s..s + 4], "pixel {x},{y}");
            }
        }
    }
}
