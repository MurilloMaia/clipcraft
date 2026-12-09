//! Copied files in the History (#221): the actions on them (Copy path, Reveal, Check), the list
//! of their paths in the detail panel, and the one moment they are looked at.
//!
//! A Files item holds paths and nothing else (`clipcraft_model::files`). Nothing here reads a
//! file: the system is asked about a path only when the person acts. Reveal (`platform::reveal`,
//! #226) shows it in the file manager, Check asks whether each path is still there, and using
//! the item (Enter) asks the same, once, to decide what goes on the clipboard
//! (`ShelfApp::set_clipboard_files`).

use crate::app::ShelfApp;
use crate::detail::{GAP, content_box};
use crate::icons::Icon;
use crate::store::ClipData;
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight};
use crate::widgets::{self, Kind};
use eframe::egui::{self, RichText, Ui, vec2};

/// What can be done with an item that is a list of copied files. None of them is the default
/// action: Enter pastes the files.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileAction {
    /// Copy the path as text (one to a line for several files).
    CopyPath,
    /// Show it in the file manager: the first of the files that is still there.
    Reveal,
    /// Ask the system whether each one is still there, with its size and date.
    Check,
}

/// What the system said of one path when the person asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Nothing is there (or it can't be looked at).
    Gone,
    /// A file or a folder.
    There {
        folder: bool,
        /// Bytes (a folder has none shown).
        size: u64,
        /// When it last changed (Unix seconds), if the system says.
        modified: Option<u64>,
    },
}

/// Ask the system about `path`. A link is followed: one that leads nowhere is gone. This is the
/// only place a path of a Files item is looked at, and only for "Check".
pub fn look(path: &str) -> Found {
    match std::fs::metadata(path) {
        Ok(m) => Found::There {
            folder: m.is_dir(),
            size: m.len(),
            modified: m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
        },
        Err(_) => Found::Gone,
    }
}

/// What the detail says under a path after Check: "No longer there", or the size and the date.
pub fn found_text(f: &Found) -> String {
    let t = crate::i18n::t;
    match f {
        Found::Gone => t("No longer there").to_string(),
        Found::There {
            folder,
            size,
            modified,
        } => {
            let mut parts = vec![if *folder {
                t("Folder").to_string()
            } else {
                crate::about_ui::human_size(*size)
            }];
            if let Some(m) = modified {
                parts.push(crate::i18n::tf(
                    "Changed {}",
                    &[&crate::store::shown_date(*m)],
                ));
            }
            parts.join(" · ")
        }
    }
}

/// Which file key was pressed (consumed if so), #221: ⇧⌘C copies the path, ⌘R reveals the file.
/// Whether the selected item is a Files item is for the caller (`ShelfApp::use_files`). Taken
/// after the colour keys, whose ⇧⌘R would otherwise also read as ⌘R.
pub fn take_files_key(ctx: &egui::Context) -> Option<FileAction> {
    ctx.input_mut(|i| {
        if crate::keymap::take_in(i, "files.copy_path", false) {
            Some(FileAction::CopyPath)
        } else if crate::keymap::take_in(i, "files.reveal", false) {
            Some(FileAction::Reveal)
        } else {
            None
        }
    })
}

/// The actions of a Files item, in one wrapping row under the action row: Reveal (⌘R), Copy path
/// (⇧⌘C), Check files. Nothing is asked of the system to draw them.
pub fn file_actions(ui: &mut Ui) -> Option<FileAction> {
    let t = crate::i18n::t;
    let mut act = None;
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        if widgets::button_icon(ui, Kind::Secondary, Some(Icon::Folder), "Reveal")
            .hint_action("files.reveal")
            .on_hover_text(t(
                "Show it in the file manager (the first file that is still there)",
            ))
            .clicked()
        {
            act = Some(FileAction::Reveal);
        }
        if widgets::button_icon(ui, Kind::Secondary, Some(Icon::Copy), "Copy path")
            .hint_action("files.copy_path")
            .on_hover_text(t("Copy the path as text, one to a line for several files"))
            .clicked()
        {
            act = Some(FileAction::CopyPath);
        }
        if widgets::button_icon(ui, Kind::Secondary, Some(Icon::Check), "Check files")
            .on_hover_text(t(
                "Ask the system which of these files are still there, with their size and date",
            ))
            .clicked()
        {
            act = Some(FileAction::Check);
        }
    });
    crate::tour_ui::register_rect(ui, crate::tour_ui::Anchor::DetailFiles, row.response.rect);
    act
}

/// How many paths the detail draws; the rest are still pasted, and the line below says so.
const SHOWN: usize = 300;

/// The paths in a box, each with what Check found (when it was pressed), scrolling within
/// `max_h`.
pub fn files_list(ui: &mut Ui, paths: &[String], checked: Option<&[Found]>, max_h: f32) {
    let pal = th::pal(ui.ctx());
    let body = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
    let small = th::font_at(ui.ctx(), Step::Label, Weight::Regular);
    content_box(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("detail-content")
            .max_height(max_h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for (i, p) in paths.iter().take(SHOWN).enumerate() {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(p).font(body.clone()).color(pal.text_primary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        if let Some(f) = checked.and_then(|c| c.get(i)) {
                            let color = match f {
                                Found::Gone => pal.danger,
                                Found::There { .. } => pal.text_secondary,
                            };
                            ui.add(egui::Label::new(
                                RichText::new(found_text(f))
                                    .font(small.clone())
                                    .color(color),
                            ));
                        }
                    });
                }
                if paths.len() > SHOWN {
                    ui.add(egui::Label::new(
                        RichText::new(crate::i18n::tf(
                            "and {} more, all of them pasted too",
                            &[&(paths.len() - SHOWN)],
                        ))
                        .font(small.clone())
                        .color(pal.text_secondary),
                    ));
                }
            });
    });
}

impl ShelfApp {
    /// The actions on a Files item (#221). Nothing for an item that is not one. Never in
    /// practice mode, which opens nothing and copies nothing.
    pub(crate) fn use_files(&mut self, ctx: &egui::Context, id: u64, act: FileAction) {
        if self.practising() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Practice: nothing was opened or copied"),
            );
            return;
        }
        let paths: Vec<String> = {
            let s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id) else {
                return;
            };
            match &c.data {
                ClipData::Files { paths } => paths.clone(),
                _ => return,
            }
        };
        let t = crate::i18n::t;
        match act {
            FileAction::CopyPath => {
                self.copy_smart(ctx, &clipcraft_model::files::as_text(&paths));
            }
            FileAction::Check => {
                let found: Vec<Found> = paths.iter().map(|p| look(p)).collect();
                self.history.files_checked.insert(id, found);
            }
            FileAction::Reveal => {
                let mut shown = false;
                let mut failed = false;
                for p in &paths {
                    match crate::platform::reveal(std::path::Path::new(p)) {
                        crate::platform::Reveal::Shown => {
                            shown = true;
                            break;
                        }
                        crate::platform::Reveal::Missing => {}
                        crate::platform::Reveal::Failed => {
                            failed = true;
                            break;
                        }
                    }
                }
                if failed {
                    self.toasts
                        .error(ctx, t("Couldn't show it in the file manager"), None);
                } else if !shown {
                    self.toasts.info(ctx, t("These files are no longer there"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
}
