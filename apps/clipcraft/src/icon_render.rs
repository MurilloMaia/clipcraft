//! Turns the icon artwork in `assets/icons/*.svg` into every bitmap the installers use.
//!
//! Shared by `examples/make_icons.rs`, which writes the files, and the tests, which check that
//! the committed files still match the SVGs. It renders with resvg, a dev-dependency, so none
//! of this is in the app itself (the app embeds only a few of the PNGs, see `app_icon.rs`).
//!
//! Which artwork makes which size:
//! - 16, 20, 22, 24, 32, 40 and 48 px have their own hand-tuned files (`clipcraft-<n>.svg`),
//!   drawn on that size's pixel grid with fewer details, so nothing turns to blur.
//! - Bigger sizes come from the master `clipcraft.svg`. macOS and Linux use it as drawn (the
//!   macOS grid: 824 px body, 100 px margin, drop shadow). Windows uses a tight crop of it
//!   (no shadow, the body almost to the edge), as Windows icons fill their square; its 64 px
//!   image is the 32 px artwork at exactly 2x.
//! - The macOS menu-bar icon (`assets/icons/tray/clipcraft-mac-44.png`) is the 48 px artwork
//!   scaled to a 36 px tile on a 44 px canvas ([`tray_mac`]).
//! - The monochrome menu-bar mark (`assets/icons/tray/clipcraft-mark.svg`, rendered to
//!   `clipcraft-mark.png`, [`tray_mark`]) is a solid clipboard, 42 px tall, with its clip in a
//!   notch and the selected row (a check and a dash) and two text lines cut out; it is black
//!   with transparency, so macOS tints it as a template.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a developer tool for the icon files, run by hand and by tests, not part of the shipped app: a failure stops it with a message"
)]

/// The master artwork (1024 px canvas, macOS grid).
pub const MASTER: &str = include_str!("../../../assets/icons/clipcraft.svg");

/// The hand-tuned small artwork, by its pixel size.
pub const SMALL: [(u32, &str); 7] = [
    (16, include_str!("../../../assets/icons/clipcraft-16.svg")),
    (20, include_str!("../../../assets/icons/clipcraft-20.svg")),
    (22, include_str!("../../../assets/icons/clipcraft-22.svg")),
    (24, include_str!("../../../assets/icons/clipcraft-24.svg")),
    (32, include_str!("../../../assets/icons/clipcraft-32.svg")),
    (40, include_str!("../../../assets/icons/clipcraft-40.svg")),
    (48, include_str!("../../../assets/icons/clipcraft-48.svg")),
];

/// freedesktop hicolor sizes, written to `assets/icons/png/<n>.png`. cargo-packager installs
/// each one as `/usr/share/icons/hicolor/<n>x<n>/apps/clipcraft.png`.
pub const LINUX_PNG: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];

/// The images in `clipcraft.ico` (Windows 11: 16 to 48 for the shell at 100 to 300 %, 64 and
/// 256 for large views).
pub const ICO: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// The PNG files of `ClipCraft.iconset` and their pixel sizes.
pub const ICONSET: [(&str, u32); 10] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
];

/// Unique pixel sizes stored in the macOS ICNS container.
pub const ICNS: [u32; 7] = [16, 32, 64, 128, 256, 512, 1024];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

/// The hand-tuned artwork for exactly `n` px, if there is one.
pub fn small(n: u32) -> Option<&'static str> {
    SMALL.iter().find(|(s, _)| *s == n).map(|(_, svg)| *svg)
}

