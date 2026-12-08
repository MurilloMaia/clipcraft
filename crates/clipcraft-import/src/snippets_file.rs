//! Reading a snippets file: ClipCraft's own JSON export, the snippets of a ClipCraft backup, or
//! Clipy's XML export (Edit Snippets → Export: folders → snippets with title and content). Pure
//! functions of the file's text (and, for `read_snippets_file`, of one file read whole, up to a
//! limit): whatever the file holds, nothing here panics, and nothing is added to the store: that
//! is the app's `merge_folders`, which applies the same rules as everything else.

use clipcraft_model::{Folder, Snippet};
use std::path::Path;

/// The key a picture snippet's PNG is kept under in an export (base64), next to its `image`
/// size. Files without it (made before #120) still import; their pictures just stay behind.
pub const PNG_KEY: &str = "png_base64";

/// A snippets file as read: its folders, and the pictures that came with their picture snippets.
#[derive(Debug, Default)]
pub struct SnippetsFile {
    pub folders: Vec<Folder>,
    /// PNG bytes by the snippet's id in `folders`. Snippet ids are numbered from 1 as the file is
    /// read (they are file-local: `merge_folders` gives every snippet a fresh one).
    pub pictures: std::collections::HashMap<u64, Vec<u8>>,
}

impl From<Vec<Folder>> for SnippetsFile {
    fn from(folders: Vec<Folder>) -> Self {
        Self {
            folders,
            pictures: Default::default(),
        }
    }
}

/// Why a snippets file couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file couldn't be read (the system's words).
    #[error(transparent)]
    Read(#[from] std::io::Error),
    /// It looks like JSON but isn't valid, or isn't ClipCraft's (the parser's words).
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Read, but there was nothing to import in it.
    #[error(
        "{}",
        clipcraft_i18n::t("No folders or snippets were found in that file.")
    )]
    Empty,
    /// Larger than `MAX_IMPORT_BYTES` (its size in bytes).
    #[error("{}", too_large_text(*.0))]
    TooLarge(u64),
    /// Its pictures together have more than `MAX_IMPORT_PIXELS`.
    #[error("{}", too_many_pixels_text())]
    TooManyPixels,
    /// Not a file of the kind this source reads (its name).
    #[error("{}", clipcraft_i18n::tf("That doesn't look like a {} file.", &[.0]))]
    NotFormat(&'static str),
    /// Read, but nothing in it could be imported.
    #[error("{}", clipcraft_i18n::t("Nothing to import was found in that file."))]
    Nothing,
}

/// The largest file an import reads: 256 MB. A backup holds history as text only (no
/// pictures), plus the picture snippets as PNG: 10,000 history items of 1 KB each and 50
/// screenshot snippets of about 3 MB come to roughly 220 MB. The whole file is read and parsed
/// in memory, so without a limit any file picked would be read whole.
pub const MAX_IMPORT_BYTES: u64 = 256 * 1024 * 1024;

/// The most pixels all the pictures in one import may have together: 1 billion (each is kept
/// decoded, 4 bytes a pixel, so at most 4 GB). Set so it never refuses what fits in
/// `MAX_IMPORT_BYTES` as real pictures: screenshots compress to about 0.15 to 0.6 bytes a pixel,
/// so 256 MB of base64 PNG (192 MB of PNG) holds roughly 300 million to 1.3 billion pixels,
/// about 65 5K-screen screenshots of 14.7 million pixels at the dense end. A PNG of a plain
/// picture is tiny, so a small file with many of them could otherwise ask for tens of
/// gigabytes. Each picture is still limited to `MAX_PICTURE_PIXELS`.
pub const MAX_IMPORT_PIXELS: u64 = 1_000_000_000;

const MB: u64 = 1024 * 1024;

fn too_large_text(size: u64) -> String {
    clipcraft_i18n::tf(
        "That file is too large to import ({} MB; the most is {} MB).",
        &[&size.div_ceil(MB), &(MAX_IMPORT_BYTES / MB)],
    )
}

fn too_many_pixels_text() -> String {
    clipcraft_i18n::tf(
        "The pictures in that file are too large to import together (the most is {} million pixels in all).",
        &[&(MAX_IMPORT_PIXELS / 1_000_000)],
    )
}

