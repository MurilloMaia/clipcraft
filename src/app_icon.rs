//! The ClipCraft icon inside the app: the window icon (also the Dock icon when the binary runs
//! outside ClipCraft.app) and the colour tray icon on Windows and Linux.
//!
//! Both are PNGs from `assets/icons/png/`, rendered from the SVG artwork in `assets/icons/` by
//! `scripts/make-icons.sh` (see `src/icon_render.rs`), so they always match the installers.

/// macOS: the master with Apple's margin and shadow, like every other Dock icon. Elsewhere the
/// hand-tuned 48 px icon, which fills its square and stays sharp when the system shrinks it.
#[cfg(target_os = "macos")]
const WINDOW_PNG: &[u8] = include_bytes!("../assets/icons/png/256.png");
#[cfg(not(target_os = "macos"))]
const WINDOW_PNG: &[u8] = include_bytes!("../assets/icons/png/48.png");

/// The tray shows the hand-tuned 32 px icon (the system scales it to 16 to 24 px).
#[cfg(not(target_os = "macos"))]
const TRAY_PNG: &[u8] = include_bytes!("../assets/icons/png/32.png");

/// A square image as straight (not premultiplied) RGBA.
pub struct Rgba {
    pub rgba: Vec<u8>,
    pub size: u32,
}

fn decode(png: &[u8]) -> Rgba {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("the embedded icon is a valid PNG")
        .to_rgba8();
    debug_assert_eq!(img.width(), img.height());
    Rgba {
        size: img.width(),
        rgba: img.into_raw(),
    }
}

/// The window icon.
pub fn window() -> Rgba {
    decode(WINDOW_PNG)
}

/// The colour tray icon (Windows, Linux).
#[cfg(not(target_os = "macos"))]
pub fn tray() -> Rgba {
    decode(TRAY_PNG)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(icon: &Rgba, size: u32) {
        assert_eq!(icon.size, size);
        assert_eq!(icon.rgba.len(), (size * size * 4) as usize);
        let alpha = |x: u32, y: u32| icon.rgba[((y * size + x) * 4 + 3) as usize];
        for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
            assert_eq!(alpha(x, y), 0, "corner {x},{y} is clear");
        }
        assert_eq!(alpha(size / 2, size / 2), 255, "the middle is solid");
    }

    #[test]
    fn window_icon_is_the_packaged_icon() {
        let size = if cfg!(target_os = "macos") { 256 } else { 48 };
        check(&window(), size);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn tray_icon_is_the_small_icon() {
        check(&tray(), 32);
    }
}