/// The master cropped for Windows: the drop shadow removed and the view tightened so the body
/// fills about 98 % of the square.
pub fn tight(master: &str) -> String {
    const START: &str = "<!-- shadow -->";
    const END: &str = "<!-- /shadow -->";
    let a = master.find(START).expect("the master marks its shadow");
    let b = master
        .find(END)
        .expect("the master marks the end of its shadow")
        + END.len();
    let mut out = format!("{}{}", &master[..a], &master[b..]);
    let full = r#"viewBox="0 0 1024 1024""#;
    assert!(out.contains(full), "the master's viewBox is 0 0 1024 1024");
    out = out.replacen(full, r#"viewBox="92 92 840 840""#, 1);
    out
}

/// The SVG source for `n` px on `platform`.
pub fn source(n: u32, platform: Platform) -> String {
    // macOS keeps the master's margin from 64 px up; below that the tuned files read better.
    if let Some(svg) = small(n).filter(|_| platform != Platform::Mac || n <= 32) {
        return svg.to_string();
    }
    match platform {
        // 64 is exactly twice the 32 px grid: its bolder rows stay sharp, where the master's
        // would be under 2 px.
        Platform::Windows if n == 64 => small(32).expect("32 px artwork").to_string(),
        Platform::Windows => tight(MASTER),
        Platform::Mac | Platform::Linux => MASTER.to_string(),
    }
}

/// `svg` rendered at `n` × `n` px, as straight (not premultiplied) RGBA.
pub fn render(svg: &str, n: u32) -> Vec<u8> {
    let tree = resvg::usvg::Tree::from_str(
        svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("icon SVG parses");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(n, n).expect("icon size");
    let size = tree.size();
    let transform =
        resvg::tiny_skia::Transform::from_scale(n as f32 / size.width(), n as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

/// The macOS menu-bar icon's canvas: 44 px, shown at 22 pt on a Retina bar.
pub const TRAY_MAC: u32 = 44;

/// How many pixels of the 44 the coloured tile fills across (18 pt, like the other menu-bar
/// icons); the rest is clear margin. There is no Dock margin or shadow.
pub const TRAY_MAC_TILE: f32 = 36.0;

/// The colour menu-bar icon for macOS: the hand-tuned 48 px artwork (its tile spans 1 to 47)
/// scaled down so the tile fills [`TRAY_MAC_TILE`] px, centred in a [`TRAY_MAC`] px canvas.
/// Straight RGBA.
pub fn tray_mac() -> Vec<u8> {
    let svg = small(48).expect("48 px artwork");
    let tree = resvg::usvg::Tree::from_str(
        svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("icon SVG parses");
    let n = TRAY_MAC;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(n, n).expect("icon size");
    let scale = TRAY_MAC_TILE / 46.0;
    let centre = n as f32 / 2.0 - 24.0 * scale;
    let transform =
        resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(centre, centre);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

/// The monochrome ClipCraft mark (`assets/icons/tray/clipcraft-mark.svg`), 44 px, black with
/// transparency. The SVG uses masks, and resvg crops a masked layer to whole pixels, which
/// would snap the tile's edge; so it is drawn at 4x and averaged down, which keeps the
/// anti-aliased edge a browser or `rsvg-convert` gives. The clipboard fills 42 of the 44 px.
pub fn tray_mark() -> Vec<u8> {
    mono_44(include_str!(
        "../../../assets/icons/tray/clipcraft-mark.svg"
    ))
}

/// The earlier monochrome mark (`assets/icons/tray/clipcraft-mark-tile.svg`): the app icon's
/// tile with the clipboard cut out, still offered in Settings → Menu bar. Drawn like
/// [`tray_mark`].
pub fn tray_mark_tile() -> Vec<u8> {
    mono_44(include_str!(
        "../../../assets/icons/tray/clipcraft-mark-tile.svg"
    ))
}

/// A black-with-transparency SVG at 44 px, drawn at 4x and averaged down.
fn mono_44(svg: &str) -> Vec<u8> {
    const K: u32 = 4;
    let big = render(svg, TRAY_MAC * K);
    let wide = (TRAY_MAC * K) as usize;
    let mut out = Vec::with_capacity((TRAY_MAC * TRAY_MAC * 4) as usize);
    for y in 0..TRAY_MAC as usize {
        for x in 0..TRAY_MAC as usize {
            let mut sum = 0u32;
            for dy in 0..K as usize {
                for dx in 0..K as usize {
                    sum += u32::from(
                        big[((y * K as usize + dy) * wide + x * K as usize + dx) * 4 + 3],
                    );
                }
            }
            out.extend_from_slice(&[0, 0, 0, (sum + K * K / 2).div_euclid(K * K) as u8]);
        }
    }
    out
}

/// The icon for `n` px on `platform`, as straight RGBA.
pub fn icon(n: u32, platform: Platform) -> Vec<u8> {
    render(&source(n, platform), n)
}

pub fn png_bytes(rgba: Vec<u8>, n: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_raw(n, n, rgba).expect("icon size");
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("encode png");
    out.into_inner()
}

/// A Windows .ico. Images under 256 px are stored as 32-bit BMPs (every Windows tool reads
/// those), the 256 px one as PNG (the only size where Windows expects it).
pub fn ico_bytes(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let entries: Vec<(u32, Vec<u8>)> = images
        .iter()
        .map(|(n, rgba)| {
            let data = if *n >= 256 {
                png_bytes(rgba.clone(), *n)
            } else {
                bmp_entry(rgba, *n)
            };
            (*n, data)
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (n, data) in &entries {
        let dim = if *n >= 256 { 0 } else { *n as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &entries {
        out.extend_from_slice(data);
    }
    out
}

/// A macOS ICNS container laid out the way Apple's `iconutil` writes one.
///
/// 16 and 32 px go in `ic04`/`ic05` as ARGB (premultiplied, each channel run-length coded):
/// macOS reads those two types only that way, and a PNG in them, or in the old `icp4`/`icp5`/
/// `icp6` types, comes out as coloured noise in Finder and the Dock's small views. The other
/// sizes are PNGs, each in its 1x type and, where it doubles a smaller size, its 2x type too.
pub fn icns_bytes(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut chunks = Vec::new();
    let mut push = |kind: &[u8; 4], data: &[u8]| {
        chunks.extend_from_slice(kind);
        chunks.extend_from_slice(&((data.len() + 8) as u32).to_be_bytes());
        chunks.extend_from_slice(data);
    };
    for (n, rgba) in images {
        let png = || png_bytes(rgba.clone(), *n);
        match *n {
            16 => push(b"ic04", &argb_bytes(rgba)),
            32 => {
                push(b"ic05", &argb_bytes(rgba));
                push(b"ic11", &png());
            }
            64 => push(b"ic12", &png()),
            128 => push(b"ic07", &png()),
            256 => {
                let png = png();
                push(b"ic08", &png);
                push(b"ic13", &png);
            }
            512 => {
                let png = png();
                push(b"ic09", &png);
                push(b"ic14", &png);
            }
            1024 => push(b"ic10", &png()),
            _ => panic!("unsupported ICNS image size: {n}"),
        }
    }
    let mut out = Vec::with_capacity(chunks.len() + 8);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&((chunks.len() + 8) as u32).to_be_bytes());
    out.extend_from_slice(&chunks);
    out
}

/// An ICNS `ic04`/`ic05` image: "ARGB", then the alpha, red, green and blue planes, colour
/// premultiplied by alpha, each run-length coded on its own ([`icns_rle`]).
fn argb_bytes(rgba: &[u8]) -> Vec<u8> {
    let px = rgba.as_chunks::<4>().0;
    let premultiply = |c: u8, a: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
    let alpha: Vec<u8> = px.iter().map(|p| p[3]).collect();
    let mut out = b"ARGB".to_vec();
    out.extend(icns_rle(&alpha));
    for i in 0..3 {
        let plane: Vec<u8> = px.iter().map(|p| premultiply(p[i], p[3])).collect();
        out.extend(icns_rle(&plane));
    }
    out
}

/// ICNS run-length coding: a byte below 0x80 is followed by that many plus one literal bytes; a
/// byte from 0x80 repeats the next byte (that value minus 0x80, plus 3) times.
fn icns_rle(plane: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let run_at = |i: usize| {
        plane[i..]
            .iter()
            .take(130)
            .take_while(|&&b| b == plane[i])
            .count()
    };
    let mut i = 0;
    while i < plane.len() {
        let run = run_at(i);
        if run >= 3 {
            out.push((run - 3 + 0x80) as u8);
            out.push(plane[i]);
            i += run;
            continue;
        }
        let start = i;
        while i < plane.len() && i - start < 128 && run_at(i) < 3 {
            i += 1;
        }
        out.push((i - start - 1) as u8);
        out.extend_from_slice(&plane[start..i]);
    }
    out
}

/// One .ico image as a DIB: BITMAPINFOHEADER (height doubled for the mask), BGRA rows bottom
/// up, then the 1-bit AND mask (all zero: the alpha channel decides).
fn bmp_entry(rgba: &[u8], n: u32) -> Vec<u8> {
    let n_us = n as usize;
    let mask_row = n_us.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(40 + n_us * n_us * 4 + mask_row * n_us);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(n as i32).to_le_bytes());
    out.extend_from_slice(&(2 * n as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&((n_us * n_us * 4) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette counts
    for y in (0..n_us).rev() {
        for x in 0..n_us {
            let i = (y * n_us + x) * 4;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    out.resize(out.len() + mask_row * n_us, 0);
    out
}

#[cfg(test)]
mod tests;
