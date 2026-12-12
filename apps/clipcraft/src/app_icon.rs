//! The ClipCraft icon inside the app: the window icon (also the Dock icon when the binary runs
//! outside ClipCraft.app), the colour menu-bar / tray icon and the icon beside the name on
//! Settings → About.
//!
//! All are PNGs from `assets/icons/png/`, rendered from the SVG artwork in `assets/icons/` by
//! `scripts/make-icons.sh` (see `apps/clipcraft/src/icon_render.rs`), so they always match the installers.

use eframe::egui;

/// macOS: the master with Apple's margin and shadow, like every other Dock icon. Elsewhere the
/// hand-tuned 48 px icon, which fills its square and stays sharp when the system shrinks it.
#[cfg(target_os = "macos")]
const WINDOW_PNG: &[u8] = include_bytes!("../../../assets/icons/png/256.png");
#[cfg(not(target_os = "macos"))]
const WINDOW_PNG: &[u8] = include_bytes!("../../../assets/icons/png/48.png");

/// The colour menu-bar / tray icon. macOS: the 44 px icon with a 36 px tile (22 pt at 2x, no
/// Dock margin or shadow, `icon_render::tray_mac`). Elsewhere the hand-tuned 48 px icon.
#[cfg(target_os = "macos")]
const TRAY_PNG: &[u8] = include_bytes!("../../../assets/icons/tray/clipcraft-mac-44.png");
#[cfg(not(target_os = "macos"))]
const TRAY_PNG: &[u8] = WINDOW_PNG;

/// Windows, Linux: the master at 256 px, for the About icon above 1x (it covers up to about
/// 4.58x). macOS draws About from its window icon, which is this same PNG, so adds nothing.
#[cfg(not(target_os = "macos"))]
const PNG_256: &[u8] = include_bytes!("../../../assets/icons/png/256.png");

/// How much of its square the blue body fills, across: the master's 824 of 1024 px (the rest is
/// the macOS margin and shadow), the hand-tuned 48 px icon's 45 of 48. The About icon's body
/// fills its square like the hand-tuned one, whichever PNG draws it.
const MASTER_BODY: f32 = 824.0 / 1024.0;
const SMALL_BODY: f32 = 45.0 / 48.0;

/// One embedded PNG the app can draw in its own window.
struct Art {
    png: &'static [u8],
    px: u32,
    body: f32,
}

/// What the About icon can be drawn from, smallest first. macOS: the 256 px window icon alone.
/// Windows, Linux: the hand-tuned 48 px window icon (exact at 1x), then the 256 px master. Either
/// way the biggest covers the icon up to about 4.58 pixels per point.
#[cfg(target_os = "macos")]
const ART: &[Art] = &[Art {
    png: WINDOW_PNG,
    px: 256,
    body: MASTER_BODY,
}];
#[cfg(not(target_os = "macos"))]
const ART: &[Art] = &[
    Art {
        png: WINDOW_PNG,
        px: 48,
        body: SMALL_BODY,
    },
    Art {
        png: PNG_256,
        px: 256,
        body: MASTER_BODY,
    },
];

/// The art for an icon `size` points square at `ppp` pixels per point: the smallest PNG with at
/// least as many pixels as it takes on screen (so up to about 4.58x for a 48-point icon it is
/// only ever made smaller), else the biggest. Returns its index in `ART` and the side of the square to draw that PNG in, in points
/// (bigger than `size` for the master, whose margin and shadow then fall outside `size`).
fn pick(size: f32, ppp: f32) -> (usize, f32) {
    let side = |a: &Art| size * SMALL_BODY / a.body;
    let i = ART
        .iter()
        .position(|a| a.px as f32 + 0.5 >= side(a) * ppp)
        .unwrap_or(ART.len() - 1);
    (i, side(&ART[i]))
}

/// The ClipCraft icon, `size` points square (Settings → About). Its PNG is chosen for the
/// screen's pixels per point and made into a texture once.
pub fn badge(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let ctx = ui.ctx().clone();
    let (i, side) = pick(size, ctx.pixels_per_point());
    let id = egui::Id::unique("clipcraft-app-icon").with(i);
    let tex = ctx
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let icon = decode(ART[i].png);
            let n = icon.size as usize;
            let tex = ctx.load_texture(
                format!("clipcraft-app-icon-{}", ART[i].px),
                egui::ColorImage::from_rgba_unmultiplied([n, n], &icon.rgba),
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            );
            ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    // The master's margin and shadow fall outside `rect`, so every PNG shows the same body.
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(
        tex.id(),
        egui::Rect::from_center_size(rect.center(), egui::vec2(side, side)),
        uv,
        egui::Color32::WHITE,
    );
    resp
}

/// A square image as straight (not premultiplied) RGBA.
pub struct Rgba {
    pub rgba: Vec<u8>,
    pub size: u32,
}

/// The icon in `png`. The PNGs are embedded and checked by the tests, so this does not fail; if
/// one ever did, the app says so in the log and draws a plain square instead of stopping (#280).
fn decode(png: &[u8]) -> Rgba {
    match try_decode(png) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("an embedded icon would not decode, drawing a plain one: {e}");
            fallback()
        }
    }
}

fn try_decode(png: &[u8]) -> Result<Rgba, image::ImageError> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)?.to_rgba8();
    debug_assert_eq!(img.width(), img.height());
    Ok(Rgba {
        size: img.width(),
        rgba: img.into_raw(),
    })
}

/// A solid accent-blue square, for when an embedded PNG cannot be read.
fn fallback() -> Rgba {
    const SIZE: u32 = 32;
    Rgba {
        size: SIZE,
        rgba: [0x2f, 0x6f, 0xed, 0xff].repeat((SIZE * SIZE) as usize),
    }
}

/// The window icon.
pub fn window() -> Rgba {
    decode(WINDOW_PNG)
}

/// The colour menu-bar / tray icon: 44 × 44 on macOS, 48 × 48 elsewhere.
pub fn tray() -> Rgba {
    decode(TRAY_PNG)
}

#[cfg(test)]
mod tests;
