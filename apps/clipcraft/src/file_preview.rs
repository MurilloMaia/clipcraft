//! A preview of a copied file in the detail panel (#461): a picture, drawn like a copied image.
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
    /// A kind or a format this computer can't show (HEIC, SVG, a PDF for now).
    Unsupported,
    /// It says it is a picture but can't be read as one.
    Unreadable,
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

/// Decode a picture from its bytes, at most [`MAX_SIDE`] across.
pub fn decode(bytes: &[u8]) -> Result<egui::ColorImage, Problem> {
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
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

#[cfg(test)]
mod tests;