/// Folders from ClipCraft's JSON: an export (a list of folders) or the `snippets` of a backup.
/// Each snippet gets a file-local id, and the picture it carries goes to `pictures`.
pub fn folders_from_json(list: Vec<serde_json::Value>) -> Result<SnippetsFile, ImportError> {
    use base64::Engine;
    let mut out = SnippetsFile::default();
    let mut next = 1;
    let mut pixels: u64 = 0;
    for mut fv in list {
        let mut pictures = Vec::new();
        if let Some(snips) = fv.get_mut("snippets").and_then(|x| x.as_array_mut()) {
            for sv in snips.iter_mut() {
                let png = sv.as_object_mut().and_then(|o| o.remove(PNG_KEY));
                pictures.push(png.and_then(|p| {
                    p.as_str().and_then(|b| {
                        base64::engine::general_purpose::STANDARD
                            .decode(b.trim())
                            .ok()
                    })
                }));
            }
        }
        let mut f: Folder = serde_json::from_value(fv)?;
        for (sn, png) in f.snippets.iter_mut().zip(pictures) {
            sn.id = next;
            next += 1;
            if let Some(png) = png {
                // Only a picture snippet's picture is decoded (`save_picture`), and only one
                // within `MAX_PICTURE_PIXELS`: those count towards the limit for the import.
                if sn.image.is_some()
                    && let Some(px) = png_pixels(&png).filter(|px| *px <= MAX_PICTURE_PIXELS)
                {
                    pixels += px;
                    if pixels > MAX_IMPORT_PIXELS {
                        return Err(ImportError::TooManyPixels);
                    }
                }
                out.pictures.insert(sn.id, png);
            }
        }
        out.folders.push(f);
    }
    // A tree that doesn't hold together (a parent that isn't there, one level too many) is
    // put right, never dropped.
    clipcraft_snippets::folder_tree::repair(&mut out.folders);
    Ok(out)
}

/// Read a snippets file: ClipCraft's own JSON export, the snippets of a ClipCraft backup (and
/// nothing else from it: no history, settings or secrets), or Clipy's XML export (folders →
/// snippets with title and content).
/// A file larger than `MAX_IMPORT_BYTES` is refused before it is read.
pub fn read_snippets_file(path: &Path) -> Result<SnippetsFile, ImportError> {
    parse_snippets(&read_capped(path, MAX_IMPORT_BYTES)?)
}

/// The text of the file at `path`, if it is no larger than `max` bytes.
pub fn read_capped(path: &Path, max: u64) -> Result<String, ImportError> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > max {
        return Err(ImportError::TooLarge(size));
    }
    // Read no more than the limit even if the file grows meanwhile.
    let mut text = String::new();
    file.take(max + 1).read_to_string(&mut text)?;
    if text.len() as u64 > max {
        return Err(ImportError::TooLarge(text.len() as u64));
    }
    Ok(text)
}

/// The text of a snippets file, read as [`read_snippets_file`] does (no file system: the
/// fuzz targets in `fuzz/` call this directly).
pub fn parse_snippets(text: &str) -> Result<SnippetsFile, ImportError> {
    let start = text.trim_start();
    if start.starts_with('[') {
        let list: Vec<serde_json::Value> = serde_json::from_str(text)?;
        return folders_from_json(list);
    }
    if start.starts_with('{') {
        let mut v: serde_json::Value = serde_json::from_str(text)?;
        return match v.get_mut("snippets").map(serde_json::Value::take) {
            Some(serde_json::Value::Array(list)) => folders_from_json(list),
            _ => Err(ImportError::Empty),
        };
    }
    let mut folders = Vec::new();
    for f in blocks(text, "folder") {
        // The folder's own title comes before its <snippets> list.
        let head = f.split("<snippets>").next().unwrap_or(f);
        let name = first(head, "title").unwrap_or_else(|| "Imported".into());
        let snippets = blocks(f, "snippet")
            .into_iter()
            .map(|sn| Snippet {
                id: 0,
                title: first(sn, "title").unwrap_or_else(|| "Snippet".into()),
                content: first(sn, "content").unwrap_or_default(),
                ..Default::default()
            })
            .collect();
        folders.push(Folder {
            id: 0,
            name,
            enabled: true,
            snippets,
            ..Default::default()
        });
    }
    if folders.is_empty() {
        Err(ImportError::Empty)
    } else {
        Ok(folders.into())
    }
}

fn unescape(s: &str) -> String {
    let s = s.trim();
    let s = s
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(s);
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#10;", "\n")
        .replace("&#13;", "\r")
        .replace("&amp;", "&")
}

/// The text of the first `<tag>…</tag>` in `s`.
fn first(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = s.find(&open)? + open.len();
    let b = s[a..].find(&close)? + a;
    Some(unescape(&s[a..b]))
}

/// Every `<tag>…</tag>` block in `s`.
fn blocks<'a>(s: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = s[from..].find(&open) {
        let a = from + i + open.len();
        let Some(j) = s[a..].find(&close) else { break };
        out.push(&s[a..a + j]);
        from = a + j + close.len();
    }
    out
}

