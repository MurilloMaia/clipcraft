use super::*;

fn alpha(rgba: &[u8], n: u32, x: u32, y: u32) -> u8 {
    rgba[((y * n + x) * 4 + 3) as usize]
}

/// The largest difference of any channel between two images of the same size, colours
/// weighted by their alpha (a nearly clear pixel's colour hardly shows).
fn max_diff(a: &[u8], b: &[u8]) -> u32 {
    assert_eq!(a.len(), b.len());
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .map(|(p, q)| {
            let w = p[3].max(q[3]) as u32;
            let colour = (0..3).map(|i| p[i].abs_diff(q[i]) as u32 * w / 255).max();
            colour.unwrap_or(0).max(p[3].abs_diff(q[3]) as u32)
        })
        .max()
        .unwrap_or(0)
}

fn decode(png: &[u8]) -> (u32, Vec<u8>) {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("png")
        .to_rgba8();
    assert_eq!(img.width(), img.height());
    (img.width(), img.into_raw())
}

/// The images of an .ico written by `ico_bytes`, as (size, straight RGBA).
fn ico_images(ico: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap());
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    (0..count)
        .map(|i| {
            let e = 6 + 16 * i;
            let len = u32_at(e + 8) as usize;
            let at = u32_at(e + 12) as usize;
            let data = &ico[at..at + len];
            if data.starts_with(b"\x89PNG") {
                return decode(data);
            }
            let n = u32::from_le_bytes(data[4..8].try_into().unwrap());
            let n_us = n as usize;
            let mut px = vec![0u8; n_us * n_us * 4];
            for y in 0..n_us {
                for x in 0..n_us {
                    let s = 40 + ((n_us - 1 - y) * n_us + x) * 4;
                    let d = (y * n_us + x) * 4;
                    px[d..d + 4].copy_from_slice(&[data[s + 2], data[s + 1], data[s], data[s + 3]]);
                }
            }
            (n, px)
        })
        .collect()
}

/// The small files are drawn for their size: their canvas is exactly that many pixels.
#[test]
fn small_artwork_is_drawn_at_its_own_size() {
    for (n, svg) in SMALL {
        let tree = resvg::usvg::Tree::from_str(
            svg,
            &resvg::usvg::Options::default(),
            &resvg::usvg::Resolvers::default(),
        )
        .expect("parses");
        assert_eq!(tree.size().width(), n as f32, "clipcraft-{n}.svg");
        assert_eq!(tree.size().height(), n as f32, "clipcraft-{n}.svg");
    }
}

/// macOS: the body sits inside the 100/1024 margin of Apple's grid; the corners are clear.
/// Windows: the tight crop fills the square, and has no shadow below the body.
#[test]
fn master_follows_each_platform_grid() {
    let n = 1024;
    let mac = icon(n, Platform::Mac);
    // (Only the soft shadow reaches into the margin, and only near the body.)
    assert_eq!(alpha(&mac, n, 512, 40), 0, "margin above the body");
    assert_eq!(alpha(&mac, n, 40, 512), 0, "margin left of the body");
    assert_eq!(alpha(&mac, n, 512, 104), 255, "body starts at 100");
    assert!(alpha(&mac, n, 116, 116) < 64, "rounded corner");
    assert!(alpha(&mac, n, 512, 935) > 0, "drop shadow under the body");

    let win = icon(256, Platform::Windows);
    assert_eq!(
        alpha(&win, 256, 128, 3),
        255,
        "the body almost reaches the top"
    );
    assert_eq!(alpha(&win, 256, 128, 254), 0, "no shadow below the body");
    assert_eq!(alpha(&win, 256, 0, 0), 0, "rounded corner");
}

