//! The Snippets screen (Slate, spec §6.2): the folders are in the sidebar, the list column has
//! one header (the folder's name, its shortcut as keycaps and a "···" button that opens the
//! Folder pop-over), a search row and the rows; the editor panel is on the right. Each folder —
//! and "All snippets" — can have its own global shortcut that opens the quick pop-up with just
//! those snippets; a single snippet can have one too.

mod autocomplete;
mod controls;
mod editor;
mod folders;
mod hooks;
mod insert;
mod list;
mod multi;
#[cfg(test)]
pub(crate) mod tests;
mod transfer;

pub(crate) use self::controls::{
    Answer, confirm_in_place, delete_button, hairline, paint_pick_badge, search_box,
};
pub(crate) use self::folders::{popover_open, set_popover_open};
pub(crate) use self::hooks::hook_tab;
use self::list::{MoveCmd, RowLook, move_menu, new_snippet_width, picked_multi, snippet_matches};
#[cfg(test)]
pub(crate) use self::transfer::FILE_DIALOGS;
pub(crate) use self::transfer::{ask_turn_on_shortcuts, no_file_dialog_in_tests};
use crate::app::{How, Pick, ShelfApp};
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::keys::ListKeys;
use crate::store::{Folder, Snippet};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::toast::ToastKind;
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, Kind};
use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, Panel, Rect, Sense, pos2, vec2};

/// The Snippets screen's state.
#[derive(Default)]
pub(crate) struct SnippetsState {
    /// The folder shown (when not showing every folder).
    pub(crate) sel_folder: Option<u64>,
    /// The selected snippet, shown in the editor.
    pub(crate) sel_snippet: Option<u64>,
    /// Showing every folder at once.
    pub(crate) all: bool,
    /// The search box's text.
    pub(crate) search: String,
    /// The folder waiting for its "Delete folder?" to be answered.
    pub(crate) confirm_delete_folder: Option<u64>,
    /// The snippet waiting for a second "Delete" (or ⌘⌫) to be deleted.
    pub(crate) confirm_delete_snippet: Option<u64>,
    /// ← → chose another snippet folder: the sidebar scrolls it into view.
    pub(crate) reveal_folder: bool,
    /// The snippets picked together (#248), in pick order. With fewer than two picked, the
    /// screen works on `sel_snippet` alone, as it always did.
    pub(crate) picks: clipcraft_selection::Selection,
    /// "Delete these snippets?" is asked, for the picked snippets.
    pub(crate) confirm_delete_multi: bool,
    /// A press on a row that may become a drag, and the drag (#249).
    pub(crate) dnd: crate::reorder::DragState,
}

/// The Snippets search box.
pub(crate) fn snippet_search_id() -> egui::Id {
    egui::Id::unique("snippet-search")
}

/// Which list the header and the pop-over are about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    All,
    Folder(u64),
}

impl ShelfApp {
    pub(crate) fn snippets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (folders, general_hotkey, auto_paste) = {
            let s = self.store.lock_or_recover();
            (
                s.folders.clone(),
                s.settings.hotkey_snippets.clone(),
                crate::app::pastes_on_choosing(s.settings.auto_paste),
            )
        };
        if !self.snippets.all
            && self
                .snippets
                .sel_folder
                .is_none_or(|f| !folders.iter().any(|x| x.id == f))
        {
            self.snippets.sel_folder = folders
                .iter()
                .find(|f| !f.loose)
                .or(folders.first())
                .map(|f| f.id);
            self.snippets.all = folders.is_empty();
        }
        self.snippet_hooks(ctx, &folders);
        let pop_open = popover_open(ctx) || insert::is_open(ctx) || autocomplete::is_open(ctx);
        // Code: ⇧⌘F formats the selected snippet, ⌘E switches code colors on / off.
        let (k_format, k_code) = if self.dialog_open() || self.recorder.key.is_some() || pop_open {
            (false, false)
        } else {
            (
                crate::keymap::take(ctx, "history.format"),
                crate::keymap::take(ctx, "history.code"),
            )
        };
        // The list keys rest while the pop-over is open (← → would change the folder under it).
        let keys = if pop_open {
            ListKeys::default()
        } else {
            self.list_keys(ctx)
        };
        let pal = th::pal(ctx);

