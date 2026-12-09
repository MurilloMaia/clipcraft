//! Writes the app icon files used by the installers, from the SVG artwork in `assets/icons/`.
//!
//! Usage: cargo run --example make_icons -- <out dir>
//! Writes <out>/png/<size>.png (freedesktop hicolor sizes), <out>/clipcraft.ico,
//! <out>/clipcraft.icns, <out>/ClipCraft.iconset/ and <out>/tray/clipcraft-mac-44.png
//! (the colour macOS menu-bar icon) and <out>/tray/clipcraft-mark.png (the monochrome mark). Which artwork makes which size is
//! described in `apps/clipcraft/src/icon_render.rs`.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a developer tool for the icon files, run by hand and by tests, not part of the shipped app: a failure stops it with a message"
)]

#[path = "../src/icon_render.rs"]
mod icon_render;

use icon_render::{
    ICNS, ICO, ICONSET, LINUX_PNG, Platform, TRAY_MAC, icns_bytes, ico_bytes, icon, png_bytes,
    tray_mac, tray_mark, tray_mark_tile,
};
use std::path::Path;

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("a file in a folder")).expect("create dir");
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn main() {
    let out = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| "assets/icons".into());
    let out = Path::new(&out);

    // Only the hicolor sizes: cargo-packager installs every PNG in png/ under hicolor/.
    let png_dir = out.join("png");
    if let Ok(entries) = std::fs::read_dir(&png_dir) {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "png") {
                std::fs::remove_file(e.path()).expect("remove an old png");
            }
        }
    }
    for n in LINUX_PNG {
        write(
            &png_dir.join(format!("{n}.png")),
            &png_bytes(icon(n, Platform::Linux), n),
        );
    }

    let images: Vec<(u32, Vec<u8>)> = ICO
        .iter()
        .map(|&n| (n, icon(n, Platform::Windows)))
        .collect();
    write(&out.join("clipcraft.ico"), &ico_bytes(&images));

    let mac_images: Vec<(u32, Vec<u8>)> =
        ICNS.iter().map(|&n| (n, icon(n, Platform::Mac))).collect();
    write(&out.join("clipcraft.icns"), &icns_bytes(&mac_images));

    let set = out.join("ClipCraft.iconset");
    for (name, n) in ICONSET {
        write(&set.join(name), &png_bytes(icon(n, Platform::Mac), n));
    }
    write(
        &out.join("tray/clipcraft-mac-44.png"),
        &png_bytes(tray_mac(), TRAY_MAC),
    );
    write(
        &out.join("tray/clipcraft-mark.png"),
        &png_bytes(tray_mark(), TRAY_MAC),
    );
    write(
        &out.join("tray/clipcraft-mark-tile.png"),
        &png_bytes(tray_mark_tile(), TRAY_MAC),
    );
    println!("icons written to {}", out.display());
}