/// The hand-tuned sizes keep a solid body with a clear corner, and the board is pure white
/// in its centre column (the strongest contrast, on light and dark taskbars alike).
#[test]
fn small_sizes_have_a_solid_silhouette() {
    for (n, _) in SMALL {
        let px = icon(n, Platform::Windows);
        assert_eq!(alpha(&px, n, 0, 0), 0, "{n}: corner");
        assert_eq!(
            alpha(&px, n, n / 2, n - 3),
            255,
            "{n}: body near the bottom"
        );
        assert_eq!(alpha(&px, n, 2, n / 2), 255, "{n}: body near the left edge");
    }
}

/// The iconset source has all ten slots; macOS takes tuned art up to 32 px and the master
/// (with its margin) from 64 px up.
#[test]
fn iconset_has_every_macos_slot() {
    assert_eq!(ICONSET.len(), 10);
    for (name, n) in ICONSET {
        let base: u32 = name["icon_".len()..]
            .split('x')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let want = if name.ends_with("@2x.png") {
            base * 2
        } else {
            base
        };
        assert_eq!(n, want, "{name}");
        let from_master = source(n, Platform::Mac) == MASTER;
        assert_eq!(from_master, n >= 64, "{name}");
    }
}

#[test]
fn ico_lists_every_windows_size() {
    let images: Vec<(u32, Vec<u8>)> = ICO
        .iter()
        .map(|&n| (n, vec![0; (n * n * 4) as usize]))
        .collect();
    let ico = ico_bytes(&images);
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let sizes: Vec<u32> = (0..count)
        .map(|i| match ico[6 + 16 * i] {
            0 => 256,
            d => d as u32,
        })
        .collect();
    assert_eq!(sizes, ICO);
}

/// The images of an .icns written by `icns_bytes`, as (type, size, straight RGBA).
fn icns_images(icns: &[u8]) -> Vec<([u8; 4], u32, Vec<u8>)> {
    assert_eq!(&icns[..4], b"icns");
    let total = u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize;
    assert_eq!(total, icns.len(), "the header length covers the file");
    let mut at = 8;
    let mut out = Vec::new();
    while at < icns.len() {
        let kind: [u8; 4] = icns[at..at + 4].try_into().unwrap();
        let len = u32::from_be_bytes(icns[at + 4..at + 8].try_into().unwrap()) as usize;
        let data = &icns[at + 8..at + len];
        let (n, px) = match &kind {
            b"ic04" => (16, decode_argb(data, 16)),
            b"ic05" => (32, decode_argb(data, 32)),
            _ => decode(data),
        };
        out.push((kind, n, px));
        at += len;
    }
    assert_eq!(at, icns.len());
    out
}

/// An `ic04`/`ic05` image back to straight RGBA, the way macOS reads it.
fn decode_argb(data: &[u8], n: u32) -> Vec<u8> {
    assert_eq!(&data[..4], b"ARGB", "ic04/ic05 hold ARGB, never a PNG");
    let count = (n * n) as usize;
    let mut planes = Vec::new();
    let mut at = 4;
    for _ in 0..4 {
        let mut plane = Vec::with_capacity(count);
        while plane.len() < count {
            let b = data[at] as usize;
            if b < 0x80 {
                plane.extend_from_slice(&data[at + 1..at + 2 + b]);
                at += 2 + b;
            } else {
                plane.extend(std::iter::repeat_n(data[at + 1], b - 0x80 + 3));
                at += 2;
            }
        }
        assert_eq!(plane.len(), count, "a run crosses the end of a plane");
        planes.push(plane);
    }
    assert_eq!(at, data.len(), "nothing after the blue plane");
    (0..count)
        .flat_map(|i| {
            let a = planes[0][i];
            let straight = |c: u8| match a {
                0 => 0,
                a => ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8,
            };
            [
                straight(planes[1][i]),
                straight(planes[2][i]),
                straight(planes[3][i]),
                a,
            ]
        })
        .collect()
}

#[test]
fn icns_rle_round_trips_runs_and_literals() {
    let mut plane = vec![7u8; 300];
    plane.extend((0..=255u8).cycle().take(400));
    plane.extend([1, 1, 2, 2, 2, 3]);
    let rgba: Vec<u8> = plane.iter().flat_map(|&b| [b, b, b, 255]).collect();
    let n = 32;
    let mut img = rgba;
    img.resize((n * n * 4) as usize, 255);
    let back = decode_argb(&argb_bytes(&img), n);
    assert_eq!(back, img);
}

