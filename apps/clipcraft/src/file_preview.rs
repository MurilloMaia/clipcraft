//! A preview of a copied file in the detail panel (#461): a picture, drawn like a copied image,
//! or the first page of a PDF, drawn by the system (macOS and Windows; Linux has no renderer this
//! project may use, and says so).
//!
//! The file is read only when the person asks, with **Show preview** (⌘Y) or **Check files**,
//! never while they move through the list (#221). It is read and decoded on a thread of its own,
//! up to [`MAX_BYTES`], and made at most [`MAX_SIDE`] pixels across. The preview lives in memory
//! for as long as the app runs: it is never written to the history, a backup or an export.

use clipcraft_model::files::{self, FileKind};
use eframe::egui;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::sync::LockExt;

/// The biggest file read for a preview. A larger one says so instead.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The longest side of a preview, in pixels.
pub const MAX_SIDE: u32 = 1280;

/// The most pixels a picture may have before it is decoded (a 16,384 × 16,384 picture is 1 GB in
/// memory; this is 100 megapixels).
const MAX_PIXELS: u64 = 100_000_000;

/// Why there is no preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file is no longer there, or can't be opened.
    Gone,
    /// Larger than [`MAX_BYTES`], or more than [`MAX_PIXELS`].
    TooBig,
    /// A kind or a format this computer can't show (HEIC, SVG; a PDF on Linux).
    Unsupported,
    /// It says it is a picture but can't be read as one.
    Unreadable,
    /// A PDF the system can't open (damaged, or locked with a password).
    PdfUnreadable,
}

impl Problem {
    /// What the detail panel says instead of the preview.
    pub fn text(self) -> &'static str {
        let t = crate::i18n::t;
        match self {
            Problem::Gone => t("No longer there"),
            Problem::TooBig => t("Too big to preview"),
            Problem::Unsupported => t("No preview for this kind of file on this computer"),
            Problem::Unreadable => t("Couldn't read this file as a picture"),
            Problem::PdfUnreadable => {
                t("Couldn't open this PDF. It may be damaged or locked with a password.")
            }
        }
    }
}

/// A preview as the detail panel finds it.
pub enum Shown {
    Loading,
    Ready(egui::TextureHandle),
    Missing(Problem),
}

/// A preview read on its thread: the item and the picture, or why there is none.
type Finished = (u64, Result<egui::ColorImage, Problem>);

/// The most previews kept at once; asking for one more lets the oldest go.
pub const KEPT: usize = 8;

/// The previews asked for, by item, at most [`KEPT`]. Read on threads; the frame that finds a
/// result makes the texture.
#[derive(Default)]
pub struct Previews {
    shown: HashMap<u64, Shown>,
    /// The items in `shown`, oldest first.
    order: Vec<u64>,
    done: Arc<Mutex<Vec<Finished>>>,
}

/// The first path of a copy that can be previewed.
pub fn previewable(paths: &[String]) -> Option<&str> {
    paths
        .iter()
        .map(String::as_str)
        .find(|p| files::kind(p).previewable())
}

