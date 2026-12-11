//! Folders of the Snippets screen: the Folder pop-over (name, shortcut, move, export, delete),
//! making, renaming, folding and deleting a folder, and the "···" button that opens the pop-over.

use super::View;
use super::controls::{Answer, confirm_in_place, delete_button, hairline, wrapped_checkbox};
use super::transfer::export_file_name;
use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::shortcuts::RecKey;
use crate::store::Folder;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::toast::ToastKind;
use crate::widgets::{self as w, Kind, StatusKind, field_label, name_field};
use eframe::egui::{self, Align, Layout, RichText};

/// Is the Folder pop-over open?
fn popover_key() -> egui::Id {
    egui::Id::unique("folder-popover-open")
}

/// The folder name being typed in the pop-over, with the folder it is for: committed on Enter,
/// on focus loss and when the pop-over closes (as the header field did before), dropped on Esc.
pub(super) fn rename_key() -> egui::Id {
    egui::Id::unique("folder-rename")
}

pub(crate) fn popover_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(popover_key()))
        .unwrap_or(false)
}

pub(crate) fn set_popover_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(popover_key(), open));
}

/// The question asked before a folder is deleted.
fn delete_folder_question(empty: bool, sub_folders: bool) -> &'static str {
    match (empty, sub_folders) {
        (_, true) => {
            t("Delete this folder, its sub-folders and all their snippets? You can't undo this.")
        }
        (true, false) => t("Delete this folder? You can't undo this."),
        (false, false) => t("Delete this folder and its snippets? You can't undo this."),
    }
}

/// What the Folder pop-over asked for this frame.
#[derive(Default)]
pub(super) struct PopoverOut {
    pub(super) toast: Option<(ToastKind, String, Option<String>)>,
    pub(super) hotkeys_changed: bool,
    pub(super) deleted: bool,
    /// Close the pop-over (a sub-folder was made: the new one is in view).
    pub(super) close: bool,
}

impl ShelfApp {
    /// The "···" button of the list header (also in the narrow header).
    pub(super) fn more_button(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let on = popover_open(ui.ctx());
        crate::tour_ui::TourAnchor::tour_anchor(
            w::icon_button_with(ui, Icon::More, "Folder options", on, false),
            crate::tour_ui::Anchor::FolderMenu,
        )
    }

    /// Commit the folder name typed in the pop-over to the folder it was typed for (an empty
    /// name keeps the old one). With `cancel` (Esc), the typed name is dropped instead.
    pub(super) fn commit_folder_name(&mut self, ctx: &egui::Context, cancel: bool) {
        let Some((id, name)) = ctx.data_mut(|d| d.remove_temp::<(u64, String)>(rename_key()))
        else {
            return;
        };
        let name = name.trim().to_string();
        if !cancel && !name.is_empty() {
            self.rename_folder(id, &name);
        }
    }

    /// Give folder `id` the name `name`. A new name is the person's: a folder an AI tool made
    /// stops saying so (#360). The same name changes nothing.
    pub(crate) fn rename_folder(&mut self, id: u64, name: &str) {
        self.edit_folder(id, |f| {
            if f.name != name {
                f.origin = None;
                f.name = name.to_string();
            }
        });
    }