#[test]
fn icns_lists_every_macos_size() {
    let images: Vec<(u32, Vec<u8>)> = ICNS
        .iter()
        .map(|&n| (n, vec![0; (n * n * 4) as usize]))
        .collect();
    let kinds: Vec<([u8; 4], u32)> = icns_images(&icns_bytes(&images))
        .into_iter()
        .map(|(k, n, _)| (k, n))
        .collect();
    let want: Vec<([u8; 4], u32)> = [
        (*b"ic04", 16),
        (*b"ic05", 32),
        (*b"ic11", 32),
        (*b"ic12", 64),
        (*b"ic07", 128),
        (*b"ic08", 256),
        (*b"ic13", 256),
        (*b"ic09", 512),
        (*b"ic14", 512),
        (*b"ic10", 1024),
    ]
    .into();
    assert_eq!(kinds, want);
}

/// The committed bitmaps are what the SVGs make today (run scripts/make-icons.sh after an
/// SVG change). A little slack lets another CPU round a few pixels differently.
#[test]
fn committed_icons_match_the_svgs() {
    for n in LINUX_PNG {
        let path = format!(
            "{}/../../assets/icons/png/{n}.png",
            env!("CARGO_MANIFEST_DIR")
        );
        let (size, px) = decode(&std::fs::read(&path).expect(&path));
        assert_eq!(size, n, "{path}");
        assert!(
            max_diff(&px, &icon(n, Platform::Linux)) <= 3,
            "{path} is out of date: run scripts/make-icons.sh"
        );
    }
    let ico = std::fs::read(format!(
        "{}/../../assets/icons/clipcraft.ico",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("clipcraft.ico");
    let images = ico_images(&ico);
    assert_eq!(
        images.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        ICO,
        "clipcraft.ico is out of date"
    );
    for (n, px) in images {
        assert!(
            max_diff(&px, &icon(n, Platform::Windows)) <= 3,
            "clipcraft.ico ({n} px) is out of date: run scripts/make-icons.sh"
        );
    }
    let path = format!(
        "{}/../../assets/icons/tray/clipcraft-mac-44.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let (size, px) = decode(&std::fs::read(&path).expect(&path));
    assert_eq!(size, TRAY_MAC, "{path}");
    assert!(
        max_diff(&px, &tray_mac()) <= 3,
        "{path} is out of date: run scripts/make-icons.sh"
    );
    let path = format!(
        "{}/../../assets/icons/tray/clipcraft-mark.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let (size, px) = decode(&std::fs::read(&path).expect(&path));
    assert_eq!(size, TRAY_MAC, "{path}");
    assert!(
        max_diff(&px, &tray_mark()) <= 3,
        "{path} is out of date: run scripts/make-icons.sh"
    );
    let path = format!(
        "{}/../../assets/icons/tray/clipcraft-mark-tile.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let (size, px) = decode(&std::fs::read(&path).expect(&path));
    assert_eq!(size, TRAY_MAC, "{path}");
    assert!(
        max_diff(&px, &tray_mark_tile()) <= 3,
        "{path} is out of date: run scripts/make-icons.sh"
    );
    let icns = std::fs::read(format!(
        "{}/../../assets/icons/clipcraft.icns",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("clipcraft.icns");
    let images = icns_images(&icns);
    let mut sizes: Vec<u32> = images.iter().map(|(_, n, _)| *n).collect();
    sizes.dedup();
    assert_eq!(sizes, ICNS, "clipcraft.icns is out of date");
    for (_, n, px) in images {
        assert!(
            max_diff(&px, &icon(n, Platform::Mac)) <= 3,
            "clipcraft.icns ({n} px) is out of date: run scripts/make-icons.sh"
        );
    }
}