impl Previews {
    /// Start reading the preview of item `id` from `path`, unless it is already there or on its
    /// way. `now`: read it on this thread (a `--screenshot` run, which can't wait for a frame).
    pub fn request(&mut self, ctx: &egui::Context, id: u64, path: &str, now: bool) {
        if matches!(self.shown.get(&id), Some(Shown::Loading | Shown::Ready(_))) {
            return;
        }
        self.keep(id);
        let path = path.to_string();
        let done = Arc::clone(&self.done);
        if now {
            done.lock_or_recover().push((id, load(&path)));
            return;
        }
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("file-preview".into())
            .spawn(move || {
                let result = load(&path);
                done.lock_or_recover().push((id, result));
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.shown.insert(id, Shown::Missing(Problem::Unreadable));
        }
    }

    /// The preview of item `id`, if one was asked for. Makes the textures of what finished.
    pub fn get(&mut self, ctx: &egui::Context, id: u64) -> Option<&Shown> {
        let finished: Vec<_> = std::mem::take(&mut *self.done.lock_or_recover());
        for (done_id, result) in finished {
            if !self.order.contains(&done_id) {
                continue;
            }
            let shown = match result {
                Ok(img) => Shown::Ready(ctx.load_texture(
                    format!("file-preview-{done_id}"),
                    img,
                    egui::TextureOptions::LINEAR,
                )),
                Err(p) => Shown::Missing(p),
            };
            self.shown.insert(done_id, shown);
        }
        self.shown.get(&id)
    }

    /// Read the preview of item `id` on this thread, for a `--screenshot` run's hooks, which run
    /// before there is a frame.
    pub fn request_now(&mut self, id: u64, path: &str) {
        self.keep(id);
        self.done.lock_or_recover().push((id, load(path)));
    }

    /// Mark item `id` as loading, the newest, letting the oldest go past [`KEPT`].
    fn keep(&mut self, id: u64) {
        self.order.retain(|&o| o != id);
        self.order.push(id);
        while self.order.len() > KEPT {
            let old = self.order.remove(0);
            self.shown.remove(&old);
        }
        self.shown.insert(id, Shown::Loading);
    }
}

/// Read and decode the file at `path`.
pub fn load(path: &str) -> Result<egui::ColorImage, Problem> {
    match files::kind(path) {
        FileKind::Picture => load_picture(path),
        FileKind::Pdf => load_pdf(path),
        _ => Err(Problem::Unsupported),
    }
}

/// A picture file: PNG, JPEG, GIF, WebP or BMP. Other picture formats are [`Problem::Unsupported`].
fn load_picture(path: &str) -> Result<egui::ColorImage, Problem> {
    let size = std::fs::metadata(path).map_err(|_| Problem::Gone)?.len();
    if size > MAX_BYTES {
        return Err(Problem::TooBig);
    }
    let bytes = std::fs::read(path).map_err(|_| Problem::Gone)?;
    decode(&bytes)
}

/// The first page of a PDF, drawn by the system at most [`MAX_SIDE`] across.
fn load_pdf(path: &str) -> Result<egui::ColorImage, Problem> {
    // A file that is gone says so first, on every system.
    let size = std::fs::metadata(path).map_err(|_| Problem::Gone)?.len();
    if !PDF_PREVIEWS {
        return Err(Problem::Unsupported);
    }
    if size > MAX_BYTES {
        return Err(Problem::TooBig);
    }
    let png =
        crate::platform::pdf_first_page_png(path, MAX_SIDE).map_err(|_| Problem::PdfUnreadable)?;
    let mut page = decode_rgba(&png).map_err(|_| Problem::PdfUnreadable)?;
    on_white(&mut page);
    Ok(color_image(&page))
}

/// A PDF page has no background of its own: put it on white paper, as a PDF viewer does.
fn on_white(img: &mut image::RgbaImage) {
    for px in img.pixels_mut() {
        let a = u16::from(px[3]);
        for c in &mut px.0[..3] {
            *c = u8::try_from((u16::from(*c) * a + 255 * (255 - a)) / 255).unwrap_or(255);
        }
        px[3] = 255;
    }
}

/// Can this computer draw a PDF's first page? macOS and Windows have a renderer of their own;
/// Linux has none this project may ship (poppler is GPL).
pub const PDF_PREVIEWS: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// Decode a picture from its bytes, at most [`MAX_SIDE`] across.
pub fn decode(bytes: &[u8]) -> Result<egui::ColorImage, Problem> {
    decode_rgba(bytes).map(|img| color_image(&img))
}

/// What egui draws from a decoded picture.
fn color_image(img: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

/// [`decode`] up to the pixels.
fn decode_rgba(bytes: &[u8]) -> Result<image::RgbaImage, Problem> {
    let format = image::guess_format(bytes).map_err(|_| Problem::Unsupported)?;
    if !matches!(
        format,
        image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::Gif
            | image::ImageFormat::WebP
            | image::ImageFormat::Bmp
    ) {
        return Err(Problem::Unsupported);
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 4);
    reader.limits(limits);
    let (w, h) = reader.into_dimensions().map_err(|_| Problem::Unreadable)?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(Problem::TooBig);
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 4);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|_| Problem::Unreadable)?
        .into_rgba8();
    let img = if img.width() > MAX_SIDE || img.height() > MAX_SIDE {
        let scale = f64::from(MAX_SIDE) / f64::from(img.width().max(img.height()));
        let to = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
        image::imageops::thumbnail(&img, to(img.width()), to(img.height()))
    } else {
        img
    };
    Ok(img)
}

/// A one-page PDF, `w` × `h` points, with a filled square, written with a correct cross-reference
/// table (no tool needed): for the tests and the `CLIPCRAFT_FILE_PREVIEW` screenshots.
pub fn sample_pdf(w: u32, h: u32) -> Vec<u8> {
    let content = format!("0 0 1 rg 10 10 {} {} re f", w / 2, h / 2);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R >>"),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests;