        // The snippets in view: one folder, or all of them; filtered by the search.
        let q = self.snippets.search.trim().to_string();
        let query = self.queries.get(&q);
        let shown: Vec<(&Folder, &Snippet)> = folders
            .iter()
            .filter(|f| self.snippets.all || Some(f.id) == self.snippets.sel_folder)
            .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
            .filter(|(_, sn)| snippet_matches(sn, &query))
            .collect();
        let ids: Vec<u64> = shown.iter().map(|(_, sn)| sn.id).collect();
        if self
            .snippets
            .sel_snippet
            .is_none_or(|id| !ids.contains(&id))
        {
            self.snippets.sel_snippet = ids.first().copied();
        }
        // The picks are what is shown: a snippet that left the list (deleted, another folder,
        // filtered out by the search) is no longer picked.
        let picks_before = self.snippets.picks.ids().to_vec();
        self.snippets.picks.prune(&ids);
        if !self.snippets.picks.is_multi() {
            self.snippets.confirm_delete_multi = false;
        }
        // A pending "Delete snippet?" belongs to the snippet it was asked for.
        if self.snippets.confirm_delete_snippet.is_some()
            && self.snippets.confirm_delete_snippet != self.snippets.sel_snippet
        {
            self.snippets.confirm_delete_snippet = None;
        }
        let view = if self.snippets.all {
            View::All
        } else {
            self.snippets.sel_folder.map_or(View::All, View::Folder)
        };
        // A pending "Delete folder?" belongs to the folder in view, while its pop-over is open.
        if self.snippets.confirm_delete_folder.is_some()
            && (!pop_open || view != View::Folder(self.snippets.confirm_delete_folder.unwrap_or(0)))
        {
            self.snippets.confirm_delete_folder = None;
        }