/// The most pixels an imported picture may have (an 8K screen has 33 million). A PNG compresses
/// a plain picture to almost nothing, so without this a small file could ask for gigabytes.
pub const MAX_PICTURE_PIXELS: u64 = 50_000_000;

/// An imported PNG as RGBA, if it is one and not larger than `MAX_PICTURE_PIXELS`. The size is
/// read from the header first, so an oversized picture is never decoded.
pub fn decode_picture(png: &[u8]) -> Option<image::RgbaImage> {
    if png_pixels(png)? > MAX_PICTURE_PIXELS {
        return None;
    }
    Some(png_reader(png).decode().ok()?.to_rgba8())
}

fn png_reader(png: &[u8]) -> image::ImageReader<std::io::Cursor<&[u8]>> {
    image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png)
}

/// How many pixels a PNG has, read from its header only (None: not a readable PNG).
fn png_pixels(png: &[u8]) -> Option<u64> {
    let (w, h) = png_reader(png).into_dimensions().ok()?;
    Some(u64::from(w) * u64::from(h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Security review: an import file larger than the limit is refused before it is read.
    #[test]
    fn an_oversized_import_file_is_refused() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("import-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("big.json");
        std::fs::write(&p, format!("[{}]", " ".repeat(100))).unwrap();
        assert!(matches!(
            read_capped(&p, 50),
            Err(ImportError::TooLarge(102))
        ));
        assert_eq!(read_capped(&p, 102).unwrap().len(), 102);
        clipcraft_i18n::set_language(clipcraft_i18n::Language::English);
        assert_eq!(
            ImportError::TooLarge(300 * 1024 * 1024).to_string(),
            "That file is too large to import (300 MB; the most is 256 MB)."
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A PNG that is only a header claiming `w`×`h` pixels (enough for the size check).
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        fn crc(bytes: &[u8]) -> u32 {
            let mut c = 0xFFFF_FFFFu32;
            for b in bytes {
                c ^= u32::from(*b);
                for _ in 0..8 {
                    c = if c & 1 == 1 {
                        0xEDB8_8320 ^ (c >> 1)
                    } else {
                        c >> 1
                    };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let mut body = kind.to_vec();
            body.extend(data);
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = w.to_be_bytes().to_vec();
        ihdr.extend(h.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &[0x78, 0x9c]);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    /// Security review: many pictures that are each within the limit, but together would ask
    /// for many gigabytes, make the import fail with a clear message (nothing is decoded).
    #[test]
    fn too_many_pixels_in_one_import_are_refused() {
        use base64::Engine;
        let side = 7000; // 49 million pixels: within MAX_PICTURE_PIXELS
        assert_eq!(png_pixels(&png_header(side, side)), Some(49_000_000));
        let file = |n: usize| {
            let png = base64::engine::general_purpose::STANDARD.encode(png_header(side, side));
            let snippets: Vec<serde_json::Value> = (0..n)
                .map(|i| {
                    serde_json::json!({"id": i, "title": format!("p{i}"), "content": "",
                        "image": [side, side], PNG_KEY: png})
                })
                .collect();
            serde_json::json!([{"id": 1, "name": "Big", "enabled": true, "snippets": snippets}])
                .to_string()
        };
        // 20 × 49 = 980 million: fits. 21 × 49 = 1,029 million: refused.
        assert_eq!(parse_snippets(&file(20)).unwrap().pictures.len(), 20);
        let err = parse_snippets(&file(21)).unwrap_err();
        assert!(matches!(err, ImportError::TooManyPixels));
        clipcraft_i18n::set_language(clipcraft_i18n::Language::English);
        assert_eq!(
            err.to_string(),
            "The pictures in that file are too large to import together (the most is 1000 \
             million pixels in all)."
        );
    }

    #[test]
    fn reads_clipy_snippet_export() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<folders>
  <folder>
    <title>python</title>
    <snippets>
      <snippet><title>main</title><content>if __name__ == "__main__":&#10;    main()</content></snippet>
      <snippet><title>a &amp; b</title><content>&lt;b&gt;</content></snippet>
    </snippets>
  </folder>
  <folder><title>personal-information</title><snippets></snippets></folder>
</folders>"#;
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("snippets.xml");
        std::fs::write(&p, xml).unwrap();
        let f = read_snippets_file(&p).unwrap().folders;
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].name, "python");
        assert_eq!(f[0].snippets.len(), 2);
        assert_eq!(
            f[0].snippets[0].content,
            "if __name__ == \"__main__\":\n    main()"
        );
        assert_eq!(f[0].snippets[1].title, "a & b");
        assert_eq!(f[1].name, "personal-information");
    }
}
