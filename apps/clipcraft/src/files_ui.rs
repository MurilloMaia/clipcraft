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
use clipcraft_model::files::FileKind;
use eframe::egui::{self, RichText, Ui, vec2};

/// What can be done with an item that is a list of copied files. None of them is the default
/// action: Enter pastes the files.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileAction {
    /// Copy the path as text (one to a line for several files).
    CopyPath,
    /// Show it in the file manager: the first of the files that is still there.
    Reveal,
    /// Ask the system whether each one is still there, with its size and date, and show the
    /// preview of the first picture or PDF (#461).
    Check,
    /// Read the first picture or PDF and show it (#461).
    Preview,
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

/// The icon of a kind of file (#461), from the set the app already draws.
pub fn kind_icon(kind: FileKind) -> Icon {
    match kind {
        FileKind::Picture => Icon::Image,
        FileKind::App => Icon::App,
        FileKind::Audio | FileKind::Video => Icon::Play,
        FileKind::Archive => Icon::Stack,
        FileKind::Pdf
        | FileKind::Document
        | FileKind::Spreadsheet
        | FileKind::Presentation
        | FileKind::Other => Icon::File,
    }
}

/// The tile of a Files item's row (#461): the kind's icon when every file is the same kind, else
/// the file icon. Nothing is asked of the system.
pub fn paths_icon(paths: &[String]) -> Icon {
    clipcraft_model::files::common_kind(paths).map_or(Icon::File, kind_icon)
}

/// The detail's title for a kind of file, translated.
pub fn kind_title(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Picture => crate::i18n::t("Picture"),
        FileKind::Pdf => crate::i18n::t("PDF"),
        FileKind::Document => crate::i18n::t("Document"),
        FileKind::Spreadsheet => crate::i18n::t("Spreadsheet"),
        FileKind::Presentation => crate::i18n::t("Presentation"),
        FileKind::Archive => crate::i18n::t("Archive"),
        FileKind::Audio => crate::i18n::t("Audio"),
        FileKind::Video => crate::i18n::t("Video"),
        FileKind::App => crate::i18n::t("App"),
        FileKind::Other => crate::i18n::t("File"),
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
        } else if crate::keymap::take_in(i, "files.preview", false) {
            Some(FileAction::Preview)
        } else {
            None
        }
    })
}

/// The actions of a Files item, in one wrapping row under the action row: Reveal (⌘R), Copy path
/// (⇧⌘C), Check files, and Show preview (⌘Y) when one of them is a picture or a PDF. Nothing is asked of
/// the system to draw them.
pub fn file_actions(ui: &mut Ui, preview: bool) -> Option<FileAction> {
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
        if preview
            && widgets::button_icon(ui, Kind::Secondary, Some(Icon::Eye), "Show preview")
                .hint_action("files.preview")
                .on_hover_text(t(
                    "Read the file and show it here. It stays on this computer and is not saved.",
                ))
                .clicked()
        {
            act = Some(FileAction::Preview);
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
                if let Some(p) = crate::file_preview::previewable(&paths) {
                    let now = crate::hooks::active();
                    self.history.file_previews.request(ctx, id, p, now);
                }
            }
            FileAction::Preview => match crate::file_preview::previewable(&paths) {
                Some(p) => {
                    let now = crate::hooks::active();
                    self.history.file_previews.request(ctx, id, p, now);
                }
                None => self
                    .toasts
                    .info(ctx, t("None of these files can be previewed")),
            },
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
mod tests;
