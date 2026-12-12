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