    /// A folder an AI tool made with the name of one you keep away from AI tools (#360): a tool
    /// that named that path got a new folder beside the kept one, as for any path that is not
    /// there. Shown to the person only; the tool's answer is the same either way. One notice per
    /// folder is read out; it stays until the folder is renamed (which clears its mark) or
    /// deleted.
    pub(super) fn kept_name_notice(&mut self, ui: &mut egui::Ui) {
        let found = {
            let s = self.store.lock_or_recover();
            crate::folder_tree::tool_folders_named_like_kept(&s.folders)
                .first()
                .and_then(|id| s.folders.iter().find(|f| f.id == *id))
                .map(|f| (f.id, f.name.clone()))
        };
        let Some((id, name)) = found else {
            return;
        };
        let text = tf(
            "A tool created the folder “{}”, which has the same name as a folder you keep away from AI tools.",
            &[&name],
        );
        let key = egui::Id::unique("kept-name-announced");
        let first = ui.data_mut(|d| {
            d.get_temp_mut_or_default::<std::collections::HashSet<u64>>(key)
                .insert(id)
        });
        if first {
            crate::widgets::announce(ui.ctx(), text.clone());
        }
        w::status(ui, StatusKind::Warning, &text);
        let mut act = None;
        ui.horizontal(|ui| {
            let r = w::name_control(
                w::button(ui, Kind::Secondary, "Rename"),
                Some(&tf("Rename {}", &[&name])),
            );
            if r.clicked() {
                act = Some(false);
            }
            let d = w::name_control(
                w::button(ui, Kind::Danger, "Delete"),
                Some(&tf("Delete {}", &[&name])),
            );
            if d.clicked() {
                act = Some(true);
            }
        });
        if act == Some(true) && self.take_back_tool_folder(ui.ctx(), id) {
            return;
        }
        if let Some(delete) = act {
            // The folder's own options open: its name field to rename, or (when something of the
            // person's is still in it) the question that deleting asks in place.
            self.snippets.all = false;
            self.snippets.sel_folder = Some(id);
            self.snippets.reveal_folder = true;
            self.snippets.confirm_delete_folder = delete.then_some(id);
            set_popover_open(ui.ctx(), true);
        }
        ui.add_space(8.0);
    }

    /// Delete in the notice about a tool folder (#360): what tools put there is taken back as the
    /// AI Undo takes it back, never anything of the person's, and Undo is offered (#368). True
    /// when the folder is gone.
    pub(crate) fn take_back_tool_folder(&mut self, ctx: &egui::Context, id: u64) -> bool {
        let (gone, change) = self.store.lock_or_recover().take_back_tool_folder(id);
        if gone && self.snippets.sel_folder == Some(id) {
            let s = self.store.lock_or_recover();
            self.snippets.sel_folder = s.default_folder_id();
            self.snippets.sel_snippet = None;
        }
        // What was taken can be brought back, as after an AI tool's own deletion (#368).
        if let Some(change) = change {
            self.offer_undo(ctx, crate::undo::Deleted::Ai(change));
        } else if gone {
            self.toasts
                .success(ctx, t("Removed what the AI tool added"));
        }
        gone
    }

