//! Writes the app icon files used by the installers, from the icon drawn in `src/app_icon.rs`.
//!
//! Usage: cargo run --example make_icons -- <out dir>
//! Writes <out>/png/<size>.png, <out>/clipcraft.ico and <out>/ClipCraft.iconset/ (turn that
//! into clipcraft.icns with `iconutil -c icns`; scripts/make-icons.sh does both steps).

#[path = "../src/app_icon.rs"]
#[allow(
    dead_code,
    reason = "the example uses only the icon drawing, not the whole module"
)]
mod app_icon;

use std::path::Path;

fn png_bytes(n: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_raw(n, n, app_icon::rgba(n)).expect("icon size");
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("encode png");
    out.into_inner()
}

/// A Windows .ico holding PNG images (allowed since Windows Vista).
fn ico_bytes(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = sizes.iter().map(|&n| (n, png_bytes(n))).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (n, data) in &images {
        let dim = if *n >= 256 { 0 } else { *n as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    out
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("a file in a folder")).expect("create dir");
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/icons".into());
    let out = Path::new(&out);
    for n in [16, 32, 48, 64, 128, 256, 512, 1024] {
        write(&out.join("png").join(format!("{n}.png")), &png_bytes(n));
    }
    write(
        &out.join("clipcraft.ico"),
        &ico_bytes(&[16, 24, 32, 48, 64, 128, 256]),
    );
    let set = out.join("ClipCraft.iconset");
    for n in [16, 32, 128, 256, 512] {
        write(&set.join(format!("icon_{n}x{n}.png")), &png_bytes(n));
        write(&set.join(format!("icon_{n}x{n}@2x.png")), &png_bytes(n * 2));
    }
    println!("icons written to {}", out.display());
}
