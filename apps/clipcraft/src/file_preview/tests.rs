use super::*;

/// A fresh folder for this test's files, under the crate's target (never the real data folder).
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("file-preview-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn encoded(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .to_rgb8()
        .write_to(&mut out, format)
        .unwrap();
    out.into_inner()
}

#[test]
fn a_small_picture_keeps_its_size() {
    for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
        let img = decode(&encoded(40, 30, format)).unwrap();
        assert_eq!(img.resolution(), [40, 30], "{format:?}");
    }
}

#[test]
fn a_large_picture_is_made_smaller_and_keeps_its_shape() {
    let img = decode(&encoded(MAX_SIDE * 2, MAX_SIDE, image::ImageFormat::Png)).unwrap();
    assert_eq!(img.resolution()[0], MAX_SIDE as usize);
    assert!(img.resolution()[1].abs_diff(MAX_SIDE as usize / 2) <= 1);
}

#[test]
fn what_is_not_a_picture_this_computer_reads_says_why() {
    assert_eq!(
        decode(b"<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap_err(),
        Problem::Unsupported
    );
    assert_eq!(decode(b"").unwrap_err(), Problem::Unsupported);
    // A PNG cut short.
    let png = encoded(64, 64, image::ImageFormat::Png);
    assert_eq!(
        decode(&png[..png.len() / 3]).unwrap_err(),
        Problem::Unreadable
    );
}

#[test]
fn a_file_is_read_only_by_its_path_and_its_kind() {
    let dir = temp_dir("load");
    let pic = dir.join("shot.png");
    std::fs::write(&pic, encoded(8, 8, image::ImageFormat::Png)).unwrap();
    assert_eq!(load(pic.to_str().unwrap()).unwrap().resolution(), [8, 8]);
    // Gone, not a picture, and too big (a sparse file: nothing is written).
    assert_eq!(
        load(dir.join("gone.png").to_str().unwrap()).unwrap_err(),
        Problem::Gone
    );
    let doc = dir.join("notes.docx");
    std::fs::write(&doc, b"x").unwrap();
    assert_eq!(
        load(doc.to_str().unwrap()).unwrap_err(),
        Problem::Unsupported
    );
    let big = dir.join("huge.png");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(MAX_BYTES + 1)
        .unwrap();
    assert_eq!(load(big.to_str().unwrap()).unwrap_err(), Problem::TooBig);
    // A picture's name on something that isn't one.
    let fake = dir.join("fake.jpg");
    std::fs::write(&fake, b"plain text, not a picture").unwrap();
    assert_eq!(
        load(fake.to_str().unwrap()).unwrap_err(),
        Problem::Unsupported
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_first_picture_of_a_copy_is_the_one_previewed() {
    let paths = vec![
        "/a/notes.txt".to_string(),
        "/a/IMG_1.JPG".to_string(),
        "/a/b.png".to_string(),
    ];
    assert_eq!(previewable(&paths), Some("/a/IMG_1.JPG"));
    assert_eq!(previewable(&["/a/notes.txt".to_string()]), None);
}

#[test]
fn a_preview_asked_for_is_loading_then_ready_and_is_asked_once() {
    let dir = temp_dir("previews");
    let pic = dir.join("p.png");
    std::fs::write(&pic, encoded(4, 4, image::ImageFormat::Png)).unwrap();
    let ctx = egui::Context::default();
    let mut previews = Previews::default();
    assert!(previews.get(&ctx, 1).is_none(), "nothing until asked");
    previews.request(&ctx, 1, pic.to_str().unwrap(), true);
    assert!(matches!(previews.get(&ctx, 1), Some(Shown::Ready(_))));
    // Asking again does not read it again, and a missing one says so.
    std::fs::remove_file(&pic).unwrap();
    previews.request(&ctx, 1, pic.to_str().unwrap(), true);
    assert!(matches!(previews.get(&ctx, 1), Some(Shown::Ready(_))));
    previews.request(&ctx, 2, pic.to_str().unwrap(), true);
    assert!(matches!(
        previews.get(&ctx, 2),
        Some(Shown::Missing(Problem::Gone))
    ));
    // Only the newest few are kept.
    for id in 10..10 + KEPT as u64 {
        previews.request(&ctx, id, pic.to_str().unwrap(), true);
    }
    assert!(previews.get(&ctx, 1).is_none(), "the oldest went");
    assert!(previews.get(&ctx, 10 + KEPT as u64 - 1).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_preview_read_on_its_thread_arrives() {
    let dir = temp_dir("thread");
    let pic = dir.join("p.png");
    std::fs::write(&pic, encoded(4, 4, image::ImageFormat::Png)).unwrap();
    let ctx = egui::Context::default();
    let mut previews = Previews::default();
    previews.request(&ctx, 7, pic.to_str().unwrap(), false);
    let mut ready = false;
    for _ in 0..500 {
        if matches!(previews.get(&ctx, 7), Some(Shown::Ready(_))) {
            ready = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(ready, "the thread delivers the preview");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first page of a PDF is drawn by the system where there is one, keeping the page's shape;
/// a damaged one says so; Linux says it has no PDF preview.
#[test]
fn a_pdf_shows_its_first_page_where_the_system_can_draw_it() {
    let dir = temp_dir("pdf");
    let pdf = dir.join("Report.pdf");
    std::fs::write(&pdf, sample_pdf(400, 600)).unwrap();
    let broken = dir.join("broken.pdf");
    std::fs::write(&broken, b"%PDF-1.4 not really").unwrap();
    if PDF_PREVIEWS {
        // The system's own answer first, so a failure says what the renderer said.
        if let Err(e) = crate::platform::pdf_first_page_png(pdf.to_str().unwrap(), MAX_SIDE) {
            panic!("the system didn't draw the page: {e}");
        }
    } else {
        assert_eq!(
            crate::platform::pdf_first_page_png(pdf.to_str().unwrap(), MAX_SIDE),
            Err(crate::platform::PdfError::Unavailable)
        );
    }
    let got = load(pdf.to_str().unwrap());
    if PDF_PREVIEWS {
        let img = got.unwrap();
        let [w, h] = img.resolution();
        assert_eq!(h, MAX_SIDE as usize, "the longer side is drawn at the most");
        assert!(
            w * 3 < h * 2 + 3 && w * 3 + 3 > h * 2,
            "a 2:3 page stays 2:3: {w}×{h}"
        );
        // On white paper: a corner the drawing leaves empty is white, not transparent.
        assert_eq!(img.pixels()[0], egui::Color32::WHITE);
        assert_eq!(
            load(broken.to_str().unwrap()).unwrap_err(),
            Problem::PdfUnreadable
        );
    } else {
        assert_eq!(got.unwrap_err(), Problem::Unsupported);
    }
    assert_eq!(
        load(dir.join("gone.pdf").to_str().unwrap()).unwrap_err(),
        Problem::Gone
    );
    let _ = std::fs::remove_dir_all(&dir);
}