    /// The Folder pop-over (`02-05`, `02-07`; spec §4.10, §6.2): anchored under `anchor`, 320
    /// wide. For a folder: its name, its shortcut, "Show in the menu-bar menu and the snippets
    /// pop-up", Import…, Export… and Delete folder (asks in place). For All snippets: the
    /// shortcut, Import… and Export…. It closes on Esc and on a click outside, except while its
    /// shortcut is being recorded or a menu inside it is open; the global shortcuts come back
    /// when it closes (`capture_recording` resumes them once the recorder is gone).
    pub(super) fn folder_popover(
        &mut self,
        ui: &mut egui::Ui,
        anchor: &egui::Response,
        view: View,
        folder: Option<&Folder>,
        general_hotkey: &str,
    ) -> PopoverOut {
        let ctx = ui.ctx().clone();
        let mut out = PopoverOut::default();
        let mut moved_parent: Option<(u64, Option<u64>)> = None;
        let mut new_sub: Option<u64> = None;
        let has_subs = folder.is_some_and(|f| {
            !crate::folder_tree::children(&self.store.lock_or_recover().folders, f.id).is_empty()
        });
        let mut open = popover_open(&ctx);
        if anchor.clicked() {
            open = !open;
        }
        if !open {
            self.commit_folder_name(&ctx, false);
            set_popover_open(&ctx, false);
            return out;
        }
        let rec_key = match view {
            View::Folder(id) => RecKey::Folder(id),
            View::All => RecKey::Action(HotAction::Snippets),
        };
        // A menu open inside the pop-over (the recorder's "By hand ▾") takes clicks and Esc
        // first; egui keeps one such menu at a time, so the pop-over is not one of them.
        let nested_before = egui::Popup::is_any_open(&ctx);
        // The click (or Esc) that stops a recording doesn't close the pop-over too.
        let recording_before = self.recorder.key == Some(rec_key);
        let asking_before = self.snippets.confirm_delete_folder.is_some();
        let pal = th::pal(&ctx);
        let popup_id = anchor.id.with("folder-popover");
        let shown = egui::Popup::from_response(anchor)
            .id(popup_id)
            .open(true)
            .width(tok::POPOVER_W)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .frame(w::popover_frame(&pal))
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .show(|ui| {
                ui.set_width(tok::POPOVER_W - 32.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let title = if folder.is_some() {
                    t("Folder")
                } else {
                    t("All snippets")
                };
                ui.label(
                    RichText::new(title)
                        .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
                        .color(pal.text_primary),
                );
                if folder.is_some_and(|f| f.loose) {
                    crate::detail::note(ui, t("Snippets that are in no folder."));
                }
                if let Some(f) = folder.filter(|f| !f.loose) {
                    field_label(ui, t("Folder name"));
                    let typed = ui
                        .data(|d| d.get_temp::<(u64, String)>(rename_key()))
                        .filter(|(id, _)| *id == f.id);
                    let mut name = typed.map_or_else(|| f.name.clone(), |(_, n)| n);
                    let r = ui.add(th::field(
                        egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY),
                    ));
                    name_field(&r, t("Folder name"));
                    if r.changed() {
                        ui.data_mut(|d| d.insert_temp(rename_key(), (f.id, name)));
                    }
                    if r.lost_focus() {
                        // Esc gives up the focus too: it cancels the rename.
                        let esc = ui.input(|i| crate::keymap::pressed_in(i, "dialog.cancel"));
                        self.commit_folder_name(ui.ctx(), esc);
                    }
                }
                if let Some(f) = folder.filter(|f| !f.loose) {
                    // Which folder this one is inside (one level of folders in folders).
                    let (choices, parent) = {
                        let s = self.store.lock_or_recover();
                        let choices: Vec<(u64, String)> =
                            crate::folder_tree::parent_choices(&s.folders, f.id)
                                .into_iter()
                                .map(|id| (id, s.folder_path(id)))
                                .collect();
                        (choices, f.parent)
                    };
                    if !choices.is_empty() || parent.is_some() {
                        field_label(ui, t("Inside folder"));
                        let mut target = parent;
                        let shown = parent
                            .and_then(|p| choices.iter().find(|(id, _)| *id == p))
                            .map_or_else(|| t("None (top level)").to_string(), |(_, n)| n.clone());
                        th::field_scope(ui, |ui| {
                            let r = egui::ComboBox::from_id_salt("folder-parent")
                                .selected_text(shown)
                                .width(ui.available_width() - 4.0)
                                .wrap_mode(egui::TextWrapMode::Truncate)
                                .icon(w::select_chevron)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut target, None, t("None (top level)"));
                                    for (id, name) in &choices {
                                        ui.selectable_value(&mut target, Some(*id), name.clone());
                                    }
                                });
                            w::name_control(r.response, Some(t("Inside folder")));
                        });
                        if target != parent {
                            moved_parent = Some((f.id, target));
                        }
                    }
                    if f.parent.is_none()
                        && w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New sub-folder")
                            .clicked()
                    {
                        new_sub = Some(f.id);
                    }
                }
                field_label(
                    ui,
                    if folder.is_some() {
                        t("Shortcut to open this folder")
                    } else {
                        t("Shortcut to open them")
                    },
                );
                let mut hk = folder.map_or(general_hotkey.to_string(), |f| f.hotkey.clone());
                let rec_w = (ui.available_width() - 2.0 * tok::CONTROL_H - 16.0).max(140.0);
                if self.recorder.record_field(ui, rec_key, &mut hk, rec_w) {
                    match folder {
                        Some(f) => self.edit_folder(f.id, |x| x.hotkey = hk.clone()),
                        None => {
                            let mut s = self.store.lock_or_recover();
                            s.settings.hotkey_snippets = hk.clone();
                            s.touch();
                        }
                    }
                    out.hotkeys_changed = true;
                }
                // "… is already used by another shortcut" shows here, under the recorder.
                if let Some(e) = &self.hotkeys.error {
                    w::status(ui, w::StatusKind::Danger, e);
                }
                if let Some(f) = folder {
                    let mut on = f.enabled;
                    let text = if cfg!(target_os = "macos") {
                        t("Show in the menu-bar menu and the snippets pop-up")
                    } else {
                        t("Show in the tray menu and the snippets pop-up")
                    };
                    if wrapped_checkbox(ui, &mut on, text).changed() {
                        self.edit_folder(f.id, |x| x.enabled = on);
                    }
                }
                if let Some(f) = folder.filter(|f| !f.loose) {
                    // Kept away from AI tools (#360). A sub-folder of a folder kept away is kept
                    // too: its box shows that and cannot be changed here.
                    let inside_kept = {
                        let s = self.store.lock_or_recover();
                        f.parent
                            .is_some_and(|p| crate::folder_tree::kept_from_ai(&s.folders, p))
                    };
                    let mut keep = !f.share_with_ai || inside_kept;
                    let changed = ui
                        .add_enabled_ui(!inside_kept, |ui| {
                            wrapped_checkbox(ui, &mut keep, t("Don't share with AI tools"))
                                .changed()
                        })
                        .inner;
                    if changed {
                        self.edit_folder(f.id, |x| {
                            x.share_with_ai = !keep;
                            // The person's own choice now (#368).
                            x.kept_by_deletion = false;
                        });
                    }
                    crate::detail::note(
                        ui,
                        if inside_kept {
                            t("Not shared, because the folder it is inside is not.")
                        } else {
                            t("AI tools do not see this folder, its sub-folders or their snippets, not even their names. You use them as always.")
                        },
                    );
                }
                hairline(ui);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let practising = self.practising();
                    if crate::practice::guard(ui, practising, |ui| {
                        w::button_icon(ui, Kind::Secondary, Some(Icon::Import), "Import…")
                            .on_hover_text(t("ClipCraft .json or Clipy's exported .xml"))
                    })
                    .clicked()
                    {
                        out.toast = self.import_snippets(folder);
                    }
                    if crate::practice::guard(ui, practising, |ui| {
                        w::button_icon(ui, Kind::Secondary, Some(Icon::Export), "Export…")
                    })
                    .clicked()
                    {
                        let all = self.store.lock_or_recover().folders.clone();
                        out.toast = match folder {
                            Some(f) => {
                                // The folder with its sub-folders; for "No folder" just it.
                                let with = crate::folder_tree::with_children(&all, f.id);
                                let one: Vec<Folder> =
                                    all.into_iter().filter(|x| with.contains(&x.id)).collect();
                                self.export_snippets(
                                    &one,
                                    &export_file_name(&crate::folder_tree::display_name(f)),
                                )
                            }
                            None => self.export_snippets(&all, "snippets.json"),
                        };
                    }
                    if let Some(f) = folder.filter(|f| !f.loose) {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let asking = self.snippets.confirm_delete_folder == Some(f.id);
                            if delete_button(ui, "Delete folder", asking).clicked() {
                                self.snippets.confirm_delete_folder =
                                    if asking { None } else { Some(f.id) };
                            }
                        });
                    }
                });
                if let Some(f) =
                    folder.filter(|f| !f.loose && self.snippets.confirm_delete_folder == Some(f.id))
                {
                    match confirm_in_place(
                        ui,
                        popup_id.with("delete"),
                        delete_folder_question(f.snippets.is_empty(), has_subs),
                        t("Delete folder"),
                    ) {
                        Answer::Confirm => {
                            self.delete_folder(f.id);
                            out.deleted = true;
                            out.hotkeys_changed = true;
                        }
                        Answer::Cancel => self.snippets.confirm_delete_folder = None,
                        Answer::Waiting => {}
                    }
                }
            });
        if let Some((id, parent)) = moved_parent {
            out.toast = self.move_folder_to(&ctx, id, parent);
        }
        if let Some(parent) = new_sub {
            self.new_subfolder(parent);
            out.close = true;
        }
        let recording = recording_before || self.recorder.key == Some(rec_key);
        let rect = shown.as_ref().map(|r| r.response.rect);
        let (clicked, pointer) = ctx.input(|i| (i.pointer.any_click(), i.pointer.interact_pos()));
        let outside = clicked
            && pointer
                .is_some_and(|p| !anchor.rect.contains(p) && !rect.is_some_and(|r| r.contains(p)));
        // Esc first cancels the in-place question (handled inside), then closes the pop-over.
        let esc = ctx.input(|i| crate::keymap::pressed_in(i, "dialog.cancel")) && !asking_before;
        let close = out.deleted || out.close || (!recording && !nested_before && (outside || esc));
        if close {
            // A click outside keeps the typed name (for the folder it was typed for); Esc drops it.
            self.commit_folder_name(&ctx, esc);
            self.snippets.confirm_delete_folder = None;
            if recording {
                self.recorder.key = None;
            }
        }
        set_popover_open(&ctx, !close);
        out
    }

    /// Delete a folder and its snippets (after it was confirmed in place).
    pub(crate) fn delete_folder(&mut self, id: u64) {
        let mut s = self.store.lock_or_recover();
        // The folder and its sub-folders go together, with every snippet in them ("No folder"
        // is never deleted).
        if s.folders.iter().any(|f| f.id == id && f.loose) {
            return;
        }
        let with = crate::folder_tree::with_children(&s.folders, id);
        let ids: Vec<u64> = s
            .folders
            .iter()
            .filter(|f| with.contains(&f.id))
            .flat_map(|f| f.snippets.iter().map(|x| x.id))
            .collect();
        for sid in ids {
            s.remove_snippet(sid);
        }
        crate::folder_tree::remove_tree(&mut s.folders, id);
        s.touch();
        drop(s);
        self.snippets.confirm_delete_folder = None;
        if self.snippets.sel_folder == Some(id) {
            self.snippets.sel_folder = None;
        }
    }

    /// Fold or unfold a folder's sub-folders in the sidebar.
    pub(crate) fn toggle_fold(&mut self, id: u64) {
        self.edit_folder(id, |f| f.collapsed = !f.collapsed);
    }

    /// Put folder `id` inside `parent` (None: at the top level). Returns what to tell the person
    /// when it can't be done.
    fn move_folder_to(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        parent: Option<u64>,
    ) -> Option<(ToastKind, String, Option<String>)> {
        let mut s = self.store.lock_or_recover();
        match crate::folder_tree::move_folder(&mut s.folders, id, parent) {
            Ok(changed) => {
                if changed {
                    // Under a folder, it shows: the folder opens to it.
                    if let Some(p) = parent
                        && let Some(f) = s.folders.iter_mut().find(|f| f.id == p)
                    {
                        f.collapsed = false;
                    }
                    s.touch();
                    let name = s.folder_path(id);
                    drop(s);
                    crate::widgets::announce(ctx, tf("Moved folder to {}", &[&name]));
                }
                None
            }
            Err(e) => Some((ToastKind::Info, e.text().to_string(), None)),
        }
    }

    /// Make a folder and show it (⇧⌘N, the sidebar's "New folder").
    pub(crate) fn new_folder(&mut self) {
        self.add_folder(None);
    }

    /// Make a folder inside `parent` and show it.
    fn new_subfolder(&mut self, parent: u64) {
        self.add_folder(Some(parent));
    }

    fn add_folder(&mut self, parent: Option<u64>) {
        let mut s = self.store.lock_or_recover();
        let id = s.new_id();
        // A sub-folder starts with the same name: its place in the list says where it is.
        let name = t("New folder");
        crate::folder_tree::add_folder(
            &mut s.folders,
            Folder {
                id,
                name: name.into(),
                enabled: true,
                ..Default::default()
            },
            parent,
        );
        // The first folder brings "No folder" with it; a parent opens to show the new one.
        s.ensure_loose();
        if let Some(p) = parent
            && let Some(f) = s.folders.iter_mut().find(|f| f.id == p)
        {
            f.collapsed = false;
        }
        s.touch();
        drop(s);
        self.tab = crate::app::Tab::Snippets;
        self.snippets.all = false;
        self.snippets.sel_folder = Some(id);
        self.snippets.sel_snippet = None;
        self.tours.observe(crate::tours::TourEvent::FolderCreated);
    }

    pub(crate) fn edit_folder(&mut self, id: u64, f: impl FnOnce(&mut Folder)) {
        let mut s = self.store.lock_or_recover();
        if let Some(x) = s.folders.iter_mut().find(|x| x.id == id) {
            f(x);
        }
        s.touch();
    }
}