        // ---------------------------------------------------------------- keys
        // ← → folders (All first), ↑ ↓ snippets, Enter uses, ⌘Enter copies, ⌘1–9 quick pick,
        // ⌘N new snippet, ⇧⌘N new folder, ⌘⌫ delete snippet (press twice: it asks first).
        if keys.left || keys.right {
            let mut order: Vec<Option<u64>> = vec![None];
            // Folders folded away in the sidebar are skipped, as they are not shown there.
            order.extend(
                crate::folder_tree::visible(&folders)
                    .iter()
                    .map(|f| Some(f.id)),
            );
            let cur = if self.snippets.all {
                None
            } else {
                self.snippets.sel_folder
            };
            let pos = order.iter().position(|x| *x == cur).unwrap_or(0) as i32;
            let next =
                (pos + if keys.left { -1 } else { 1 }).clamp(0, order.len() as i32 - 1) as usize;
            self.snippets.all = order[next].is_none();
            if let Some(id) = order[next] {
                self.snippets.sel_folder = Some(id);
            }
            self.snippets.sel_snippet = None;
            self.shell.scroll_to_sel = true;
            self.snippets.reveal_folder = true;
        }
        // ⇧↑ ⇧↓ grow or shrink the range, ⌘↑ ⌘↓ (Ctrl) move the focus and leave the picks,
        // a plain ↑ ↓ moves and picks only that row, and the toggle key adds or removes the
        // focus row (#248).
        let cursor = self.snippets.sel_snippet;
        if (keys.range_up || keys.range_down)
            && let Some(to) = crate::keys::step(&ids, cursor, if keys.range_up { -1 } else { 1 })
        {
            self.snippets.picks.extend_to(to, &ids, cursor);
            self.snippets.sel_snippet = Some(to);
            if let Some(only) = self.snippets.picks.settle() {
                self.snippets.sel_snippet = Some(only);
            }
            self.shell.scroll_to_sel = true;
        } else if keys.step_up || keys.step_down {
            if let Some(c) = self.snippets.sel_snippet {
                self.snippets.picks.seed(c);
            }
            self.snippets.sel_snippet = crate::keys::step(
                &ids,
                self.snippets.sel_snippet,
                if keys.step_up { -1 } else { 1 },
            );
            self.shell.scroll_to_sel = true;
        } else if keys.up || keys.down {
            self.snippets.sel_snippet = crate::keys::step(
                &ids,
                self.snippets.sel_snippet,
                if keys.up { -1 } else { 1 },
            );
            if let Some(c) = self.snippets.sel_snippet {
                self.snippets.picks.collapse(c);
            }
            self.shell.scroll_to_sel = true;
        }
        if keys.toggle
            && let Some(c) = self.snippets.sel_snippet
        {
            self.snippets.picks.toggle(c, Some(c));
        }
        // Esc clears the picks first; the next Esc does what it did before (#248). A question
        // asked in place keeps its own Esc.
        if self.snippets.picks.is_multi()
            && self.snippets.dnd.drag.is_none()
            && !pop_open
            && !self.snippets.confirm_delete_multi
            && !self.dialog_open()
            && !crate::keys::other_text_focused(ctx, Some(snippet_search_id()))
            && crate::keymap::take(ctx, "list.escape")
        {
            self.snippets.picks.clear();
        }
        let mut use_now: Option<(u64, How)> = None;
        let mut paste_as_many = false;
        let mut transform_one = None;
        // Enter and ⌘Enter paste or copy every picked snippet, joined, when several are picked.
        let mut use_multi: Option<How> = None;
        if let Some(n) = keys.quick
            && let Some(id) = ids.get(n)
        {
            self.snippets.sel_snippet = Some(*id);
            self.snippets.picks.collapse(*id);
            use_now = Some((*id, How::Use));
        }
        if keys.enter || keys.copy_only {
            let how = if keys.enter { How::Use } else { How::CopyOnly };
            if self.snippets.picks.is_multi() {
                use_multi = Some(how);
            } else if let Some(id) = self.snippets.sel_snippet {
                use_now = Some((id, how));
            }
        }
        let mut new_snippet = keys.new;
        let mut new_folder = keys.new_folder;
        // Deleting asks first, like folders and secrets: the first ⌘⌫ (or Delete) asks, the
        // second one deletes. "Undo" is offered afterwards too.
        let mut delete_snippet: Option<u64> = None;
        let mut duplicate: Option<u64> = None;
        let mut delete_many = false;
        if keys.delete && self.snippets.picks.is_multi() {
            if self.snippets.confirm_delete_multi {
                delete_many = true;
            } else {
                self.snippets.confirm_delete_multi = true;
            }
        } else if keys.delete {
            match self.snippets.sel_snippet {
                Some(id) if self.snippets.confirm_delete_snippet == Some(id) => {
                    delete_snippet = Some(id);
                }
                Some(id) => self.snippets.confirm_delete_snippet = Some(id),
                None => {}
            }
        }
        let mut hotkeys_changed = false;
        // What to tell the person at the end of the frame: (kind, message, the system's words).
        let mut toast: Option<(ToastKind, String, Option<String>)> = None;
        // Reordering works inside one folder with nothing typed in the search box: elsewhere the
        // order shown is not the stored one (#249).
        let can_reorder = !self.snippets.all && q.is_empty() && self.snippets.sel_folder.is_some();
        let mut move_cmd: Option<MoveCmd> = None;
        // ⌥↑ ⌥↓: the selected snippet, or the picked ones as a block, one place up or down.
        if keys.reorder_up || keys.reorder_down {
            let block = if self.snippets.picks.is_multi() {
                self.snippets.picks.in_list_order(&ids)
            } else {
                self.snippets.sel_snippet.into_iter().collect()
            };
            let to = if keys.reorder_up {
                crate::reorder::MoveTo::Up
            } else {
                crate::reorder::MoveTo::Down
            };
            if !can_reorder {
                toast = Some((
                    ToastKind::Info,
                    t("Open a folder and clear the search to reorder").to_string(),
                    None,
                ));
            } else if !block.is_empty() {
                move_cmd = Some(MoveCmd::Within(block, to));
            }
        }
        // Code actions on the selected snippet (from the keys, or the buttons further down).
        let mut set_lang: Option<(u64, Option<crate::code::Lang>)> = None;
        let mut detect_lang: Option<u64> = None;
        let mut format_now: Option<u64> = if k_format {
            self.snippets.sel_snippet
        } else {
            None
        };
        if k_code
            && let Some((_, sn)) = shown
                .iter()
                .find(|(_, sn)| Some(sn.id) == self.snippets.sel_snippet)
            && sn.image.is_none()
        {
            match sn.lang {
                Some(_) => set_lang = Some((sn.id, None)),
                None => detect_lang = Some(sn.id),
            }
        }

