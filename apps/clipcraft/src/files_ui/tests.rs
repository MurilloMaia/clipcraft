use super::*;
use eframe::egui::Modifiers;

/// Check says what is there, a folder as a folder, and what is not as gone: no error.
#[test]
fn look_finds_files_folders_and_the_missing() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let dir = crate::store::tests::test_dir("files-look");
    let file = dir.join("a.txt");
    std::fs::write(&file, b"12345").unwrap();
    match look(file.to_str().unwrap()) {
        Found::There {
            folder,
            size,
            modified,
        } => {
            assert!(!folder && size == 5 && modified.is_some());
        }
        Found::Gone => panic!("the file is there"),
    }
    assert!(matches!(
        look(dir.to_str().unwrap()),
        Found::There { folder: true, .. }
    ));
    let gone = dir.join("nothing here");
    assert_eq!(look(gone.to_str().unwrap()), Found::Gone);
    assert_eq!(found_text(&Found::Gone), "No longer there");
    assert!(found_text(&look(file.to_str().unwrap())).starts_with("5 B"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn pressed(key: egui::Key, mods: Modifiers) -> Option<FileAction> {
    let ctx = egui::Context::default();
    let mut out = None;
    let mut shown = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: mods,
            }],
            ..Default::default()
        },
        |ui| out = take_files_key(ui.ctx()),
    );
    shown.textures_delta.clear();
    out
}

/// ⇧⌘C copies the path and ⌘R reveals.
#[test]
fn the_file_keys() {
    let cmd = Modifiers::COMMAND;
    assert_eq!(
        pressed(egui::Key::C, cmd | Modifiers::SHIFT),
        Some(FileAction::CopyPath)
    );
    assert_eq!(pressed(egui::Key::R, cmd), Some(FileAction::Reveal));
    assert_eq!(pressed(egui::Key::C, cmd), None, "⌘C is the system's copy");
    assert_eq!(pressed(egui::Key::C, Modifiers::NONE), None);
}

/// Show preview (#461): ⌘Y on macOS, where it is Quick Look in the Finder; Ctrl+Shift+P
/// elsewhere, where Ctrl+Y is redo.
#[test]
fn the_preview_key() {
    #[cfg(target_os = "macos")]
    assert_eq!(
        pressed(egui::Key::Y, Modifiers::COMMAND),
        Some(FileAction::Preview)
    );
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            pressed(egui::Key::P, Modifiers::CTRL | Modifiers::SHIFT),
            Some(FileAction::Preview)
        );
        assert_eq!(pressed(egui::Key::Y, Modifiers::CTRL), None);
    }
}

/// Every kind of file has an icon and a title; a copy of mixed kinds shows the file icon.
#[test]
fn every_kind_has_an_icon_and_a_title() {
    use clipcraft_model::files::FileKind::*;
    for k in [
        Picture,
        Pdf,
        Document,
        Spreadsheet,
        Presentation,
        Archive,
        Audio,
        Video,
        App,
        Other,
    ] {
        assert!(!kind_title(k).is_empty(), "{k:?}");
        let _ = kind_icon(k);
    }
    let mixed = vec!["/a/x.png".to_string(), "/a/y.pdf".to_string()];
    assert_eq!(paths_icon(&mixed), Icon::File);
    assert_eq!(paths_icon(&["/a/x.png".to_string()]), Icon::Image);
}

/// Nothing is read until the person asks: Show preview and Check read the first picture, and a
/// copy with no picture says so without reading anything.
#[test]
fn a_preview_is_read_only_when_asked() {
    use crate::file_preview::Shown;
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    let dir = crate::store::tests::test_dir("files-preview");
    let pic = dir.join("p.png");
    image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]))
        .save(&pic)
        .unwrap();
    let (with_pic, without) = {
        let mut s = app.store.lock_or_recover();
        s.add_files(vec![pic.to_string_lossy().into_owned()]);
        let with_pic = s.clips[0].id;
        s.add_files(vec!["/a/notes.txt".to_string()]);
        (with_pic, s.clips[0].id)
    };
    assert!(app.history.file_previews.get(&ctx, with_pic).is_none());
    app.use_files(&ctx, with_pic, FileAction::Preview);
    let mut ready = false;
    for _ in 0..500 {
        if matches!(
            app.history.file_previews.get(&ctx, with_pic),
            Some(Shown::Ready(_))
        ) {
            ready = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(ready, "Show preview reads the picture");
    app.use_files(&ctx, without, FileAction::Preview);
    assert!(app.history.file_previews.get(&ctx, without).is_none());
    app.use_files(&ctx, without, FileAction::Check);
    assert!(app.history.file_previews.get(&ctx, without).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