        // No folders at all (`02-04`): the whole content says what to do.
        if folders.is_empty() {
            set_popover_open(ctx, false);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::same(16))).show(ui, |ui| {
                ui.add_space((ui.available_height() / 2.0 - 90.0).max(16.0));
                w::empty_state(ui, Icon::Folder, t("No folders yet"), t("Snippets that hold text or pictures, with a shortcut per folder and per snippet."), |ui| {
                    if w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New folder").hint_action("snippets.new_folder").clicked() {
                        new_folder = true;
                    }
                    let practising = self.practising();
                    if crate::practice::guard(ui, practising, |ui| w::button_icon(ui, Kind::Secondary, Some(Icon::Import), "Import…").on_hover_text(t("ClipCraft .json or Clipy's exported .xml"))).clicked() {
                        toast = self.import_snippets(None);
                    }
                });
            });
            if new_folder {
                self.new_folder();
            }
            if let Some((kind, msg, detail)) = toast {
                self.toasts.show(ctx, kind, msg, detail);
            }
            return;
        }

        // The editor gives way so the list keeps at least 320 points (spec §5.3).
        let (details_default, details_min, details_max) =
            crate::shell::detail_size(ctx.content_rect().width());

        // ---------------------------------------------------------------- editor (right)
        let multi = self.snippets.picks.is_multi();
        let selected: Option<(Folder, Snippet)> =
            self.snippets.sel_snippet.filter(|_| !multi).and_then(|id| {
                shown.iter().find(|(_, sn)| sn.id == id).map(|(f, sn)| {
                    // The folder as the editor names it: its path.
                    let mut f = (*f).clone();
                    f.name = crate::folder_tree::pick_label(&folders, f.id);
                    (f, (*sn).clone())
                })
            });
        // Several snippets picked: the panel is about all of them, not the editor of one.
        if multi {
            let rows: Vec<(u64, String)> = self
                .snippets
                .picks
                .ids()
                .iter()
                .filter_map(|id| {
                    shown
                        .iter()
                        .find(|(_, sn)| sn.id == *id)
                        .map(|(_, sn)| (sn.id, sn.title.clone()))
                })
                .collect();
            Panel::right("snippet-details")
                .resizable(true)
                .default_size(details_default)
                .min_size(details_min)
                .max_size(details_max)
                .frame(
                    egui::Frame::new()
                        .fill(th::surface_fill(ctx))
                        .inner_margin(Margin::same(16)),
                )
                .show(ui, |ui| {
                    let out = self.multi_panel(ui, ctx, &rows, &folders, auto_paste);
                    if let Some(how) = out.use_how {
                        use_multi = Some(how);
                    }
                    paste_as_many |= out.paste_as;
                    if let Some(to) = out.move_to {
                        move_cmd = Some(MoveCmd::ToFolder(
                            self.snippets.picks.in_list_order(&ids),
                            to,
                        ));
                    }
                    if out.clear {
                        self.snippets.picks.clear();
                    }
                    delete_many |= out.delete;
                });
        }
        // The editor is hidden while the list is empty (spec §4.15).
        if let Some((folder, sn)) = &selected {
            Panel::right("snippet-details")
                .resizable(true)
                .default_size(details_default)
                .min_size(details_min)
                .max_size(details_max)
                .frame(
                    egui::Frame::new()
                        .fill(th::surface_fill(ctx))
                        .inner_margin(Margin::same(16)),
                )
                .show(ui, |ui| {
                    let out = self.snippet_editor(
                        ui,
                        ctx,
                        folder,
                        sn,
                        &folders,
                        auto_paste,
                        &mut set_lang,
                        &mut detect_lang,
                        &mut format_now,
                    );
                    use_now = use_now.or(out.use_now);
                    transform_one = transform_one.or(out.transform);
                    delete_snippet = delete_snippet.or(out.delete);
                    duplicate = duplicate.or(out.duplicate);
                    hotkeys_changed |= out.hotkeys_changed;
                });
        }

        // ---------------------------------------------------------------- list (middle)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                // One wide widget must not widen the column under the editor (#16).
                let col_w = ui.available_width();
                ui.set_max_width(col_w);
                w::live_region(ui);
                let cur_folder = match view {
                    View::Folder(id) => folders.iter().find(|f| f.id == id),
                    View::All => None,
                };
                // The header: the folder (or the folder pop-up button in the narrow layout),
                // its shortcut as keycaps, and "···" for the Folder pop-over.
                let more = ui
                    .horizontal(|ui| {
                        ui.set_height(tok::CONTROL_H);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if self.shell.rail {
                            let room = (ui.available_width() - tok::CONTROL_H - 8.0).max(80.0);
                            ui.allocate_ui_with_layout(
                                vec2(room, tok::CONTROL_H),
                                Layout::left_to_right(Align::Center),
                                |ui| self.folder_button(ui),
                            );
                            return self.more_button(ui);
                        }
                        let (icon, name) = match cur_folder {
                            Some(f) => (
                                if crate::folder_tree::kept_from_ai(&folders, f.id) {
                                    Icon::EyeOff
                                } else if f.loose {
                                    Icon::Snippet
                                } else {
                                    Icon::Folder
                                },
                                {
                                    let label = crate::folder_tree::pick_label(&folders, f.id);
                                    // A folder an AI tool made says so, in words (#360).
                                    if f.made_by_ai() {
                                        format!("{label} · {}", t("AI"))
                                    } else {
                                        label
                                    }
                                },
                            ),
                            None => (Icon::Stack, t("All snippets").to_string()),
                        };
                        crate::icons::show(ui, icon, 16.0, pal.text_secondary);
                        let hk = cur_folder.map_or(general_hotkey.as_str(), |f| f.hotkey.as_str());
                        let keys_w = if hk.is_empty() {
                            0.0
                        } else {
                            crate::views::hotkey_keys(hk).len() as f32 * 24.0 + 4.0
                        };
                        let name_w =
                            (ui.available_width() - keys_w - tok::CONTROL_H - 16.0).max(40.0);
                        let (r, _) =
                            ui.allocate_exact_size(vec2(name_w, tok::CONTROL_H), Sense::hover());
                        th::text_elided(
                            ui.painter(),
                            pos2(r.left(), r.center().y),
                            Align2::LEFT_CENTER,
                            &name,
                            th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold),
                            pal.text_primary,
                            name_w,
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let more = self.more_button(ui);
                            if !hk.is_empty() {
                                ui.add_space(4.0);
                                // Right to left: the last key first, 2 apart (spec §4.12).
                                ui.spacing_mut().item_spacing.x = 2.0;
                                for k in crate::views::hotkey_keys(hk).iter().rev() {
                                    w::keycap(ui, k);
                                }
                            }
                            more
                        })
                        .inner
                    })
                    .inner;
                let out = self.folder_popover(ui, &more, view, cur_folder, &general_hotkey);
                hotkeys_changed |= out.hotkeys_changed;
                if out.toast.is_some() {
                    toast = out.toast;
                }
                if out.deleted {
                    self.snippets.sel_folder = None;
                    self.snippets.sel_snippet = None;
                }
                self.kept_name_notice(ui);
                ui.add_space(8.0);
                // Search + New snippet.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let new_w = new_snippet_width(ui);
                    let hint = if cur_folder.is_some() {
                        t("Search snippets")
                    } else {
                        t("Search all folders")
                    };
                    search_box(
                        ui,
                        &mut self.snippets.search,
                        snippet_search_id(),
                        hint,
                        (ui.available_width() - new_w - 8.0).max(120.0),
                    );
                    if w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New snippet")
                        .hint_action("snippets.new")
                        .tour_anchor(Anchor::SnippetsNew)
                        .clicked()
                    {
                        new_snippet = true;
                    }
                });
                ui.add_space(8.0);
                if shown.is_empty() {
                    ui.add_space((ui.available_height() / 2.0 - 110.0).max(24.0));
                    if q.is_empty() {
                        let text = t("Make one, or use “Add to snippets” on a history item.");
                        w::empty_state(
                            ui,
                            Icon::Snippet,
                            t("No snippets in this folder"),
                            text,
                            |ui| {
                                if w::button_icon(
                                    ui,
                                    Kind::Secondary,
                                    Some(Icon::Plus),
                                    "New snippet",
                                )
                                .clicked()
                                {
                                    new_snippet = true;
                                }
                            },
                        );
                    } else {
                        let text = match cur_folder {
                            Some(f) => tf(
                                "Nothing matches “{}” in {}",
                                &[&q, &crate::folder_tree::pick_label(&folders, f.id)],
                            ),
                            None => tf("Nothing matches “{}”", &[&q]),
                        };
                        w::empty_state(ui, Icon::Search, t("No matches"), &text, |ui| {
                            if w::button(ui, Kind::Secondary, "Clear search").clicked() {
                                self.snippets.search.clear();
                            }
                            if cur_folder.is_some()
                                && w::text_button(ui, "Search all folders", None).clicked()
                            {
                                self.snippets.all = true;
                                self.snippets.sel_snippet = None;
                            }
                        });
                    }
                    return;
                }
                let mut row_rects: Vec<(u64, Rect)> = Vec::new();
                egui::ScrollArea::vertical()
                    .id_salt("snips")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // A 2-point inset inside the clip, so focus rings are whole (spec §7.1).
                        egui::Frame::new()
                            .inner_margin(Margin::same(2))
                            .show(ui, |ui| {
                                ui.set_max_width(col_w - 4.0);
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (n, (f, sn)) in shown.iter().enumerate() {
                                    let cursor = self.snippets.sel_snippet == Some(sn.id);
                                    // With picks, the picked rows are the selected ones and the
                                    // focus row is only outlined; without, the focus row is it.
                                    let picked = self.snippets.picks.contains(sn.id);
                                    let on = if self.snippets.picks.ids().is_empty() {
                                        cursor
                                    } else {
                                        picked
                                    };
                                    let rank = self
                                        .snippets
                                        .picks
                                        .is_multi()
                                        .then(|| self.snippets.picks.rank(sn.id))
                                        .flatten();
                                    // "Folder › Sub-folder" in All snippets; none for "No folder".
                                    let folder_label = self
                                        .snippets
                                        .all
                                        .then(|| crate::folder_tree::path_label(&folders, f.id))
                                        .filter(|l| !l.is_empty());
                                    let resp = self.snippet_row(
                                        ui,
                                        ctx,
                                        sn,
                                        n + 1,
                                        RowLook {
                                            selected: on,
                                            outlined: cursor && !on,
                                            rank: rank.map(|r| (r, self.snippets.picks.len())),
                                            can_move: can_reorder,
                                            dragged: self
                                                .snippets
                                                .dnd
                                                .drag
                                                .as_ref()
                                                .is_some_and(|d| d.ids.contains(&sn.id)),
                                        },
                                        folder_label.as_deref(),
                                    );
                                    if cursor && self.shell.scroll_to_sel {
                                        crate::shell::reveal_above_strip(ui, resp.rect);
                                    }
                                    crate::keys::note_row_focus(ctx, &resp);
                                    row_rects.push((sn.id, resp.rect));
                                    // A press that may turn into a drag (not with Shift or ⌘ held:
                                    // those clicks pick rows).
                                    self.snippets.dnd.note_press(ctx, &resp, sn.id);
                                    // The click that ends a drag is not a click.
                                    let dragging = self.snippets.dnd.dragging();
                                    if resp.clicked() && !dragging {
                                        // Shift-click a range, ⌘-click (Ctrl-click) one more or
                                        // one less, a plain click only this one (#248).
                                        let mods = ctx.input(|i| i.modifiers);
                                        let before = self.snippets.sel_snippet;
                                        if mods.shift {
                                            self.snippets.picks.extend_to(sn.id, &ids, before);
                                        } else if mods.command {
                                            self.snippets.picks.toggle(sn.id, before);
                                        } else {
                                            self.snippets.picks.collapse(sn.id);
                                        }
                                        self.snippets.sel_snippet = Some(sn.id);
                                        if let Some(only) = self.snippets.picks.settle() {
                                            self.snippets.sel_snippet = Some(only);
                                        }
                                    } else if resp.gained_focus()
                                        && !ctx.input(|i| i.pointer.any_down())
                                        && !dragging
                                    {
                                        // Tab reached the row: the focus moves, the picks stay.
                                        self.snippets.sel_snippet = Some(sn.id);
                                        if self.snippets.picks.ids().is_empty() {
                                            self.snippets.picks.collapse(sn.id);
                                        }
                                    }
                                    if resp.double_clicked() && !dragging {
                                        use_now = Some((sn.id, How::Use));
                                    }
                                    if resp.secondary_clicked()
                                        && !picked_multi(&self.snippets, sn.id)
                                    {
                                        self.snippets.picks.collapse(sn.id);
                                        self.snippets.sel_snippet = Some(sn.id);
                                    }
                                    // Right-click: "Paste" and "Copy only", as in History (#27).
                                    // On one of several picked rows they act on all of them.
                                    let in_multi = picked_multi(&self.snippets, sn.id);
                                    let block = if in_multi {
                                        self.snippets.picks.in_list_order(&ids)
                                    } else {
                                        vec![sn.id]
                                    };
                                    resp.context_menu(|ui| {
                                        if let Some(how) = crate::app::use_menu(ui) {
                                            if in_multi {
                                                use_multi = Some(how);
                                            } else {
                                                self.snippets.sel_snippet = Some(sn.id);
                                                use_now = Some((sn.id, how));
                                            }
                                        }
                                        // Move up, down, to the top or bottom; to another folder.
                                        // The first four need a folder and no search (#249).
                                        if let Some(cmd) =
                                            move_menu(ui, &block, &folders, f.id, can_reorder)
                                        {
                                            move_cmd = Some(cmd);
                                        }
                                    });
                                }
                            });
                        // Dragging a row: the lifted row, the drop line, the folder under it.
                        if let Some(cmd) = self.drag_step(ui, &row_rects, can_reorder) {
                            move_cmd = Some(cmd);
                        }
                        crate::shell::pad_for_strip(ui);
                    });
            });

        // ---------------------------------------------------------------- apply
        self.shell.scroll_to_sel = false;
        if new_folder {
            self.new_folder();
        }
        if new_snippet {
            self.new_snippet();
        }
        #[allow(
            clippy::collapsible_match,
            reason = "a guard would run the move; this is clearer"
        )]
        match move_cmd {
            Some(MoveCmd::Within(block, to)) => {
                if let Some(folder) = self.snippets.sel_folder
                    && self.reorder_snippets(ctx, folder, &block, to)
                {
                    self.shell.scroll_to_sel = true;
                }
            }
            Some(MoveCmd::ToFolder(block, folder)) => {
                if self.move_snippets_to_folder(ctx, &block, folder) {
                    self.snippets.picks.clear();
                }
            }
            None => {}
        }
        if delete_many {
            let gone = self.snippets.picks.in_list_order(&ids);
            let next = ids
                .iter()
                .skip(ids.iter().rposition(|x| gone.contains(x)).unwrap_or(0))
                .find(|x| !gone.contains(x))
                .or_else(|| ids.iter().find(|x| !gone.contains(x)))
                .copied();
            self.delete_snippets(ctx, &gone);
            self.snippets.sel_snippet = next;
            self.snippets.picks.clear();
        }
        if let Some(id) = delete_snippet {
            let next = crate::keys::step(&ids, Some(id), 1)
                .filter(|x| *x != id)
                .or_else(|| crate::keys::step(&ids, Some(id), -1).filter(|x| *x != id));
            self.delete_snippet(ctx, id);
            self.snippets.sel_snippet = next;
        }
        if let Some(id) = duplicate {
            self.duplicate_snippet(ctx, id);
        }
        if hotkeys_changed {
            self.apply_hotkeys();
        }
        if let Some(id) = detect_lang {
            let guess = self
                .store
                .lock_or_recover()
                .snippet(id)
                .and_then(|(_, sn)| crate::code::detect(&sn.content));
            match guess {
                Some(l) => set_lang = Some((id, Some(l))),
                None => {
                    toast = Some((
                        ToastKind::Info,
                        t("Couldn't tell the language — choose one in “Show as”").to_string(),
                        None,
                    ));
                }
            }
        }
        if let Some((id, lang)) = set_lang {
            self.store.lock_or_recover().set_snippet_lang(id, lang);
            toast = Some(match lang {
                Some(l) => (
                    ToastKind::Success,
                    tf("Shown as {} code", &[&l.name()]),
                    None,
                ),
                None => (ToastKind::Info, t("Shown as plain text").to_string(), None),
            });
        }
        if let Some(id) = format_now {
            let (is_code, result) = {
                let mut s = self.store.lock_or_recover();
                let is_code = s.snippet(id).is_some_and(|(_, sn)| sn.lang.is_some());
                (is_code, s.format_snippet(id))
            };
            toast = Some(match (is_code, result) {
                (false, _) => (
                    ToastKind::Info,
                    t("Turn it into code first (Show as code)").to_string(),
                    None,
                ),
                (_, Ok(true)) => (ToastKind::Success, t("Formatted").to_string(), None),
                (_, Ok(false)) => (ToastKind::Info, t("Already tidy").to_string(), None),
                (_, Err(e)) => (
                    ToastKind::Error,
                    t("Couldn't format it: the code may have a mistake.").to_string(),
                    Some(e.to_string()),
                ),
            });
        }
        if let Some((kind, msg, detail)) = toast {
            self.toasts.show(ctx, kind, msg, detail);
        }
        // What the picks look like to a screen reader: "3 selected" when they change.
        let now = self.snippets.picks.ids();
        if now != picks_before.as_slice() {
            crate::widgets::announce(
                ctx,
                if now.len() >= 2 {
                    tf("{} selected", &[&now.len()])
                } else if picks_before.len() >= 2 {
                    t("Selection cleared").to_string()
                } else {
                    String::new()
                },
            );
        }
        if paste_as_many {
            let order = self.snippets.picks.ids().to_vec();
            self.open_transform_chooser(ctx, crate::transform_ui::Target::Snippets(order));
        } else if let Some(tr) = transform_one
            && let Some((_, sn)) = &selected
        {
            self.use_transformed(ctx, &crate::transform_ui::Target::Snippets(vec![sn.id]), tr);
        }
        if let Some(how) = use_multi {
            let order = self.snippets.picks.ids().to_vec();
            self.use_snippets_joined(ctx, &order, how);
        } else if let Some((id, how)) = use_now {
            self.pick(ctx, Pick::Snippet(id), how);
        }
    }
}
