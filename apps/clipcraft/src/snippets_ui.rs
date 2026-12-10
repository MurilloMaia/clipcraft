//! The Snippets screen (Slate, spec §6.2): the folders are in the sidebar, the list column has
//! one header (the folder's name, its shortcut as keycaps and a "···" button that opens the
//! Folder pop-over), a search row and the rows; the editor panel is on the right. Each folder —
//! and "All snippets" — can have its own global shortcut that opens the quick pop-up with just
//! those snippets; a single snippet can have one too.

use crate::app::{How, Pick, ShelfApp, Tab};
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::keys::ListKeys;
use crate::shortcuts::RecKey;
use crate::store::{Folder, Snippet, shown_date};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::toast::ToastKind;
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, Kind, RowSpec, StatusKind, TileKind};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Panel, Rect, RichText, Sense,
    Stroke, pos2, vec2,
};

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

/// What a move asks for: the snippets to move and where.
#[derive(Clone, Debug)]
enum MoveCmd {
    Within(Vec<u64>, crate::reorder::MoveTo),
    ToFolder(Vec<u64>, u64),
}

/// The Snippets search box.
pub(crate) fn snippet_search_id() -> egui::Id {
    egui::Id::unique("snippet-search")
}

/// Is the Folder pop-over open?
fn popover_key() -> egui::Id {
    egui::Id::unique("folder-popover-open")
}

/// The folder name being typed in the pop-over, with the folder it is for: committed on Enter,
/// on focus loss and when the pop-over closes (as the header field did before), dropped on Esc.
fn rename_key() -> egui::Id {
    egui::Id::unique("folder-rename")
}

/// The check-picture hooks run once.
fn hooks_key() -> egui::Id {
    egui::Id::unique("snippets-hooks-done")
}

pub(crate) fn popover_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(popover_key()))
        .unwrap_or(false)
}

pub(crate) fn set_popover_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(popover_key(), open));
}

/// Check pictures only (spec §8.2): the screen a P5 hook opens. `CLIPCRAFT_OPEN_POPOVER=folder`
/// (and `folder-recording`) and `CLIPCRAFT_CONFIRM=delete-folder|delete-snippet` open Snippets;
/// `CLIPCRAFT_CONFIRM=delete-secret` and `CLIPCRAFT_OPEN_DIALOG=change-value|replace-value` open
/// Secrets. The screens themselves do the rest on their first frame.
pub(crate) fn hook_tab(var: impl Fn(&str) -> Option<String>) -> Option<Tab> {
    // CLIPCRAFT_PICK picks rows of the Snippets screen (and of the pop-up's Snippets tab).
    if var("CLIPCRAFT_PICK").is_some()
        || var("CLIPCRAFT_DRAG").is_some()
        || var("CLIPCRAFT_FOLDER").is_some()
    {
        return Some(Tab::Snippets);
    }
    match (
        var("CLIPCRAFT_OPEN_POPOVER").as_deref(),
        var("CLIPCRAFT_CONFIRM").as_deref(),
        var("CLIPCRAFT_OPEN_DIALOG").as_deref(),
    ) {
        (Some("folder" | "folder-recording"), _, _)
        | (_, Some("delete-folder" | "delete-snippet"), _) => Some(Tab::Snippets),
        (_, Some("delete-secret"), _) | (_, _, Some("change-value" | "replace-value")) => {
            Some(Tab::Secrets)
        }
        _ => None,
    }
}

/// A search field (spec §4.5) with its own id, so the list keys still work from it (#34): a
/// leading search icon in `text_tertiary`, the text, `hint` (shown as given) while it is empty.
pub(crate) fn search_box(
    ui: &mut egui::Ui,
    text: &mut String,
    id: egui::Id,
    hint: &str,
    width: f32,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let inner = w::field_frame(&pal, false).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.set_height(tok::CONTROL_H);
        ui.horizontal_centered(|ui| {
            crate::icons::show(ui, Icon::Search, 16.0, pal.text_tertiary);
            let edit = egui::TextEdit::singleline(text)
                .id(id)
                .frame(egui::Frame::NONE)
                .min_size(vec2(0.0, tok::CONTROL_H))
                .align(Align2::LEFT_CENTER)
                .hint_text(hint)
                .desired_width(ui.available_width())
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular));
            ui.add(edit)
        })
        .inner
    });
    let r = inner.inner;
    if th::shows_focus(&r) {
        th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
    }
    r
}

/// A checkbox (spec §4.6) whose label wraps onto more lines in a narrow pop-over. `text` is
/// shown as given.
pub(crate) fn wrapped_checkbox(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let width = ui.available_width();
    let g = ui.painter().layout(
        text.to_string(),
        th::font_at(ui.ctx(), Step::Body, Weight::Regular),
        pal.text_primary,
        (width - 26.0).max(60.0),
    );
    let height = (g.size().y + 8.0).max(tok::CONTROL_H);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let hover = th::fade(
        ui.ctx(),
        resp.id.with("hover"),
        resp.hovered(),
        tok::MOTION_FAST,
    );
    let top = rect.center().y - g.size().y / 2.0;
    let first_line = g.rows.first().map_or(g.size().y, |r| r.rect().height());
    let check = Rect::from_center_size(
        pos2(rect.left() + 9.0, top + first_line / 2.0),
        vec2(tok::CHECK, tok::CHECK),
    );
    let p = ui.painter();
    if *on {
        p.rect_filled(check, CornerRadius::same(tok::R_BADGE), pal.accent_fill);
        let at = |x: f32, y: f32| check.center() + vec2(x, y);
        p.line(
            vec![at(-4.5, 0.2), at(-1.4, 3.3), at(4.6, -3.3)],
            Stroke::new(tok::STROKE_CHECK, pal.accent_on_fill),
        );
    } else {
        p.rect_filled(
            check,
            CornerRadius::same(tok::R_BADGE),
            th::lerp(pal.surface, pal.hover, hover),
        );
        p.rect_stroke(
            check,
            CornerRadius::same(tok::R_BADGE),
            Stroke::new(tok::STROKE_CHECK_OFF, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    if pal.theme == th::ColorTheme::HighContrast && *on {
        p.rect_stroke(
            check,
            CornerRadius::same(tok::R_BADGE),
            Stroke::new(1.0, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    p.galley(pos2(rect.left() + 26.0, top), g, pal.text_primary);
    th::accessible(
        ui,
        &resp,
        check,
        tok::R_BADGE,
        egui::Role::CheckBox,
        text,
        Some(*on),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Delete as a neutral icon button at the end of an action row (spec §4.1): `danger` on hover
/// and focus, and while its question is asked in place (`asking`). `name` is translated.
pub(crate) fn delete_button(ui: &mut egui::Ui, name: &str, asking: bool) -> egui::Response {
    let resp = w::icon_button_with(ui, Icon::Trash, name, false, true);
    if asking {
        let pal = th::pal(ui.ctx());
        let r = CornerRadius::same(th::control_radius());
        ui.painter().rect_filled(resp.rect, r, pal.surface);
        ui.painter().rect_stroke(
            resp.rect,
            r,
            Stroke::new(tok::STROKE_CONTROL, pal.danger),
            egui::StrokeKind::Inside,
        );
        crate::icons::paint_at(
            ui.painter(),
            Icon::Trash,
            resp.rect.center(),
            16.0,
            pal.danger,
        );
        if th::shows_focus(&resp) {
            th::paint_focus_ring(ui.painter(), resp.rect, th::control_radius());
        }
    }
    resp
}

/// Give a text field its label's words, so a screen reader names it (its label is drawn
/// above it as a separate line).
pub(crate) fn name_field(r: &egui::Response, name: &str) {
    r.ctx.accesskit_node_builder(r.id, |n| n.set_label(name));
}

/// A field's label above it: `Label` in `text_secondary`. Shown as given.
pub(crate) fn field_label(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
            .color(pal.text_secondary),
    );
}

/// A help line under a field: `Label` in `text_secondary`, wrapped. Shown as given.
pub(crate) fn help_line(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// A hairline across the column.
pub(crate) fn hairline(ui: &mut egui::Ui) {
    let pal = th::pal(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        r.x_range(),
        r.center().y,
        Stroke::new(1.0, pal.border_subtle),
    );
}

/// What an in-place confirmation answered this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    Waiting,
    Cancel,
    Confirm,
}

/// An in-place confirmation (spec §6.2, §6.3; `02-07`, `02-10`, `03-03`): a `danger_bg` card with
/// the warning icon and the question on its own line, then Cancel and the Danger-fill confirm in
/// this system's order. Cancel is the safe default and takes the focus; Esc cancels. `question`
/// and `confirm` are shown as given (pass them through `t`).
pub(crate) fn confirm_in_place(
    ui: &mut egui::Ui,
    id: egui::Id,
    question: &str,
    confirm: &str,
) -> Answer {
    let pal = th::pal(ui.ctx());
    let mut answer = Answer::Waiting;
    let hc = pal.theme == th::ColorTheme::HighContrast;
    egui::Frame::new()
        .fill(pal.danger_bg)
        .stroke(if hc {
            Stroke::new(1.0, pal.danger)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                crate::icons::show(ui, Icon::Warning, 16.0, pal.danger);
                let q = ui.add(
                    egui::Label::new(
                        RichText::new(question)
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                q.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Alert, true, question));
            });
            ui.add_space(4.0);
            let b = w::dialog_buttons(ui, "Cancel", confirm, Kind::DangerFill, None);
            crate::views::focus_once(ui, id, &b.cancel);
            if b.cancel.clicked() {
                answer = Answer::Cancel;
            }
            if b.confirm.clicked() {
                answer = Answer::Confirm;
            }
        });
    if answer == Answer::Waiting && ui.input(|i| crate::keymap::pressed_in(i, "dialog.cancel")) {
        answer = Answer::Cancel;
    }
    if answer != Answer::Waiting {
        crate::views::forget_focus(ui.ctx(), id);
    }
    answer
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

/// Write `folders` to `path` as ClipCraft's JSON export (read back by `importer`), each picture
/// snippet with its picture (#120). The store is locked only to build the file, not to write it.
pub(crate) fn export_to(
    path: &std::path::Path,
    store: &std::sync::Mutex<crate::store::Store>,
    folders: &[Folder],
) -> std::io::Result<()> {
    let bytes = crate::importer::export_json(&store.lock_or_recover(), folders)?;
    crate::private::write(path, bytes)
}

/// A file name for exporting `name` ("Replies.json"), without characters a file system refuses.
fn export_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.');
    if clean.is_empty() {
        "snippets.json".into()
    } else {
        format!("{clean}.json")
    }
}

/// Which list the header and the pop-over are about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    All,
    Folder(u64),
}

/// What the Folder pop-over asked for this frame.
#[derive(Default)]
struct PopoverOut {
    toast: Option<(ToastKind, String, Option<String>)>,
    hotkeys_changed: bool,
    deleted: bool,
    /// Close the pop-over (a sub-folder was made: the new one is in view).
    close: bool,
}

#[cfg(test)]
thread_local! {
    /// File dialogs Import… / Export… would have opened (tests only, where none ever opens).
    pub(crate) static FILE_DIALOGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Tests never open a real file dialog: they count the ask and get no file, so a broken guard
/// fails a test instead of hanging it on a dialog.
#[cfg(test)]
pub(crate) fn no_file_dialog_in_tests() -> bool {
    FILE_DIALOGS.with(|n| n.set(n.get() + 1));
    true
}

#[cfg(not(test))]
pub(crate) fn no_file_dialog_in_tests() -> bool {
    false
}

/// The question before an imported file's shortcuts are turned on, as the list of them a
/// system dialog shows. Up to `SHOWN` lines, then "and N more".
fn turn_on_question(offered: &[crate::importer::OfferedShortcut]) -> String {
    const SHOWN: usize = 8;
    let mut lines: Vec<String> = offered
        .iter()
        .take(SHOWN)
        .map(|o| {
            format!(
                "{} — {}",
                crate::platform::pretty_hotkey(&o.hotkey),
                o.label
            )
        })
        .collect();
    if offered.len() > SHOWN {
        lines.push(crate::i18n::tf("and {} more", &[&(offered.len() - SHOWN)]));
    }
    format!(
        "{}\n\n{}",
        lines.join("\n"),
        t(
            "They will work in every app. Turn them on only if you trust where the file came from (your own backup, for example)."
        ),
    )
}

/// Ask, in a system dialog, whether to turn on the shortcuts an imported file came with.
/// Return / Enter, Esc and closing the dialog all keep them off; turning them on (restoring
/// one's own backup) is a single click.
#[cfg(not(test))]
pub(crate) fn ask_turn_on_shortcuts(offered: &[crate::importer::OfferedShortcut]) -> bool {
    let title = crate::i18n::tn(
        offered.len(),
        "Turn on the {} shortcut that came with this file?",
        "Turn on the {} shortcuts that came with this file?",
    );
    ask_default_no(
        &title,
        &turn_on_question(offered),
        t("Keep them off"),
        t("Turn them on"),
    )
}

/// A warning question whose default button is `no`; true only for a click on `yes`. rfd's
/// Yes/No makes Yes the default everywhere, so each system gets its own call.
#[cfg(all(not(test), target_os = "macos"))]
fn ask_default_no(title: &str, text: &str, no: &str, yes: &str) -> bool {
    // The first button is the default one (Return), and an alert without a "Cancel" button
    // ignores Esc.
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(no.into(), yes.into()))
        .show()
        == rfd::MessageDialogResult::Custom(yes.into())
}

/// Windows: the system's own Yes / No box (its labels are in the system's language), with No
/// as the default button.
#[cfg(all(not(test), target_os = "windows"))]
#[allow(unsafe_code, reason = "MessageBoxW (windows-sys)")]
fn ask_default_no(title: &str, text: &str, _no: &str, _yes: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    };
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(title));
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call; no owner
    // window is passed.
    let answer = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    };
    answer == IDYES
}

/// Linux: zenity, which rfd uses for its message boxes too, with "keep off" as the default
/// button. If zenity is missing the answer is no.
#[cfg(all(not(test), not(any(target_os = "macos", target_os = "windows"))))]
fn ask_default_no(title: &str, text: &str, no: &str, yes: &str) -> bool {
    std::process::Command::new("zenity")
        .args(["--no-markup", "--question", "--default-cancel", "--title"])
        .arg(title)
        .arg("--text")
        .arg(text)
        .arg("--ok-label")
        .arg(yes)
        .arg("--cancel-label")
        .arg(no)
        .status()
        .is_ok_and(|s| s.success())
}

/// Tests never open a dialog: the answer is no.
#[cfg(test)]
pub(crate) fn ask_turn_on_shortcuts(_: &[crate::importer::OfferedShortcut]) -> bool {
    false
}

impl ShelfApp {
    pub(crate) fn snippets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (folders, general_hotkey, auto_paste) = {
            let s = self.store.lock_or_recover();
            (
                s.folders.clone(),
                s.settings.hotkey_snippets.clone(),
                s.settings.auto_paste,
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
        let pop_open = popover_open(ctx);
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
        let (mut paste_as_many, mut paste_as_one) = (false, false);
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
                    paste_as_one |= out.paste_as;
                    delete_snippet = delete_snippet.or(out.delete);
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
        } else if paste_as_one && let Some((_, sn)) = &selected {
            self.open_transform_chooser(ctx, crate::transform_ui::Target::Snippets(vec![sn.id]));
        }
        if let Some(how) = use_multi {
            let order = self.snippets.picks.ids().to_vec();
            self.use_snippets_joined(ctx, &order, how);
        } else if let Some((id, how)) = use_now {
            self.pick(ctx, Pick::Snippet(id), how);
        }
    }

    /// Dragging a snippet row (or the picked ones as a block) with `reorder::DragState`: the
    /// folder under the pointer in the sidebar takes it at the end (but not the folder it is
    /// in); inside the list it goes where the pointer is, if reordering works here (#249).
    /// Returns what to move, if a drag was dropped.
    fn drag_step(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[(u64, Rect)],
        can_reorder: bool,
    ) -> Option<MoveCmd> {
        use crate::reorder::{DragView, Dropped};
        let targets = crate::shell::folder_drop_rects(ui.ctx());
        let store = self.store.clone();
        let title = move |id: u64| {
            store
                .lock_or_recover()
                .snippet(id)
                .map(|(_, sn)| sn.title.clone())
                .unwrap_or_default()
        };
        let view = DragView {
            rows,
            skipped_above: 0,
            can_reorder,
            reason: "Open a folder and clear the search to reorder",
            targets: &targets,
            title: &title,
            count_badge: true,
        };
        let order: Vec<u64> = rows.iter().map(|r| r.0).collect();
        let (picks, sel) = (&mut self.snippets.picks, &mut self.snippets.sel_snippet);
        let mut ids_for = |id: u64| {
            if picks.is_multi() && picks.contains(id) {
                picks.in_list_order(&order)
            } else {
                picks.collapse(id);
                *sel = Some(id);
                vec![id]
            }
        };
        let dropped = self.snippets.dnd.step(ui, &view, &mut ids_for)?;
        match dropped {
            Dropped::Within(ids, index) => {
                Some(MoveCmd::Within(ids, crate::reorder::MoveTo::Index(index)))
            }
            Dropped::OnTarget(ids, fid) => {
                let inside = !self.snippets.all && self.snippets.sel_folder == Some(fid);
                (!inside).then_some(MoveCmd::ToFolder(ids, fid))
            }
        }
    }

    /// The panel on the right while several snippets are picked: how many, in the order they
    /// will be pasted, Paste / Copy only, Clear selection and Delete (one question for all).
    fn multi_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rows: &[(u64, String)],
        folders: &[Folder],
        auto_paste: bool,
    ) -> MultiOut {
        let pal = th::pal(ctx);
        let mut out = MultiOut::default();
        let count = tf("{} snippets selected", &[&rows.len()]);
        let head = ui.label(
            RichText::new(&count)
                .font(th::font_at(ctx, Step::Heading, Weight::SemiBold))
                .color(pal.text_primary),
        );
        head.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &count));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                out.use_how = Some(how);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let asking = self.snippets.confirm_delete_multi;
                if delete_button(ui, "Delete snippets", asking)
                    .hint_action("list.delete")
                    .clicked()
                {
                    self.snippets.confirm_delete_multi = !asking;
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if w::button_icon(ui, Kind::Secondary, Some(Icon::Paste), "Paste as…")
                .hint_action("paste.as")
                .on_hover_text(t(
                    "Paste them together, changed: trimmed, one line, case, quoted…",
                ))
                .clicked()
            {
                out.paste_as = true;
            }
        });
        if self.snippets.confirm_delete_multi {
            ui.add_space(8.0);
            let question = tf(
                "Delete these {} snippets? You can undo it for a few seconds.",
                &[&rows.len()],
            );
            match confirm_in_place(
                ui,
                egui::Id::unique("delete-snippets"),
                &question,
                t("Delete snippets"),
            ) {
                Answer::Confirm => out.delete = true,
                Answer::Cancel => self.snippets.confirm_delete_multi = false,
                Answer::Waiting => {}
            }
        }
        ui.add_space(8.0);
        if w::button(ui, Kind::Secondary, "Clear selection")
            .hint_action("dialog.cancel")
            .clicked()
        {
            out.clear = true;
        }
        ui.add_space(8.0);
        field_label(ui, t("Move to folder"));
        th::field_scope(ui, |ui| {
            let combo = egui::ComboBox::from_id_salt("picks-folder")
                .selected_text(t("Choose a folder"))
                .width(220.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .icon(w::select_chevron)
                .show_ui(ui, |ui| {
                    for f in folders {
                        if ui
                            .selectable_label(false, crate::folder_tree::pick_label(folders, f.id))
                            .clicked()
                        {
                            out.move_to = Some(f.id);
                        }
                    }
                });
            w::name_control(combo.response, Some(t("Move to folder")));
        });
        ui.add_space(8.0);
        let sep = self.store.lock_or_recover().settings.join_separator;
        help_line(
            ui,
            &tf(
                "Pasted in this order, one after another. Between them: {}. Change it in Settings.",
                &[&t(sep.label())],
            ),
        );
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("snippet-picks")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (n, (_, title)) in rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        paint_pick_badge(ui.painter(), r.center(), n + 1, &pal);
                        let title = if title.trim().is_empty() {
                            t("Untitled")
                        } else {
                            title.as_str()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .font(th::font_at(ctx, Step::Body, Weight::Regular))
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                    });
                }
            });
        out
    }

    /// Check pictures only: open the Folder pop-over (`CLIPCRAFT_OPEN_POPOVER=folder`, or
    /// `folder-recording` with its recorder listening) or an in-place confirmation
    /// (`CLIPCRAFT_CONFIRM=delete-folder|delete-snippet`), once.
    fn snippet_hooks(&mut self, ctx: &egui::Context, folders: &[Folder]) {
        if self.screenshot.is_none()
            || ctx.data(|d| d.get_temp::<bool>(hooks_key()).unwrap_or(false))
        {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(hooks_key(), true));
        let var = crate::hooks::var;
        let folder = if self.snippets.all {
            None
        } else {
            self.snippets
                .sel_folder
                .filter(|id| folders.iter().any(|f| f.id == *id))
        };
        // CLIPCRAFT_FOLDER=3 (the 3rd folder of the list, in the sidebar's order) or `all`.
        if let Some(v) = var("CLIPCRAFT_FOLDER") {
            if v == "all" {
                self.snippets.all = true;
            } else if let Some(f) = v
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| folders.get(i))
            {
                self.snippets.all = false;
                self.snippets.sel_folder = Some(f.id);
                self.snippets.sel_snippet = f.snippets.first().map(|sn| sn.id);
            }
        }
        match var("CLIPCRAFT_OPEN_POPOVER").as_deref() {
            Some("folder") => set_popover_open(ctx, true),
            Some("folder-recording") => {
                set_popover_open(ctx, true);
                self.recorder.key =
                    Some(folder.map_or(RecKey::Action(HotAction::Snippets), RecKey::Folder));
                self.recorder.alive = true;
            }
            _ => {}
        }
        // CLIPCRAFT_PICK=3,1,2: those rows of the list (counted from 1) are picked, in that order.
        if let Some(list) = var("CLIPCRAFT_PICK") {
            let rows: Vec<u64> = folders
                .iter()
                .filter(|f| self.snippets.all || Some(f.id) == self.snippets.sel_folder)
                .flat_map(|f| f.snippets.iter().map(|sn| sn.id))
                .collect();
            for n in list
                .split(',')
                .filter_map(|n| n.trim().parse::<usize>().ok())
            {
                if let Some(id) = n.checked_sub(1).and_then(|i| rows.get(i)) {
                    self.snippets.picks.toggle(*id, None);
                    self.snippets.sel_snippet = Some(*id);
                }
            }
        }
        // CLIPCRAFT_DRAG=2,4: the 2nd row is held in a drag, with the drop line before the 4th
        // (the second number is optional: the end of the list).
        if let Some(v) = var("CLIPCRAFT_DRAG") {
            let mut n = v.split(',').filter_map(|n| n.trim().parse::<usize>().ok());
            let rows: Vec<u64> = folders
                .iter()
                .filter(|f| self.snippets.all || Some(f.id) == self.snippets.sel_folder)
                .flat_map(|f| f.snippets.iter().map(|sn| sn.id))
                .collect();
            if let Some(id) = n
                .next()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| rows.get(i))
            {
                self.snippets.sel_snippet = Some(*id);
                self.snippets.dnd.drag = Some(crate::reorder::Drag {
                    ids: vec![*id],
                    grab: vec2(60.0, 15.0),
                    cancelled: false,
                    hook_gap: Some(n.next().map_or(rows.len(), |g| g.saturating_sub(1))),
                });
            }
        }
        match var("CLIPCRAFT_CONFIRM").as_deref() {
            Some("delete-folder") if folder.is_some() => {
                set_popover_open(ctx, true);
                self.snippets.confirm_delete_folder = folder;
            }
            Some("delete-snippet") => {
                self.snippets.confirm_delete_snippet = self.snippets.sel_snippet;
            }
            _ => {}
        }
    }

    /// The "···" button of the list header (also in the narrow header).
    fn more_button(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let on = popover_open(ui.ctx());
        crate::tour_ui::TourAnchor::tour_anchor(
            w::icon_button_with(ui, Icon::More, "Folder options", on, false),
            crate::tour_ui::Anchor::FolderMenu,
        )
    }

    /// Import a ClipCraft .json or a Clipy .xml export. From a folder's pop-over (`into`) the
    /// snippets go into that folder; otherwise folders merge by name. Snippets already there are
    /// skipped, and the file's shortcuts wait for a yes (`import_from`).
    pub(crate) fn import_snippets(
        &mut self,
        into: Option<&Folder>,
    ) -> Option<(ToastKind, String, Option<String>)> {
        if self.practising() || self.tours.acting {
            return Some(crate::practice::blocked_toast());
        }
        if no_file_dialog_in_tests() {
            return None;
        }
        let path = rfd::FileDialog::new()
            .add_filter("Snippets", &["json", "xml"])
            .pick_file()?;
        // ClipCraft's own export, or Clipy's (Edit Snippets → Export).
        Some(
            match self.import_from(&path, into.map(|f| f.id), ask_turn_on_shortcuts) {
                Ok(r) => (
                    ToastKind::Success,
                    crate::importer::imported_message(&r, into.map(|f| f.name.as_str())),
                    None,
                ),
                Err(e) => (
                    ToastKind::Error,
                    t("Couldn't import that file.").to_string(),
                    Some(e.to_string()),
                ),
            },
        )
    }

    /// Read and merge a snippets file (every import goes through here: the Snippets screen and
    /// the welcome). The shortcuts that came with it are never set on their own: `ask` is shown
    /// the usable ones (a single question, so restoring one's own backup stays one click) and
    /// only a yes turns them on; the rest stay empty, and the message says so.
    pub(crate) fn import_from(
        &mut self,
        path: &std::path::Path,
        into: Option<u64>,
        ask: impl FnOnce(&[crate::importer::OfferedShortcut]) -> bool,
    ) -> Result<crate::importer::Imported, crate::importer::ImportError> {
        let found = crate::importer::read_snippets_file(path)?;
        let mut r = crate::importer::merge_folders(&mut self.store.lock_or_recover(), found, into);
        if !r.offered.is_empty() && ask(&r.offered) {
            r.turned_on =
                crate::importer::turn_on_shortcuts(&mut self.store.lock_or_recover(), &r.offered);
            self.apply_hotkeys();
        }
        Ok(r)
    }

    /// Export `folders` to a file the person chooses.
    pub(crate) fn export_snippets(
        &mut self,
        folders: &[Folder],
        file_name: &str,
    ) -> Option<(ToastKind, String, Option<String>)> {
        if self.practising() || self.tours.acting {
            return Some(crate::practice::blocked_toast());
        }
        if no_file_dialog_in_tests() {
            return None;
        }
        let path = rfd::FileDialog::new()
            .set_file_name(file_name)
            .save_file()?;
        let done = export_to(&path, &self.store, folders);
        Some(match done {
            Ok(()) => (ToastKind::Success, t("Snippets exported").to_string(), None),
            Err(e) => (
                ToastKind::Error,
                t("Couldn't export the snippets. Try another folder.").to_string(),
                Some(e.to_string()),
            ),
        })
    }

    /// Commit the folder name typed in the pop-over to the folder it was typed for (an empty
    /// name keeps the old one). With `cancel` (Esc), the typed name is dropped instead.
    fn commit_folder_name(&mut self, ctx: &egui::Context, cancel: bool) {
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
    fn kept_name_notice(&mut self, ui: &mut egui::Ui) {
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
    fn folder_popover(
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
                    help_line(ui, t("Snippets that are in no folder."));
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
                    help_line(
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

    /// The editor panel (`02-01`, `02-02`, `02-10`): header, the action row (Paste · Copy only ·
    /// Delete, which asks in place), then the fields.
    #[allow(
        clippy::too_many_arguments,
        reason = "a drawing helper: each part comes from a different place in the caller"
    )]
    fn snippet_editor(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        folder: &Folder,
        sn: &Snippet,
        folders: &[Folder],
        auto_paste: bool,
        set_lang: &mut Option<(u64, Option<crate::code::Lang>)>,
        detect_lang: &mut Option<u64>,
        format_now: &mut Option<u64>,
    ) -> EditorOut {
        let pal = th::pal(ctx);
        let mut out = EditorOut::default();
        // Header: tile, title (Heading), the folder as a badge at the end.
        ui.horizontal(|ui| {
            ui.set_height(tok::CONTROL_H);
            ui.spacing_mut().item_spacing.x = 8.0;
            let (tile, _) = ui.allocate_exact_size(vec2(tok::TILE, tok::TILE), Sense::hover());
            let icon = if sn.image.is_some() {
                Icon::Image
            } else if sn.lang.is_some() {
                Icon::Code
            } else {
                Icon::Snippet
            };
            w::kind_tile(ui.painter(), tile, icon, TileKind::Neutral);
            // "Made by AI" (a snippet an AI tool made) goes beside the folder's badge, in words.
            let ai_text = sn.made_by_ai().then(|| t("Made by AI"));
            let caption = |text: &str| {
                ui.painter()
                    .layout_no_wrap(
                        text.to_string(),
                        th::font_at(ctx, Step::Caption, Weight::Medium),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
                    + 16.0
            };
            let badge_w = caption(&folder.name) + ai_text.map_or(0.0, |a| caption(a) + 8.0);
            let title = if sn.title.trim().is_empty() {
                t("Untitled")
            } else {
                sn.title.as_str()
            };
            let room = (ui.available_width() - badge_w.min(120.0) - 8.0).max(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(room, tok::CONTROL_H), Sense::hover());
            th::text_elided(
                ui.painter(),
                pos2(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                title,
                th::font_at(ctx, Step::Heading, Weight::SemiBold),
                pal.text_primary,
                room,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                w::badge(ui, &folder.name, w::BadgeKind::Neutral);
                if let Some(text) = ai_text {
                    w::badge(ui, text, w::BadgeKind::Accent);
                }
            });
        });
        if let Some(o) = sn.origin.as_ref().filter(|o| o.is_ai()) {
            let who = if o.client.trim().is_empty() {
                t("an AI tool").to_string()
            } else {
                o.client.clone()
            };
            let mut text = tf("Made by {} (an AI tool), {}.", &[&who, &shown_date(o.at)]);
            if o.edited {
                text = format!("{text} {}", t("You have edited it since."));
            }
            help_line(ui, &text);
        }
        ui.add_space(8.0);
        // Paste · Copy only · flexible space · Delete.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                out.use_now = Some((sn.id, how));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let asking = self.snippets.confirm_delete_snippet == Some(sn.id);
                if delete_button(ui, "Delete snippet", asking)
                    .hint_action("list.delete")
                    .clicked()
                {
                    self.snippets.confirm_delete_snippet = if asking { None } else { Some(sn.id) };
                }
                // Next to Delete: the text changed on its way out (#224).
                if sn.image.is_none()
                    && w::icon_button(ui, Icon::Paste, "Paste as…")
                        .on_hover_text(t("Paste it changed: trimmed, one line, case, quoted…"))
                        .clicked()
                {
                    out.paste_as = true;
                }
            });
        });
        if self.snippets.confirm_delete_snippet == Some(sn.id) {
            ui.add_space(8.0);
            // Deleting a snippet can be undone for a few seconds (the toast's Undo).
            match confirm_in_place(
                ui,
                egui::Id::unique(("delete-snippet", sn.id)),
                t("Delete this snippet? You can undo it for a few seconds."),
                t("Delete snippet"),
            ) {
                Answer::Confirm => out.delete = Some(sn.id),
                Answer::Cancel => self.snippets.confirm_delete_snippet = None,
                Answer::Waiting => {}
            }
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("snippet-edit").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 2, right: 2 + th::SCROLL_HANDLE_ROOM as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                field_label(ui, t("Title"));
                let mut title = sn.title.clone();
                let r = ui.add(th::field(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY)));
                name_field(&r, t("Title"));
                if r.changed() {
                    self.edit_snippet(sn.id, |x| {
                        x.title = title.clone();
                        x.mark_edited();
                    });
                }
                ui.add_space(4.0);
                // Its own shortcut: pastes this snippet straight away, from any app.
                field_label(ui, t("Shortcut to paste this snippet"));
                let mut hk = sn.hotkey.clone();
                let rec_w = (ui.available_width() - 2.0 * tok::CONTROL_H - 16.0).clamp(120.0, 260.0);
                let recorded = ui.scope(|ui| self.recorder.record_field(ui, RecKey::Snippet(sn.id), &mut hk, rec_w));
                recorded.response.tour_anchor(Anchor::SnippetShortcut);
                if recorded.inner {
                    self.edit_snippet(sn.id, |x| x.hotkey = hk.clone());
                    out.hotkeys_changed = true;
                }
                // "… is already used by another shortcut" (the Folder pop-over shows it while open).
                if let (Some(e), false) = (&self.hotkeys.error, popover_open(ctx)) {
                    w::status(ui, w::StatusKind::Danger, e);
                }
                ui.add_space(4.0);
                // Optional: what this snippet is for. Empty unless the person writes one.
                field_label(ui, t("Description"));
                let mut description = sn.description.clone();
                let r = ui.add(
                    egui::TextEdit::multiline(&mut description)
                        .hint_text(t("Optional — what this snippet is for"))
                        .desired_width(f32::INFINITY)
                        .margin(Margin::same(8))
                        .desired_rows(2),
                );
                name_field(&r, t("Description"));
                if r.changed() {
                    self.edit_snippet(sn.id, |x| {
                        x.description = description.clone();
                        x.mark_edited();
                    });
                }
                help_line(ui, t("In the quick pop-up it opens beside the list after you rest on the snippet for a moment."));
                ui.add_space(4.0);
                // Folder · Show as · Format (Format goes under them when the panel is narrow).
                let mut target = folder.id;
                let text = sn.image.is_none();
                let avail = ui.available_width();
                let fmt_w = ui.painter().layout_no_wrap(t("Format").to_string(), th::font_at(ctx, Step::Body, Weight::Medium), Color32::PLACEHOLDER).size().x + 24.0;
                // Each drop-down needs its text plus its chevron and padding (as egui lays it out).
                let lang_text = sn.lang.map_or(t("Plain text").to_string(), |l| l.name().to_string());
                let text_w = |s: &str| ui.painter().layout_no_wrap(s.to_string(), th::font_at(ctx, Step::Body, Weight::Regular), Color32::PLACEHOLDER).size().x;
                let sp = ui.spacing();
                let need = text_w(&folder.name).min(140.0).max(text_w(&lang_text)) + 2.0 * sp.button_padding.x + sp.icon_spacing + sp.icon_width + 6.0;
                let inline_fmt = text && (avail - fmt_w - 16.0) / 2.0 >= need;
                let sel_w = match (text, inline_fmt) {
                    (false, _) => avail,
                    (true, true) => (avail - fmt_w - 16.0) / 2.0,
                    (true, false) => (avail - 8.0) / 2.0,
                };
                // The combo boxes' outer width; a longer text is cut with "…", never wrapped.
                let combo_w = (sel_w - 4.0).max(40.0);
                let mut format_button = |ui: &mut egui::Ui| {
                    let tip = sn.lang.map_or("Turn it into code first (Show as code)", |l| l.formatter_note());
                    let r = ui.add_enabled_ui(sn.lang.is_some(), |ui| w::button(ui, Kind::Secondary, "Format")).inner;
                    let r = r.hint_action("history.format").on_hover_text(t(tip)).on_disabled_hover_text(t(tip));
                    if r.clicked() {
                        *format_now = Some(sn.id);
                    }
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.allocate_ui_with_layout(vec2(sel_w, 60.0), Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        field_label(ui, t("Folder"));
                        th::field_scope(ui, |ui| {
                            let r = egui::ComboBox::from_id_salt("snippet-folder").selected_text(folder.name.clone()).width(combo_w).wrap_mode(egui::TextWrapMode::Truncate).icon(w::select_chevron).show_ui(ui, |ui| {
                                for f in folders {
                                    ui.selectable_value(&mut target, f.id, crate::folder_tree::pick_label(folders, f.id));
                                }
                            });
                            w::name_control(r.response, Some(t("Folder")));
                        });
                    });
                    if text {
                        ui.allocate_ui_with_layout(vec2(sel_w, 60.0), Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            field_label(ui, t("Show as"));
                            let current = match sn.lang {
                                Some(l) => l.name().to_string(),
                                None => t("Plain text").to_string(),
                            };
                            let combo = th::field_scope(ui, |ui| {
                                egui::ComboBox::from_id_salt("snippet-lang").selected_text(current).width(combo_w).wrap_mode(egui::TextWrapMode::Truncate).height(260.0).icon(w::select_chevron).show_ui(ui, |ui| {
                                    if ui.selectable_label(sn.lang.is_none(), t("Plain text")).clicked() {
                                        *set_lang = Some((sn.id, None));
                                    }
                                    if ui.selectable_label(false, t("Detect automatically")).clicked() {
                                        *detect_lang = Some(sn.id);
                                    }
                                    ui.separator();
                                    for l in crate::code::Lang::ALL {
                                        if ui.selectable_label(sn.lang == Some(l), l.name()).clicked() {
                                            *set_lang = Some((sn.id, Some(l)));
                                        }
                                    }
                                })
                            });
                            w::name_control(combo.response, Some(t("Show as"))).hint_action("history.code").on_hover_text(t("Show this text with code colors in the language you choose. The text itself doesn't change."));
                        });
                    }
                    if inline_fmt {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            field_label(ui, " ");
                            format_button(ui);
                        });
                    }
                });
                if text && !inline_fmt {
                    format_button(ui);
                }
                if target != folder.id {
                    self.move_snippet(sn.id, target);
                    if !self.snippets.all {
                        self.snippets.sel_folder = Some(target);
                    }
                }
                match sn.image {
                    Some((pw, ph)) => {
                        if let Some(tex) = self.media.texture(ctx, &self.store, sn.id) {
                            let sz = tex.size_vec2();
                            let s = (ui.available_width() / sz.x).min(1.0);
                            ui.image((tex.id(), sz * s));
                        }
                        help_line(ui, &tf("{} × {} pixels", &[&pw, &ph]));
                    }
                    None => {
                        let mut content = sn.content.clone();
                        let edit_id = egui::Id::unique(("snippet-content", sn.id));
                        let mut edit = egui::TextEdit::multiline(&mut content)
                            .id(edit_id)
                            .desired_width(f32::INFINITY)
                            .desired_rows(6)
                            .margin(Margin::same(8))
                            .font(if sn.lang.is_some() { egui::TextStyle::Monospace } else { egui::TextStyle::Body });
                        // Code is colored as you type.
                        let lang = sn.lang;
                        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                            let job = crate::code::highlight(buf.as_str(), lang.unwrap_or(crate::code::Lang::Markdown), &pal, 13.0, wrap);
                            ui.fonts_mut(|f| f.layout_job(job))
                        };
                        if lang.is_some() {
                            edit = edit.layouter(&mut layouter);
                        }
                        let r = ui.add(edit);
                        name_field(&r, t("Text"));
                        if r.changed() {
                            self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                        }
                        // Placeholders: each chip puts its placeholder where the cursor was (at
                        // the end if the text was never clicked), #48.
                        let chips = ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                            ui.allocate_exact_size(vec2(0.0, tok::CONTROL_H), Sense::hover());
                            ui.label(RichText::new(t("Insert")).font(th::font_at(ctx, Step::Label, Weight::Regular)).color(pal.text_secondary));
                            for (ph, tip) in [
                                ("{date}", t("Today's date when the snippet is pasted, like 2026-11-25")),
                                ("{time}", t("The time when the snippet is pasted, like 14:05")),
                                ("{clipboard}", t("What is on the clipboard when the snippet is pasted")),
                                ("{selection}", t("The text selected in the app you were in, read when the snippet is pasted. Empty when nothing is selected.")),
                                ("{date:long}", t("The date written out, like 25 November 2026. Also {date:short} and {date:iso}. Move it with an offset: {date+7d} is a week from now, {time+2h} is two hours from now.")),
                                ("{ask:Name}", t("Asks for a value before pasting. Replace Name with the label you want; a label used twice is asked once.")),
                                ("{cursor}", t("After pasting, the cursor goes back to this point. Needs permission to paste for you; a few apps ignore it.")),
                            ] {
                                if w::chip(ui, ph, false).on_hover_text(tip).clicked() {
                                    let mut state = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                                    let at = state.cursor.char_range().map(|r| r.primary.index.0).unwrap_or(usize::MAX);
                                    let end = insert_placeholder(&mut content, at, ph);
                                    self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                                    self.tours.observe(crate::tours::TourEvent::PlaceholderInserted);
                                    // `{ask:Name}`: "Name" is selected, ready to be typed over.
                                    let range = if ph.starts_with("{ask:") {
                                        let (from, to) = (end - (ph.chars().count() - "{ask:".chars().count()), end - 1);
                                        egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(to))
                                    } else {
                                        egui::text::CCursorRange::one(egui::text::CCursor::new(end))
                                    };
                                    state.cursor.set_char_range(Some(range));
                                    state.store(ui.ctx(), edit_id);
                                    ui.ctx().memory_mut(|m| m.request_focus(edit_id));
                                }
                            }
                        });
                        chips.response.tour_anchor(Anchor::SnippetInsert);
                    }
                }
                if sn.uses > 0 {
                    help_line(ui, &format!("{}: {}", t("Used"), tf("{} times", &[&sn.uses])));
                }
                // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                crate::shell::pad_for_strip(ui);
            });
        });
        out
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

    /// Make a text snippet in the folder in view (the first one under All snippets) and select
    /// it (⌘N, "New snippet").
    pub(crate) fn new_snippet(&mut self) {
        let folder = if self.snippets.all {
            None
        } else {
            self.snippets.sel_folder
        };
        let mut s = self.store.lock_or_recover();
        let id = s.add_text_snippet(folder, t("New snippet"), "");
        let fid = s.snippet(id).map(|(f, _)| f.id);
        drop(s);
        self.snippets.search.clear();
        self.snippets.sel_snippet = Some(id);
        if !self.snippets.all {
            self.snippets.sel_folder = fid;
        }
        self.tours.observe(crate::tours::TourEvent::SnippetCreated);
    }

    fn edit_snippet(&mut self, id: u64, f: impl FnOnce(&mut Snippet)) {
        let mut s = self.store.lock_or_recover();
        if let Some(sn) = s
            .folders
            .iter_mut()
            .flat_map(|x| x.snippets.iter_mut())
            .find(|x| x.id == id)
        {
            f(sn);
        }
        s.touch();
    }

    pub(crate) fn edit_folder(&mut self, id: u64, f: impl FnOnce(&mut Folder)) {
        let mut s = self.store.lock_or_recover();
        if let Some(x) = s.folders.iter_mut().find(|x| x.id == id) {
            f(x);
        }
        s.touch();
    }

    fn move_snippet(&mut self, id: u64, to_folder: u64) {
        let mut s = self.store.lock_or_recover();
        let mut taken = None;
        for f in &mut s.folders {
            if let Some(pos) = f.snippets.iter().position(|x| x.id == id) {
                taken = Some(f.snippets.remove(pos));
            }
        }
        if let (Some(sn), Some(f)) = (taken, s.folders.iter_mut().find(|f| f.id == to_folder)) {
            f.snippets.push(sn);
        }
        s.touch();
    }

    /// One snippet row (spec §4.3): `widgets::list_row` with the number, a tile (the picture
    /// itself for a picture snippet), the title ("Folder › Title" in All snippets), the first
    /// line of its text in `text_tertiary` where there is room, its language badge, and its own
    /// shortcut in the time slot. Read by its title.
    fn snippet_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        sn: &Snippet,
        num: usize,
        look: RowLook,
        folder: Option<&str>,
    ) -> egui::Response {
        let RowLook {
            selected,
            outlined,
            rank,
            can_move,
            dragged,
        } = look;
        let pal = th::pal(ctx);
        let title = if sn.title.trim().is_empty() {
            t("Untitled")
        } else {
            sn.title.as_str()
        };
        let title = match folder {
            Some(f) => format!("{f} › {title}"),
            None => title.to_string(),
        };
        let icon = if sn.image.is_some() {
            Icon::Image
        } else if sn.lang.is_some() {
            Icon::Code
        } else {
            Icon::Snippet
        };
        let hotkey = (!sn.hotkey.is_empty()).then(|| crate::platform::pretty_hotkey(&sn.hotkey));
        let tag = sn.lang.map(super::code::Lang::tag);
        // Practice mode's sample snippets say so (docs/specs/tours.md §5.6).
        let sample = self.is_sample(sn.id);
        // A snippet an AI tool made says so in words (not by colour): "AI", before its language.
        let made_by_ai = sn.made_by_ai();
        let ai_tag = made_by_ai.then(|| match tag {
            Some(lang) => format!("{} · {lang}", t("AI")),
            None => t("AI").to_string(),
        });
        let tag = if sample {
            Some(t("Sample"))
        } else {
            ai_tag.as_deref().or(tag)
        };
        let spoken = if sample {
            tf("{}, sample", &[&title])
        } else if made_by_ai {
            tf("{}, made by AI", &[&title])
        } else {
            title.clone()
        };
        let spoken = match rank {
            Some((n, of)) => tf("{}, {} of {} selected", &[&spoken, &n, &of]),
            None => spoken,
        };
        let resp = w::list_row_named_dragging(
            ui,
            &RowSpec {
                index: Some(num),
                icon,
                tile: TileKind::Neutral,
                title: &title,
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: tag,
                pinned: false,
                time: hotkey.as_deref(),
                temporary: false,
                selected,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
            &spoken,
        );
        let rect = resp.rect;
        let cy = rect.center().y;
        let tile = Rect::from_min_size(
            pos2(
                rect.left() + 4.0 + tok::ROW_BAR.0 + 4.0 + tok::ROW_INDEX_W + 8.0,
                cy - tok::TILE / 2.0,
            ),
            vec2(tok::TILE, tok::TILE),
        );
        let p = ui.painter_at(rect);
        if dragged {
            // The row that is being dragged stays behind, faded.
            p.rect_filled(
                rect,
                CornerRadius::same(th::control_radius()),
                th::alpha(pal.window, 150),
            );
        }
        if outlined {
            // The focus row while others are picked: outlined, not filled.
            p.rect_stroke(
                rect,
                CornerRadius::same(th::control_radius()),
                Stroke::new(1.0, pal.accent_fill),
                egui::StrokeKind::Inside,
            );
        }
        // A picture snippet shows the picture in its tile.
        if sn.image.is_some()
            && let Some(tex) = self.media.texture(ctx, &self.store, sn.id)
        {
            let sz = tex.size_vec2();
            let s = (tile.width() / sz.x).max(tile.height() / sz.y);
            let full = Rect::from_center_size(tile.center(), sz * s);
            ui.painter_at(tile).image(
                tex.id(),
                full,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                tile,
                CornerRadius::same(th::control_radius()),
                Stroke::new(1.0, pal.border_subtle),
                egui::StrokeKind::Inside,
            );
        }
        // Then the first line of the text after the title, where there is room.
        let line = sn
            .content
            .trim()
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        if sn.image.is_none() && !line.is_empty() && line != title {
            let body = th::font_at(ctx, Step::Body, Weight::Regular);
            let title_x = tile.right() + 8.0;
            let mut right = rect.right() - 8.0 - tok::ROW_TIME_W - 8.0 - tok::ROW_PIN_W - 8.0;
            if let Some(tag) = tag {
                right -=
                    p.layout_no_wrap(
                        tag.to_string(),
                        th::font_at(ctx, Step::Caption, Weight::Medium),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x + 16.0
                        + 8.0;
            }
            let title_w = p
                .layout_no_wrap(title.clone(), body, Color32::PLACEHOLDER)
                .size()
                .x;
            let x = title_x + title_w + 8.0;
            if right - x > 24.0 {
                th::text_elided(
                    &p,
                    pos2(x, cy),
                    Align2::LEFT_CENTER,
                    line,
                    th::font_at(ctx, Step::Label, Weight::Regular),
                    pal.text_tertiary,
                    right - x,
                );
            }
        }
        if let Some((n, _)) = rank {
            // The pick order over the tile: 1, 2, 3…
            paint_pick_badge(&p, tile.center(), n, &pal);
        }
        if let Some(keys) = crate::keymap::quick(num) {
            th::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &keys);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        // The drag handle (⋮⋮) shows while the pointer is on the row; dimmer, with its reason on
        // hover, where reordering is off. It doesn't change the row's layout.
        let hand = Rect::from_min_size(rect.left_top(), vec2(18.0, rect.height()));
        let over_handle = ui.rect_contains_pointer(hand) && resp.hovered();
        if resp.hovered() || resp.has_focus() {
            let color = if can_move {
                pal.text_secondary
            } else {
                th::alpha(pal.text_tertiary, 110)
            };
            for dy in [-4.0, 0.0, 4.0] {
                for dx in [-1.8, 1.8] {
                    p.circle_filled(pos2(rect.left() + 12.0 + dx, cy + dy), 1.1, color);
                }
            }
        }
        if over_handle {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let resp = if over_handle && !can_move {
            resp.on_hover_text_at_pointer(t("Open a folder and clear the search to reorder"))
        } else {
            resp
        };
        if can_move {
            // A screen reader hears that the row can be moved, and how.
            resp.ctx.accesskit_node_builder(resp.id, |n| {
                n.set_description(crate::i18n::tf(
                    "Can be moved: drag it, or press {} or {}",
                    &[
                        &crate::keymap::key_or_none("list.reorder_up"),
                        &crate::keymap::key_or_none("list.reorder_down"),
                    ],
                ));
            });
        }
        // Resting the pointer on a row shows its description here too.
        if sn.description.trim().is_empty() {
            resp
        } else {
            resp.on_hover_text(sn.description.trim())
        }
    }
}

/// How a snippet row is drawn besides its snippet.
#[derive(Clone, Copy)]
struct RowLook {
    /// Filled: picked, or the focus row when nothing is picked.
    selected: bool,
    /// The focus row while others are picked: only outlined.
    outlined: bool,
    /// The place in the pick order, and how many are picked.
    rank: Option<(usize, usize)>,
    /// Reordering works here (it doesn't in All, or while searching).
    can_move: bool,
    /// The row is being dragged.
    dragged: bool,
}

/// The right-click menu's moves: up, down, top, bottom (only where `can_reorder`) and "Move to
/// folder ▸" (anywhere). `block` is the snippet, or the picked ones; `current` its folder.
fn move_menu(
    ui: &mut egui::Ui,
    block: &[u64],
    folders: &[Folder],
    current: u64,
    can_reorder: bool,
) -> Option<MoveCmd> {
    let mut cmd = crate::reorder::order_menu(
        ui,
        can_reorder,
        "Open a folder and clear the search to reorder",
    )
    .map(|to| MoveCmd::Within(block.to_vec(), to));
    let sub = w::menu_item(
        ui,
        Some(Icon::Folder),
        "Move to folder",
        None,
        w::MenuFlags {
            submenu: true,
            ..Default::default()
        },
    );
    egui::containers::menu::SubMenu::new().show(ui, &sub, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_width(200.0);
        w::menu_header(ui, "Choose a folder");
        for f in folders.iter().filter(|f| f.id != current) {
            if w::menu_item(
                ui,
                Some(Icon::Folder),
                &crate::folder_tree::pick_label(folders, f.id),
                None,
                w::MenuFlags::default(),
            )
            .clicked()
            {
                cmd = Some(MoveCmd::ToFolder(block.to_vec(), f.id));
                ui.close();
            }
        }
    });
    cmd
}

/// Is `id` one of several picked snippets?
fn picked_multi(st: &SnippetsState, id: u64) -> bool {
    st.picks.is_multi() && st.picks.contains(id)
}

/// The number badge of a picked snippet: its place in the order it will be pasted.
pub(crate) fn paint_pick_badge(p: &egui::Painter, center: egui::Pos2, n: usize, pal: &th::Pal) {
    p.circle_filled(center, 10.0, pal.accent_fill);
    p.text(
        center,
        Align2::CENTER_CENTER,
        n.to_string(),
        egui::FontId::proportional(12.0),
        pal.accent_on_fill,
    );
}

/// What the panel for several snippets asked for this frame.
#[derive(Default)]
struct MultiOut {
    use_how: Option<How>,
    clear: bool,
    delete: bool,
    move_to: Option<u64>,
    /// "Paste as…": open the chooser for the picked snippets (#224).
    paste_as: bool,
}

/// What the editor asked for this frame.
#[derive(Default)]
struct EditorOut {
    use_now: Option<(u64, How)>,
    /// "Paste as…" for this snippet (#224).
    paste_as: bool,
    delete: Option<u64>,
    hotkeys_changed: bool,
}

/// Does a snippet match the search? Its title, its text, its description, or its language.
pub(crate) fn snippet_matches(sn: &Snippet, query: &crate::search::Query) -> bool {
    let q = query.raw();
    q.is_empty()
        || query.matches(&sn.title)
        || query.matches(&sn.content)
        || (!sn.description.is_empty() && query.matches(&sn.description))
        || sn.lang.is_some_and(|l| {
            let ql = q.to_lowercase();
            l.name().to_lowercase() == ql || l.tag() == ql || ql == "code"
        })
}

/// The width of the "New snippet" button.
fn new_snippet_width(ui: &egui::Ui) -> f32 {
    let g = ui.painter().layout_no_wrap(
        t("New snippet").to_string(),
        th::font_at(ui.ctx(), Step::Body, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    12.0 + 24.0 + g.size().x + 12.0
}

/// Put `placeholder` into `text` at character `at` (the end when `at` is past it). Returns the
/// character index just after it, where the cursor goes.
fn insert_placeholder(text: &mut String, at: usize, placeholder: &str) -> usize {
    let at = at.min(text.chars().count());
    let byte = text
        .char_indices()
        .nth(at)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    text.insert_str(byte, placeholder);
    at + placeholder.chars().count()
}

#[cfg(test)]
mod placeholder_tests {
    /// #48: a placeholder button inserts at the cursor, counting characters, not bytes.
    #[test]
    fn placeholders_go_in_at_the_cursor() {
        let mut s = String::from("Olá, até logo");
        assert_eq!(super::insert_placeholder(&mut s, 4, " {date}"), 11);
        assert_eq!(s, "Olá, {date} até logo");
        let mut s = String::from("Hi");
        assert_eq!(super::insert_placeholder(&mut s, usize::MAX, "{time}"), 8);
        assert_eq!(s, "Hi{time}");
        let mut s = String::new();
        assert_eq!(super::insert_placeholder(&mut s, 0, "{clipboard}"), 11);
        assert_eq!(s, "{clipboard}");
    }
}

/// Headless checks of the Snippets and Secrets screens: the real `ShelfApp` (built as for a
/// check picture: sample data, an in-memory vault, no global shortcuts, no clipboard), driven by
/// AccessKit clicks, as a screen reader would press the controls.
#[cfg(test)]
pub(crate) mod screen_tests {
    use crate::app::{ShelfApp, Tab};
    use crate::sync::LockExt;
    use eframe::egui::{self, accesskit};

    /// The app as a check picture builds it: `Store` sample data with `Vault::Memory`, never the
    /// person's Keychain or files (screenshot mode skips the clipboard, monitor and shortcuts).
    pub fn app(ctx: &egui::Context, tab: Tab) -> ShelfApp {
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = ShelfApp::new(
            &cc,
            Some(std::path::PathBuf::from("unused-test-picture.png")),
            false,
        );
        assert!(
            matches!(
                app.store.lock_or_recover().vault,
                crate::secrets::Vault::Memory(_)
            ),
            "tests never use the system vault"
        );
        app.tab = tab;
        app
    }

    pub type Nodes = Vec<(accesskit::NodeId, accesskit::Node)>;

    /// Run one frame of `draw` at `time` seconds with `events`; returns the AccessKit nodes.
    pub fn frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        time: f64,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&mut ShelfApp, &mut egui::Ui, &egui::Context),
    ) -> Nodes {
        let mut input = crate::theme::a11y_check::input(events);
        input.time = Some(time);
        let c = ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            // As at the start of `update`: the recorder's key capture and shortcut suspension.
            app.capture_recording(&c);
            draw(app, ui, &c);
        });
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default()
    }

    /// The nodes named `label`, top to bottom.
    pub fn all_named(nodes: &Nodes, label: &str) -> Vec<(accesskit::NodeId, accesskit::Node)> {
        let mut v: Vec<_> = nodes
            .iter()
            .filter(|(_, n)| n.label() == Some(label))
            .cloned()
            .collect();
        v.sort_by(|a, b| {
            a.1.bounds()
                .map_or(0.0, |r| r.y0)
                .total_cmp(&b.1.bounds().map_or(0.0, |r| r.y0))
        });
        v
    }

    /// The node named `label` (the top one); fails with every name when there is none.
    pub fn named(nodes: &Nodes, label: &str) -> accesskit::NodeId {
        all_named(nodes, label)
            .first()
            .map(|(id, _)| *id)
            .unwrap_or_else(|| {
                let names: Vec<_> = nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().map(str::to_string))
                    .collect();
                panic!("nothing is named {label:?} in {names:#?}")
            })
    }

    /// Is `text` in the tree, as a control's name or a label's text (egui gives a label its
    /// text as the value)?
    pub fn has(nodes: &Nodes, text: &str) -> bool {
        nodes
            .iter()
            .any(|(_, n)| n.label() == Some(text) || n.value() == Some(text))
    }

    /// A screen reader pressing the control `id`.
    pub fn click(id: accesskit::NodeId) -> egui::Event {
        egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: id,
            data: None,
        })
    }

    /// A pointer click at `pos` (pressed and released).
    pub fn pointer_click(pos: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), button(true), button(false)]
    }

    /// ⌘F (Ctrl+F) with `extra` held besides.
    pub fn find_press(extra: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND | extra,
        }
    }

    /// Is the text field `id` focused with all of `text` selected?
    pub fn all_selected(ctx: &egui::Context, id: egui::Id, text: &str) -> bool {
        let range =
            egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range());
        ctx.memory(|m| m.has_focus(id))
            && range
                .is_some_and(|r| r.sorted_cursors().map(|c| c.index.0) == [0, text.chars().count()])
    }

    pub fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Every text a screen reader can get from the tree: names, values, descriptions.
    pub fn spoken(nodes: &Nodes) -> String {
        nodes
            .iter()
            .flat_map(|(_, n)| [n.label(), n.value(), n.description()])
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::screen_tests::*;
    use crate::app::{ShelfApp, Tab};
    use crate::shortcuts::RecKey;
    use crate::sync::LockExt;
    use eframe::egui;

    fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
        app.snippets_tab(ui, ctx);
    }

    /// #247: ⌘F puts the focus in the search box and selects its text, from a row too.
    #[test]
    fn find_focuses_and_selects_the_search_box() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        app.snippets.search = "greet".into();
        let id = super::snippet_search_id();
        frame(&ctx, &mut app, 1.0, vec![], draw);
        ctx.memory_mut(|m| m.surrender_focus(id));
        frame(&ctx, &mut app, 1.1, vec![], draw);
        assert!(!ctx.memory(|m| m.has_focus(id)), "the focus is off the box");
        frame(
            &ctx,
            &mut app,
            1.2,
            vec![find_press(egui::Modifiers::NONE)],
            draw,
        );
        assert!(all_selected(&ctx, id, "greet"));
        assert_eq!(app.snippets.search, "greet", "the query stays as it was");
        // The folder in view does not change.
        assert!(!app.snippets.all);
    }

    // ---------------------------------------------------------------- several snippets (#248)

    /// A folder "Mine" with snippets A, B, C, D (text "alpha", …), selected on the Snippets
    /// screen; returns their ids.
    fn four(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
        let mut app = app(ctx, Tab::Snippets);
        let ids = {
            let mut s = app.store.lock_or_recover();
            s.folders.clear();
            let f = s.new_id();
            s.folders.push(crate::store::Folder {
                id: f,
                name: "Mine".into(),
                enabled: true,
                ..Default::default()
            });
            let ids: Vec<u64> = [
                ("A", "alpha"),
                ("B", "bravo"),
                ("C", "charlie"),
                ("D", "delta"),
            ]
            .iter()
            .map(|(t, c)| s.add_text_snippet(Some(f), t, c))
            .collect();
            app.snippets.sel_folder = Some(f);
            app.snippets.all = false;
            app.snippets.sel_snippet = Some(ids[0]);
            ids
        };
        (app, ids)
    }

    /// One frame with `mods` held down (the pointer reads them from the raw input).
    fn frame_mods(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: f64,
        mods: egui::Modifiers,
        events: Vec<egui::Event>,
    ) -> Nodes {
        // The held keys come first, as the window system reports them.
        let mut all = vec![egui::Event::ModifiersChanged(mods)];
        all.extend(events);
        let mut input = crate::theme::a11y_check::input(all);
        input.time = Some(t);
        let c = ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            app.capture_recording(&c);
            draw(app, ui, &c);
        });
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default()
    }

    /// The middle of the row read as `label`.
    fn row_center(nodes: &Nodes, label: &str) -> egui::Pos2 {
        // A picked row is read as "C, 2 of 3 selected".
        let b = nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
            .find(|(_, n)| {
                n.label()
                    .is_some_and(|l| l == label || l.starts_with(&format!("{label},")))
            })
            .and_then(|(_, n)| n.bounds())
            .unwrap();
        egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
    }

    /// Click the row named `label` with `mods` held; the next frame shows the result.
    fn click_row(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: &mut f64,
        label: &str,
        mods: egui::Modifiers,
    ) -> Nodes {
        let nodes = frame_mods(ctx, app, *t, mods, vec![]);
        let at = row_center(&nodes, label);
        *t += 0.1;
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: mods,
        };
        frame_mods(
            ctx,
            app,
            *t,
            mods,
            vec![egui::Event::PointerMoved(at), button(true), button(false)],
        );
        *t += 0.1;
        frame_mods(ctx, app, *t, egui::Modifiers::NONE, vec![])
    }

    fn key_with(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// #374: pasting a snippet with a field, through the whole window with the snippet open in
    /// the editor, asks for the field, pastes the filled text, and leaves the snippet as it was:
    /// it still has its field, and asks again next time.
    #[test]
    fn pasting_a_snippet_with_a_field_keeps_the_field() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        app.store
            .lock_or_recover()
            .snippet_mut(ids[0])
            .unwrap()
            .content = "Hi {ask:Name}".into();
        let mut f = eframe::Frame::_new_kittest();
        let mut t = 1.0;
        let mut whole = |app: &mut ShelfApp, events: Vec<egui::Event>| {
            let mut input = crate::theme::a11y_check::input(events);
            t += 0.1;
            input.time = Some(t);
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
            out.textures_delta.clear();
            out.platform_output
                .accesskit_update
                .take()
                .map(|u| u.nodes)
                .unwrap_or_default()
        };
        for round in 0..2 {
            let mut nodes = Vec::new();
            for _ in 0..3 {
                nodes = whole(&mut app, vec![]);
            }
            // Into the snippet's text, as a person reading it before pasting would.
            let text = named(&nodes, "Text");
            whole(&mut app, vec![click(text)]);
            whole(&mut app, vec![]);
            // Paste it: the window's paste key for the selected snippet.
            whole(&mut app, vec![key_with(egui::Key::Enter, M::COMMAND)]);
            for _ in 0..3 {
                whole(&mut app, vec![]);
            }
            if !app.ask_open() {
                // ⌘Enter is not the paste key here: use the row.
                let nodes = whole(&mut app, vec![]);
                let at = row_center(&nodes, "A");
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: M::NONE,
                };
                whole(
                    &mut app,
                    vec![egui::Event::PointerMoved(at), button(true), button(false)],
                );
                whole(&mut app, vec![button(true), button(false)]);
                for _ in 0..3 {
                    whole(&mut app, vec![]);
                }
            }
            assert!(app.ask_open(), "round {round}: the field is asked for");
            whole(&mut app, vec![egui::Event::Text("Zoë".into())]);
            whole(&mut app, vec![key_with(egui::Key::Enter, M::NONE)]);
            for _ in 0..3 {
                whole(&mut app, vec![]);
            }
            assert!(!app.ask_open(), "round {round}");
            assert_eq!(
                app.clipboard.last_text.as_deref(),
                Some("Hi Zoë"),
                "round {round}"
            );
            let content = app
                .store
                .lock_or_recover()
                .snippet(ids[0])
                .unwrap()
                .1
                .content
                .clone();
            assert_eq!(
                content, "Hi {ask:Name}",
                "round {round}: the snippet keeps its field"
            );
        }
    }

    /// Shift-click picks a range, ⌘-click (Ctrl-click) adds one, and clicking it again takes it
    /// out; picking it again puts it at the end. A plain click is only that row.
    #[test]
    fn shift_click_picks_a_range_and_command_click_toggles() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "B", M::NONE);
        assert!(
            app.snippets.picks.ids().is_empty(),
            "a plain click picks nothing extra"
        );
        assert_eq!(app.snippets.sel_snippet, Some(ids[1]));
        click_row(&ctx, &mut app, &mut t, "D", M::SHIFT);
        assert_eq!(app.snippets.picks.ids(), [ids[1], ids[2], ids[3]]);
        let nodes = click_row(&ctx, &mut app, &mut t, "C", M::COMMAND);
        assert_eq!(app.snippets.picks.ids(), [ids[1], ids[3]]);
        // The rows say their place, and the count is announced.
        assert!(has(&nodes, "B, 1 of 2 selected"), "{}", spoken(&nodes));
        assert!(has(&nodes, "D, 2 of 2 selected"));
        assert!(has(&nodes, "2 selected"));
        click_row(&ctx, &mut app, &mut t, "C", M::COMMAND);
        assert_eq!(
            app.snippets.picks.ids(),
            [ids[1], ids[3], ids[2]],
            "again: at the end"
        );
        click_row(&ctx, &mut app, &mut t, "A", M::NONE);
        assert!(
            app.snippets.picks.ids().is_empty(),
            "a plain click clears the picks"
        );
        assert_eq!(app.snippets.sel_snippet, Some(ids[0]));
    }

    /// ⇧↑ ⇧↓ grow and shrink a range; ⌘↓ (Ctrl) moves without changing it and the toggle key
    /// adds the row the focus reached; a plain arrow picks only that row.
    #[test]
    fn keys_pick_a_range_move_and_toggle() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        let mut press = |app: &mut ShelfApp, key, mods| {
            t += 0.1;
            frame_mods(&ctx, app, t, M::NONE, vec![key_with(key, mods)]);
        };
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        press(&mut app, egui::Key::ArrowDown, M::SHIFT);
        press(&mut app, egui::Key::ArrowDown, M::SHIFT);
        assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1], ids[2]]);
        press(&mut app, egui::Key::ArrowUp, M::SHIFT);
        assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1]]);
        press(&mut app, egui::Key::ArrowUp, M::SHIFT);
        assert!(
            app.snippets.picks.ids().is_empty(),
            "back to one row: nothing extra"
        );
        assert_eq!(app.snippets.sel_snippet, Some(ids[0]));
        // A plain arrow moves and picks only that row.
        press(&mut app, egui::Key::ArrowDown, M::NONE);
        assert_eq!(app.snippets.sel_snippet, Some(ids[1]));
        // ⌘↓ twice, then the toggle key: B stays picked and D joins it.
        press(&mut app, egui::Key::ArrowDown, M::COMMAND);
        press(&mut app, egui::Key::ArrowDown, M::COMMAND);
        assert_eq!(app.snippets.sel_snippet, Some(ids[3]));
        assert_eq!(
            app.snippets.picks.ids(),
            [ids[1]],
            "the row it left stays picked"
        );
        let (mods, key) = crate::keys::toggle_keys();
        press(&mut app, key, mods);
        assert_eq!(app.snippets.picks.ids(), [ids[1], ids[3]]);
        press(&mut app, key, mods);
        assert_eq!(app.snippets.picks.ids(), [ids[1]], "toggled off again");
    }

    /// The toggle key doesn't toggle while the search box has the focus, on every system (⇧Space
    /// types a space there; it was Ctrl+Space outside the Mac before Q3 of docs/specs/shortcuts.md);
    /// Space itself never does anything to the picks.
    #[test]
    fn the_toggle_key_leaves_the_search_box_alone() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
        ctx.memory_mut(|m| m.request_focus(super::snippet_search_id()));
        frame_mods(&ctx, &mut app, 1.1, M::NONE, vec![]);
        let (mods, key) = crate::keys::toggle_keys();
        frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![key_with(key, mods)]);
        assert!(app.snippets.picks.ids().is_empty());
        frame_mods(
            &ctx,
            &mut app,
            1.3,
            M::NONE,
            vec![key_with(egui::Key::Space, M::NONE)],
        );
        assert!(app.snippets.picks.len() <= 1, "Space alone never picks");
    }

    /// Enter pastes the picks joined in pick order with Settings' separator; ⌘Enter only copies;
    /// each snippet fills its own placeholders; the joined text is not a History item, each
    /// snippet is one (#373).
    #[test]
    fn enter_pastes_the_picks_joined_in_pick_order() {
        use clipcraft_selection::JoinSeparator as J;
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "C", M::NONE);
        click_row(&ctx, &mut app, &mut t, "A", M::COMMAND);
        click_row(&ctx, &mut app, &mut t, "D", M::COMMAND);
        assert_eq!(app.snippets.picks.ids(), [ids[2], ids[0], ids[3]]);
        let clips = app.store.lock_or_recover().clips.len();
        for (sep, want) in [
            (J::NewLine, "charlie\nalpha\ndelta"),
            (J::BlankLine, "charlie\n\nalpha\n\ndelta"),
            (J::Space, "charlie alpha delta"),
            (J::Nothing, "charliealphadelta"),
        ] {
            app.store.lock_or_recover().settings.join_separator = sep;
            t += 0.1;
            frame_mods(
                &ctx,
                &mut app,
                t,
                M::NONE,
                vec![key_with(egui::Key::Enter, M::COMMAND)],
            );
            assert_eq!(app.clipboard.last_text.as_deref(), Some(want), "{sep:?}");
            assert_eq!(app.snippets.picks.len(), 3, "the picks stay after a copy");
        }
        let s = app.store.lock_or_recover();
        assert_eq!(
            s.clips.len(),
            clips + 3,
            "the joined text is not a History item: each snippet is one, once however often it is pasted"
        );
        assert!(
            s.clips
                .iter()
                .all(|c| c.text() != Some("charlie\nalpha\ndelta")),
            "no joined item"
        );
        drop(s);
        // Enter pastes (here: copies, as in a check picture); each use counts for each snippet
        // (four copies above and this one).
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Enter, M::NONE)],
        );
        let uses = app.store.lock_or_recover().snippet(ids[0]).unwrap().1.uses;
        assert_eq!(uses, 5);
    }

    #[test]
    fn each_snippet_fills_its_own_placeholders_in_a_joined_paste() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        {
            let mut s = app.store.lock_or_recover();
            s.snippet_mut(ids[0]).unwrap().content = "Day {date}".into();
            s.snippet_mut(ids[1]).unwrap().content = "At {time}".into();
        }
        app.use_snippets_joined(&ctx, &[ids[1], ids[0]], crate::app::How::CopyOnly);
        let text = app.clipboard.last_text.clone().unwrap();
        let (first, second) = text.split_once('\n').unwrap();
        assert!(first.starts_with("At ") && !first.contains('{'), "{text}");
        assert!(
            second.starts_with("Day ") && !second.contains('{'),
            "{text}"
        );
    }

    /// A picture can't be joined into text: it is left out and the toast says so.
    #[test]
    fn pictures_are_left_out_of_a_joined_paste() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        app.store
            .lock_or_recover()
            .snippet_mut(ids[1])
            .unwrap()
            .image = Some((2, 2));
        app.use_snippets_joined(&ctx, &[ids[0], ids[1], ids[2]], crate::app::How::CopyOnly);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("alpha\ncharlie"));
        let msg = app
            .toasts
            .current
            .as_ref()
            .map(|t| t.msg.clone())
            .unwrap_or_default();
        assert!(msg.contains("picture"), "{msg}");
        // Only pictures: nothing is written.
        let writes = app.clipboard.writes;
        app.use_snippets_joined(&ctx, &[ids[1]], crate::app::How::CopyOnly);
        assert_eq!(app.clipboard.writes, writes);
    }

    /// ⌘⌫ asks once for all of them; the second one deletes them all; one Undo brings every one
    /// back in its place.
    #[test]
    fn deleting_several_asks_once_and_one_undo_restores_them() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "B", M::NONE);
        click_row(&ctx, &mut app, &mut t, "D", M::COMMAND);
        let del = || key_with(egui::Key::Backspace, M::COMMAND);
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![del()]);
        assert!(app.snippets.confirm_delete_multi, "the first press asks");
        assert!(has(
            &nodes,
            "Delete these 2 snippets? You can undo it for a few seconds."
        ));
        assert_eq!(folder(&app).snippets.len(), 4);
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![del()]);
        let left: Vec<u64> = folder(&app).snippets.iter().map(|s| s.id).collect();
        assert_eq!(left, [ids[0], ids[2]]);
        assert!(app.snippets.picks.ids().is_empty());
        assert!(app.toasts.undo.is_some(), "Undo is offered");
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "2 snippets deleted"
        );
        app.undo_delete(&ctx);
        let back: Vec<u64> = folder(&app).snippets.iter().map(|s| s.id).collect();
        assert_eq!(back, ids, "every one is back, in its place");
    }

    /// Cancelling the question keeps everything; Esc cancels it without clearing the picks.
    #[test]
    fn esc_clears_the_picks_before_anything_else() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "A", M::NONE);
        click_row(&ctx, &mut app, &mut t, "C", M::SHIFT);
        assert!(app.snippets.picks.is_multi());
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Backspace, M::COMMAND)],
        );
        assert!(app.snippets.confirm_delete_multi);
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Escape, M::NONE)],
        );
        assert!(
            !app.snippets.confirm_delete_multi,
            "Esc answers the question"
        );
        assert!(app.snippets.picks.is_multi(), "and leaves the picks");
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Escape, M::NONE)],
        );
        assert!(
            app.snippets.picks.ids().is_empty(),
            "the next Esc clears them"
        );
    }

    /// The picks follow the list: a search that hides a picked snippet drops it.
    #[test]
    fn a_snippet_the_search_hides_is_no_longer_picked() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "A", M::NONE);
        click_row(&ctx, &mut app, &mut t, "C", M::SHIFT);
        assert_eq!(app.snippets.picks.len(), 3);
        app.snippets.search = "charlie".into();
        frame_mods(&ctx, &mut app, 9.0, M::NONE, vec![]);
        assert!(!app.snippets.picks.contains(ids[0]));
    }

    // ---------------------------------------------------------------- moving snippets (#249)

    /// The titles of the first folder's snippets, in their stored order.
    fn order(app: &ShelfApp) -> Vec<String> {
        let s = app.store.lock_or_recover();
        s.folders[0]
            .snippets
            .iter()
            .map(|x| x.title.clone())
            .collect()
    }

    fn button(at: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Press on the row `from`, hold a moment, move to height `y` (and on to `then`, if given),
    /// and let go there when `release`. Returns the frames' time after it.
    fn drag_row(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: &mut f64,
        from: &str,
        moves: &[f32],
        release: bool,
    ) {
        let nodes = frame_mods(ctx, app, *t, egui::Modifiers::NONE, vec![]);
        let a = row_center(&nodes, from);
        let p = egui::PointerButton::Primary;
        let mut go = |app: &mut ShelfApp, events: Vec<egui::Event>| {
            *t += 0.1;
            frame_mods(ctx, app, *t, egui::Modifiers::NONE, events);
        };
        go(app, vec![egui::Event::PointerMoved(a), button(a, p, true)]);
        go(app, vec![]);
        let mut at = a;
        for y in moves {
            at = egui::pos2(a.x, *y);
            go(app, vec![egui::Event::PointerMoved(at)]);
            go(app, vec![]);
        }
        if release {
            go(app, vec![button(at, p, false)]);
            go(app, vec![]);
        }
    }

    /// The height of the lower edge of the row `label`.
    fn row_bottom(nodes: &Nodes, label: &str) -> f32 {
        let at = row_center(nodes, label);
        at.y + 15.0
    }

    /// Dragging a row below another puts it there, in the folder's order, saved; one Undo puts
    /// it back; a screen reader hears the place.
    #[test]
    fn dragging_a_row_down_moves_it_and_one_undo_puts_it_back() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        let mut t = 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
        let y = row_bottom(&nodes, "C") + 2.0;
        app.store.lock_or_recover().dirty = false;
        drag_row(&ctx, &mut app, &mut t, "A", &[y], true);
        assert_eq!(order(&app), ["B", "C", "A", "D"]);
        assert!(app.store.lock_or_recover().dirty, "the order is saved");
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Moved “A”"
        );
        let nodes = frame_mods(&ctx, &mut app, t + 0.1, egui::Modifiers::NONE, vec![]);
        assert!(
            has(&nodes, "Moved to position 3 of 4"),
            "{}",
            spoken(&nodes)
        );
        app.undo_delete(&ctx);
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        assert!(app.toasts.undo.is_none());
    }

    #[test]
    fn dragging_a_row_up_to_the_top() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        let mut t = 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
        let y = row_center(&nodes, "A").y - 10.0;
        drag_row(
            &ctx,
            &mut app,
            &mut t,
            "D",
            &[row_center(&nodes, "B").y, y],
            true,
        );
        assert_eq!(order(&app), ["D", "A", "B", "C"]);
    }

    /// Esc while dragging cancels: the row stays where it was, even after the pointer is let go
    /// somewhere else.
    #[test]
    fn esc_cancels_a_drag() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        let mut t = 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
        let y = row_bottom(&nodes, "D") + 2.0;
        drag_row(&ctx, &mut app, &mut t, "A", &[y], false);
        assert!(app.snippets.dnd.drag.is_some(), "the row is lifted");
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            egui::Modifiers::NONE,
            vec![key_with(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        t += 0.1;
        let at = egui::pos2(100.0, y);
        frame_mods(
            &ctx,
            &mut app,
            t,
            egui::Modifiers::NONE,
            vec![button(at, egui::PointerButton::Primary, false)],
        );
        t += 0.1;
        frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        assert!(app.snippets.dnd.drag.is_none() && app.toasts.undo.is_none());
    }

    /// With several picked, dragging one of them moves the whole block, in list order.
    #[test]
    fn dragging_one_of_several_picked_moves_the_block() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "A", M::NONE);
        click_row(&ctx, &mut app, &mut t, "B", M::SHIFT);
        assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1]]);
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let y = row_bottom(&nodes, "D") + 2.0;
        drag_row(&ctx, &mut app, &mut t, "A", &[y], true);
        assert_eq!(order(&app), ["C", "D", "A", "B"]);
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Moved 2 snippets"
        );
        app.undo_delete(&ctx);
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
    }

    /// Click, double-click and right-click do what they did before the rows could be dragged.
    #[test]
    fn click_double_click_and_right_click_are_unchanged() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let mut t = 1.0;
        // A click selects.
        click_row(&ctx, &mut app, &mut t, "C", M::NONE);
        assert_eq!(app.snippets.sel_snippet, Some(ids[2]));
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        // A press with a wobble of a few points is still a click.
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let a = row_center(&nodes, "B");
        let p = egui::PointerButton::Primary;
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![egui::Event::PointerMoved(a), button(a, p, true)],
        );
        t += 0.1;
        let b = a + egui::vec2(0.0, 3.0);
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![egui::Event::PointerMoved(b), button(b, p, false)],
        );
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert_eq!(
            app.snippets.sel_snippet,
            Some(ids[1]),
            "selected by the click"
        );
        assert!(app.snippets.dnd.drag.is_none() && app.toasts.undo.is_none());
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        // A double click pastes (copies, here) that snippet.
        // (A pause first: clicks within a third of a second of two others count as a triple.)
        t += 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let d = row_center(&nodes, "D");
        let writes = app.clipboard.writes;
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![
                egui::Event::PointerMoved(d),
                button(d, p, true),
                button(d, p, false),
            ],
        );
        t += 0.02;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![button(d, p, true)]);
        t += 0.02;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![button(d, p, false)]);
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert_eq!(app.clipboard.writes, writes + 1, "one paste");
        assert_eq!(app.clipboard.last_text.as_deref(), Some("delta"));
        // A right click opens the menu: Paste, Copy only, then the moves.
        let nodes = frame_mods(&ctx, &mut app, t + 0.5, M::NONE, vec![]);
        let a = row_center(&nodes, "A");
        let s = egui::PointerButton::Secondary;
        frame_mods(
            &ctx,
            &mut app,
            t + 0.6,
            M::NONE,
            vec![
                egui::Event::PointerMoved(a),
                button(a, s, true),
                button(a, s, false),
            ],
        );
        let nodes = frame_mods(&ctx, &mut app, t + 0.7, M::NONE, vec![]);
        for item in [
            "Paste",
            "Copy only",
            "Move up",
            "Move down",
            "Move to top",
            "Move to bottom",
            "Move to folder",
        ] {
            assert!(
                has(&nodes, crate::i18n::t(item)),
                "the menu lacks {item}: {}",
                spoken(&nodes)
            );
        }
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
    }

    /// ⌥↑ ⌥↓ move the selected snippet from the list, never from a text field.
    #[test]
    fn option_arrows_move_the_snippet_from_the_list_not_a_text_field() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        app.snippets.sel_snippet = Some(ids[1]);
        frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
        frame_mods(
            &ctx,
            &mut app,
            1.1,
            M::NONE,
            vec![key_with(egui::Key::ArrowDown, M::ALT)],
        );
        assert_eq!(order(&app), ["A", "C", "B", "D"]);
        assert_eq!(
            app.snippets.sel_snippet,
            Some(ids[1]),
            "the snippet stays selected"
        );
        let nodes = frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
        assert!(has(&nodes, "Moved to position 3 of 4"));
        frame_mods(
            &ctx,
            &mut app,
            1.3,
            M::NONE,
            vec![key_with(egui::Key::ArrowUp, M::ALT)],
        );
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        // At the top ⌥↑ does nothing more.
        frame_mods(
            &ctx,
            &mut app,
            1.4,
            M::NONE,
            vec![key_with(egui::Key::ArrowUp, M::ALT)],
        );
        frame_mods(
            &ctx,
            &mut app,
            1.5,
            M::NONE,
            vec![key_with(egui::Key::ArrowUp, M::ALT)],
        );
        assert_eq!(
            order(&app),
            ["B", "A", "C", "D"],
            "one more place up, then it stops"
        );
        frame_mods(
            &ctx,
            &mut app,
            1.6,
            M::NONE,
            vec![key_with(egui::Key::ArrowUp, M::ALT)],
        );
        assert_eq!(order(&app), ["B", "A", "C", "D"]);
        // From a text field (the search box, here) the keys edit text: nothing moves.
        ctx.memory_mut(|m| m.request_focus(super::snippet_search_id()));
        frame_mods(&ctx, &mut app, 1.7, M::NONE, vec![]);
        frame_mods(
            &ctx,
            &mut app,
            1.8,
            M::NONE,
            vec![key_with(egui::Key::ArrowDown, M::ALT)],
        );
        assert_eq!(order(&app), ["B", "A", "C", "D"]);
    }

    /// In All and while searching the order shown is not the stored one: no reordering, and the
    /// key says why.
    #[test]
    fn reordering_is_off_in_all_and_while_searching() {
        use egui::Modifiers as M;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        app.snippets.sel_snippet = Some(ids[1]);
        app.snippets.search = "a".into(); // matches alpha, bravo, charlie, delta
        frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
        frame_mods(
            &ctx,
            &mut app,
            1.1,
            M::NONE,
            vec![key_with(egui::Key::ArrowDown, M::ALT)],
        );
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        let msg = app
            .toasts
            .current
            .as_ref()
            .map(|t| t.msg.clone())
            .unwrap_or_default();
        assert_eq!(msg, "Open a folder and clear the search to reorder");
        app.snippets.search.clear();
        app.snippets.all = true;
        frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
        frame_mods(
            &ctx,
            &mut app,
            1.3,
            M::NONE,
            vec![key_with(egui::Key::ArrowDown, M::ALT)],
        );
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        // The right-click menu's moves are disabled and say why; Move to folder stays.
        let nodes = frame_mods(&ctx, &mut app, 1.4, M::NONE, vec![]);
        let a = row_center(&nodes, "Mine › A");
        let s = egui::PointerButton::Secondary;
        frame_mods(
            &ctx,
            &mut app,
            1.5,
            M::NONE,
            vec![
                egui::Event::PointerMoved(a),
                button(a, s, true),
                button(a, s, false),
            ],
        );
        let nodes = frame_mods(&ctx, &mut app, 1.6, M::NONE, vec![]);
        let up = named(&nodes, "Move up");
        let disabled = |id| {
            nodes
                .iter()
                .find(|(i, _)| *i == id)
                .is_some_and(|(_, n)| n.is_disabled())
        };
        assert!(disabled(up), "Move up is disabled in All");
        assert!(
            !disabled(named(&nodes, "Move to folder")),
            "Move to folder still works"
        );
    }

    /// The menu's "Move to top" and a move to another folder, each with one Undo.
    #[test]
    fn moving_through_the_commands_can_be_undone() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = four(&ctx);
        let fid = app.snippets.sel_folder.unwrap();
        assert!(app.reorder_snippets(&ctx, fid, &[ids[3]], crate::reorder::MoveTo::Top));
        assert_eq!(order(&app), ["D", "A", "B", "C"]);
        app.undo_delete(&ctx);
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        let other = {
            let mut s = app.store.lock_or_recover();
            let o = s.new_id();
            s.folders.push(crate::store::Folder {
                id: o,
                name: "Other".into(),
                enabled: true,
                ..Default::default()
            });
            o
        };
        assert!(app.move_snippets_to_folder(&ctx, &[ids[0], ids[2]], other));
        assert_eq!(order(&app), ["B", "D"]);
        assert_eq!(
            app.store
                .lock_or_recover()
                .folders
                .last()
                .unwrap()
                .snippets
                .len(),
            2
        );
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Moved 2 snippets"
        );
        app.undo_delete(&ctx);
        assert_eq!(order(&app), ["A", "B", "C", "D"]);
        // Nothing moves when it can't: the same folder, no such folder.
        assert!(!app.move_snippets_to_folder(&ctx, &[ids[0]], fid));
        assert!(!app.reorder_snippets(&ctx, fid, &[ids[0]], crate::reorder::MoveTo::Top));
    }

    /// The selected folder (the sample data starts on "Replies", which has a shortcut).
    fn folder(app: &ShelfApp) -> crate::store::Folder {
        let id = app.snippets.sel_folder.unwrap();
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .find(|f| f.id == id)
            .cloned()
            .unwrap()
    }

    fn folder_named(app: &ShelfApp, id: u64) -> String {
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.name.clone())
            .unwrap()
    }

    /// Open the Folder pop-over with its "···" button, and let it lay itself out.
    fn open_popover(ctx: &egui::Context, app: &mut ShelfApp, t: &mut f64) -> Nodes {
        let nodes = frame(ctx, app, *t, vec![], draw);
        let more = named(&nodes, crate::i18n::t("Folder options"));
        *t += 0.1;
        frame(ctx, app, *t, vec![click(more)], draw);
        *t += 0.1;
        let nodes = frame(ctx, app, *t, vec![], draw);
        assert!(
            super::popover_open(ctx),
            "the ··· button opens the Folder pop-over"
        );
        nodes
    }

    /// #360: renaming a folder an AI tool made clears its mark (and so the notice about its name);
    /// saving the same name does not.
    #[test]
    fn renaming_a_tool_folder_clears_its_mark() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let id = folder(&app).id;
        app.edit_folder(id, |f| {
            f.origin = Some(clipcraft_model::Origin::ai("Tool", "c1", 5));
        });
        let same = folder(&app).name.clone();
        app.rename_folder(id, &same);
        assert!(folder(&app).made_by_ai());
        app.rename_folder(id, "A new name");
        assert!(!folder(&app).made_by_ai());
        assert_eq!(folder(&app).name, "A new name");
    }

    /// The Folder pop-over: its switch shows or hides the folder; a typed name is committed on
    /// Enter and on a click outside, and dropped on Esc; All snippets keeps Import… / Export…
    /// (and no Delete folder).
    #[test]
    fn folder_popover_actions() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let mut t = 1.0;
        let nodes = open_popover(&ctx, &mut app, &mut t);
        let before = folder(&app);
        assert!(before.enabled);
        for name in ["Import…", "Export…", "Delete folder", "Folder name"] {
            assert!(has(&nodes, crate::i18n::t(name)), "the pop-over has {name}");
        }
        let switch = if cfg!(target_os = "macos") {
            "Show in the menu-bar menu and the snippets pop-up"
        } else {
            "Show in the tray menu and the snippets pop-up"
        };
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            vec![click(named(&nodes, crate::i18n::t(switch)))],
            draw,
        );
        assert!(
            !folder(&app).enabled,
            "the checkbox hides the folder from the menus"
        );
        assert!(super::popover_open(&ctx), "and the pop-over stays open");

        // Type a new name into the field (select all, then type).
        let type_name = |app: &mut ShelfApp, t: &mut f64, nodes: &Nodes, text: &str| {
            let field = named(nodes, crate::i18n::t("Folder name"));
            let focus = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Focus,
                target_tree: egui::accesskit::TreeId::ROOT,
                target_node: field,
                data: None,
            });
            *t += 0.1;
            frame(&ctx, app, *t, vec![focus], draw);
            let select_all = egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            };
            *t += 0.1;
            frame(
                &ctx,
                app,
                *t,
                vec![select_all, egui::Event::Text(text.to_string())],
                draw,
            );
        };
        // Esc cancels a rename: the typed name is dropped and the pop-over closes.
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        type_name(&mut app, &mut t, &nodes, "Typo");
        assert_eq!(
            folder(&app).name,
            before.name,
            "nothing is saved while typing"
        );
        t += 0.1;
        frame(&ctx, &mut app, t, vec![key(egui::Key::Escape)], draw);
        assert!(!super::popover_open(&ctx), "Esc closes it");
        assert_eq!(
            folder(&app).name,
            before.name,
            "Esc doesn't save the typed name"
        );
        // Enter commits it, and the pop-over stays open.
        let nodes = open_popover(&ctx, &mut app, &mut t);
        assert!(
            has(&nodes, &before.name),
            "the field shows the saved name again, not the cancelled one"
        );
        type_name(&mut app, &mut t, &nodes, "Answers");
        t += 0.1;
        frame(&ctx, &mut app, t, vec![key(egui::Key::Enter)], draw);
        assert_eq!(folder(&app).name, "Answers", "Enter commits the name");
        assert!(super::popover_open(&ctx));
        // A click outside commits it too.
        t += 0.1;
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        type_name(&mut app, &mut t, &nodes, "Replies 2");
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            pointer_click(egui::pos2(300.0, 560.0)),
            draw,
        );
        assert!(!super::popover_open(&ctx), "a click outside closes it");
        assert_eq!(folder(&app).name, "Replies 2", "and keeps the typed name");
        // An empty name keeps the old one.
        ctx.data_mut(|d| d.insert_temp(super::rename_key(), (before.id, "   ".to_string())));
        app.commit_folder_name(&ctx, false);
        assert_eq!(folder(&app).name, "Replies 2");
        // A name typed for one folder goes to that folder, even if another is in view by the
        // time the pop-over closes.
        let other = app
            .store
            .lock_or_recover()
            .folders
            .iter()
            .find(|f| f.id != before.id)
            .map(|f| f.id)
            .unwrap();
        open_popover(&ctx, &mut app, &mut t);
        ctx.data_mut(|d| d.insert_temp(super::rename_key(), (before.id, "Kept".to_string())));
        app.snippets.sel_folder = Some(other);
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            pointer_click(egui::pos2(300.0, 560.0)),
            draw,
        );
        assert_eq!(folder_named(&app, before.id), "Kept");
        assert_ne!(folder_named(&app, other), "Kept");
        app.snippets.sel_folder = Some(before.id);

        // All snippets: Import… and Export…, no folder name and no Delete folder.
        app.snippets.all = true;
        let nodes = open_popover(&ctx, &mut app, &mut t);
        assert!(has(&nodes, crate::i18n::t("Import…")) && has(&nodes, crate::i18n::t("Export…")));
        assert!(
            !has(&nodes, crate::i18n::t("Delete folder"))
                && !has(&nodes, crate::i18n::t("Folder name"))
        );
    }

    /// Spec §8.1, phase 5: the pop-over stays open while its shortcut is recorded (a click
    /// outside or Esc only stops the recording), and the global shortcuts come back once it
    /// closes.
    #[test]
    fn folder_popover_stays_open_while_recording() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let mut t = 1.0;
        let id = folder(&app).id;
        open_popover(&ctx, &mut app, &mut t);
        // Start recording (as a click on the shortcut box does).
        app.recorder.key = Some(RecKey::Folder(id));
        app.recorder.alive = true;
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
        assert!(
            app.recorder.suspended,
            "global shortcuts are off while recording"
        );
        // A click far outside stops the recording but leaves the pop-over open.
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            pointer_click(egui::pos2(300.0, 560.0)),
            draw,
        );
        assert!(
            super::popover_open(&ctx),
            "the click that stops recording doesn't close the pop-over"
        );
        assert_eq!(app.recorder.key, None);
        // Esc while recording (the recorder takes it) leaves it open too.
        app.recorder.key = Some(RecKey::Folder(id));
        app.recorder.alive = true;
        t += 0.1;
        frame(&ctx, &mut app, t, vec![key(egui::Key::Escape)], draw);
        assert!(super::popover_open(&ctx));
        // Not recording any more: the next click outside closes it, and the shortcuts resume.
        app.recorder.key = None;
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            pointer_click(egui::pos2(300.0, 560.0)),
            draw,
        );
        assert!(!super::popover_open(&ctx), "a click outside closes it");
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
        assert!(
            !app.recorder.suspended,
            "global shortcuts are back once the recorder is gone"
        );
    }

    /// The recorder in a closed pop-over isn't drawn: the recording stops, so keys are never
    /// swallowed with nothing to receive them.
    #[test]
    fn closing_the_popover_ends_a_recording() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let mut t = 1.0;
        let id = folder(&app).id;
        open_popover(&ctx, &mut app, &mut t);
        app.recorder.key = Some(RecKey::Folder(id));
        app.recorder.alive = true;
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
        super::set_popover_open(&ctx, false);
        for _ in 0..3 {
            t += 0.1;
            frame(&ctx, &mut app, t, vec![], draw);
        }
        assert_eq!(app.recorder.key, None);
        assert!(!app.recorder.suspended);
    }

    /// Deleting a folder asks in place first (`02-07`): the first click only asks, Cancel keeps
    /// everything, and "Delete folder" in the question deletes it with its snippets.
    #[test]
    fn delete_folder_asks_in_place_first() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let mut t = 1.0;
        let f = folder(&app);
        assert!(!f.snippets.is_empty());
        let label = crate::i18n::t("Delete folder");
        let nodes = open_popover(&ctx, &mut app, &mut t);
        t += 0.1;
        frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
        t += 0.1;
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        assert_eq!(
            app.snippets.confirm_delete_folder,
            Some(f.id),
            "the first click asks"
        );
        assert!(
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .any(|x| x.id == f.id),
            "and deletes nothing"
        );
        assert!(has(
            &nodes,
            crate::i18n::t("Delete this folder and its snippets? You can't undo this.")
        ));
        // Cancel.
        t += 0.1;
        frame(
            &ctx,
            &mut app,
            t,
            vec![click(named(&nodes, crate::i18n::t("Cancel")))],
            draw,
        );
        assert_eq!(app.snippets.confirm_delete_folder, None);
        assert!(super::popover_open(&ctx), "Cancel keeps the pop-over open");
        assert!(
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .any(|x| x.id == f.id)
        );
        // Ask again, then confirm with the question's own button (the lower "Delete folder").
        t += 0.1;
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        t += 0.1;
        frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
        t += 0.1;
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        let buttons = all_named(&nodes, label);
        assert_eq!(
            buttons.len(),
            2,
            "the icon button and the question's confirm"
        );
        t += 0.1;
        frame(&ctx, &mut app, t, vec![click(buttons[1].0)], draw);
        let s = app.store.lock_or_recover();
        assert!(
            !s.folders.iter().any(|x| x.id == f.id),
            "the folder is gone"
        );
        assert!(
            f.snippets.iter().all(|sn| s.snippet(sn.id).is_none()),
            "with its snippets"
        );
        drop(s);
        assert!(!super::popover_open(&ctx), "and its pop-over closed");
    }

    /// Deleting a snippet asks in place (`02-10`), then offers Undo, which brings it back in its
    /// folder with its own shortcut.
    #[test]
    fn delete_snippet_asks_then_undo_restores_folder_and_shortcut() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let mut t = 1.0;
        let f = folder(&app);
        // The sample snippet with its own shortcut.
        let sn = f
            .snippets
            .iter()
            .find(|s| !s.hotkey.is_empty())
            .cloned()
            .unwrap();
        app.snippets.sel_snippet = Some(sn.id);
        let label = crate::i18n::t("Delete snippet");
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        t += 0.1;
        frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
        t += 0.1;
        let nodes = frame(&ctx, &mut app, t, vec![], draw);
        assert_eq!(
            app.snippets.confirm_delete_snippet,
            Some(sn.id),
            "the first click asks"
        );
        assert!(app.store.lock_or_recover().snippet(sn.id).is_some());
        let buttons = all_named(&nodes, label);
        assert_eq!(buttons.len(), 2);
        t += 0.1;
        frame(&ctx, &mut app, t, vec![click(buttons[1].0)], draw);
        assert!(
            app.store.lock_or_recover().snippet(sn.id).is_none(),
            "the question's button deletes it"
        );
        assert!(app.toasts.undo.is_some(), "and Undo is offered");
        app.undo_delete(&ctx);
        let s = app.store.lock_or_recover();
        let (back_folder, back) = s.snippet(sn.id).expect("Undo brings it back");
        assert_eq!(back_folder.id, f.id);
        assert_eq!(back.hotkey, sn.hotkey);
    }

    /// Snippet rows are read by their title (never their text), and the search still matches
    /// the text.
    #[test]
    fn rows_are_named_by_title_and_search_matches_the_text() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Snippets);
        let f = folder(&app);
        let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
        for sn in &f.snippets {
            let id = named(&nodes, &sn.title);
            let n = &nodes.iter().find(|(i, _)| *i == id).unwrap().1;
            assert_eq!(n.role(), egui::accesskit::Role::ListItem);
        }
        let with_text = f
            .snippets
            .iter()
            .find(|s| s.image.is_none() && s.content.len() > 8)
            .unwrap();
        let word = with_text
            .content
            .split_whitespace()
            .find(|w| w.len() > 4 && !with_text.title.contains(*w))
            .unwrap();
        assert!(super::snippet_matches(
            with_text,
            &crate::search::Query::new(word, crate::store::SearchMode::Mixed)
        ));
    }

    /// Export writes ClipCraft's JSON, which Import reads back; a folder's file name is safe.
    #[test]
    fn export_reads_back_and_names_are_safe() {
        let dir = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/target/test-tmp/snippet-export"
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("one.json");
        let folders = crate::views::demo_store().folders;
        let store = std::sync::Mutex::new(crate::views::demo_store());
        super::export_to(&path, &store, &folders[..1]).unwrap();
        let back = crate::importer::read_snippets_file(&path).unwrap().folders;
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].name, folders[0].name);
        assert_eq!(back[0].snippets.len(), folders[0].snippets.len());
        assert_eq!(super::export_file_name("Replies"), "Replies.json");
        assert_eq!(super::export_file_name("a/b:c"), "a-b-c.json");
        assert_eq!(super::export_file_name("  "), "snippets.json");
    }

    /// Export a folder, import the file back from that folder's pop-over or from All
    /// snippets: no second folder, no second copy of a snippet, no shortcut used twice.
    #[test]
    fn export_then_import_never_duplicates() {
        use crate::importer::{Imported, merge_folders};
        let dir = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/target/test-tmp/snippet-reimport"
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("replies.json");
        let store = crate::views::demo_store();
        let first = store.folders[0].clone();
        assert!(
            !first.hotkey.is_empty(),
            "the sample folder has a shortcut to collide with"
        );
        let locked = std::sync::Mutex::new(store);
        super::export_to(&path, &locked, std::slice::from_ref(&first)).unwrap();
        let mut store = locked.into_inner().unwrap();
        let folders_before = store.folders.len();
        let snippets_before = store.folders[0].snippets.len();
        let shortcuts = |s: &crate::store::Store| {
            let mut all: Vec<String> = s
                .folders
                .iter()
                .flat_map(|f| {
                    std::iter::once(f.hotkey.clone())
                        .chain(f.snippets.iter().map(|sn| sn.hotkey.clone()))
                })
                .filter(|h| !h.is_empty())
                .collect();
            let n = all.len();
            all.sort();
            all.dedup();
            (n, all.len())
        };

        // From the folder's own pop-over: merged into it, nothing new.
        let back = crate::importer::read_snippets_file(&path).unwrap();
        let r = merge_folders(&mut store, back, Some(first.id));
        assert_eq!(
            r,
            Imported {
                skipped: snippets_before,
                ..Default::default()
            }
        );
        assert_eq!(store.folders.len(), folders_before);
        assert_eq!(store.folders[0].snippets.len(), snippets_before);

        // From All snippets: the folder of the same name takes it, again nothing new.
        let back = crate::importer::read_snippets_file(&path).unwrap();
        let r = merge_folders(&mut store, back, None);
        assert_eq!((r.new_folders, r.snippets), (0, 0));
        assert_eq!(store.folders.len(), folders_before);
        let (n, distinct) = shortcuts(&store);
        assert_eq!(n, distinct, "no shortcut is assigned twice");

        // Into another folder: the snippets are copied, but their shortcuts are not.
        let other = store.folders[1].id;
        let back = crate::importer::read_snippets_file(&path).unwrap();
        let had_keys = back.folders[0]
            .snippets
            .iter()
            .filter(|sn| !sn.hotkey.is_empty())
            .count();
        let r = merge_folders(&mut store, back, Some(other));
        assert_eq!(r.snippets, snippets_before);
        assert_eq!(r.cleared_shortcuts, had_keys);
        assert_eq!(store.folders.len(), folders_before);
        let (n, distinct) = shortcuts(&store);
        assert_eq!(n, distinct);

        // A renamed copy is a new folder, still without the taken shortcuts.
        let mut renamed = crate::importer::read_snippets_file(&path).unwrap();
        renamed.folders[0].name = "Replies (copy)".into();
        let r = merge_folders(&mut store, renamed, None);
        assert_eq!(r.new_folders, 1);
        assert_eq!(r.cleared_shortcuts, had_keys + 1);
        let (n, distinct) = shortcuts(&store);
        assert_eq!(n, distinct);
        let ids: std::collections::HashSet<u64> = store
            .folders
            .iter()
            .flat_map(|f| std::iter::once(f.id).chain(f.snippets.iter().map(|s| s.id)))
            .collect();
        assert_eq!(
            ids.len(),
            store.folders.len()
                + store
                    .folders
                    .iter()
                    .map(|f| f.snippets.len())
                    .sum::<usize>(),
            "fresh ids"
        );
    }

    /// Security review: every import (Snippets screen and welcome) asks once before the file's
    /// shortcuts are turned on, lists them in the question, and registers them only after a yes.
    #[test]
    fn an_imports_shortcuts_wait_for_one_yes() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("import-ask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pack.json");
        let pack = |name: &str| {
            format!(
                r#"[{{"id": 1, "name": "{name}", "enabled": true, "snippets": [
                    {{"id": 1, "title": "paste", "content": "x", "hotkey": "CmdOrCtrl+V"}},
                    {{"id": 2, "title": "Sign-off", "content": "y", "hotkey": "CmdOrCtrl+Alt+Shift+K"}}
                ]}}]"#
            )
        };
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::test_app(&ctx);
        let has = |app: &crate::app::ShelfApp, key: &str| {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .flat_map(|f| f.snippets.iter())
                .any(|sn| sn.hotkey == key)
        };

        // No: nothing is set, nothing registered.
        std::fs::write(&path, pack("Pack one")).unwrap();
        let applied = app.hotkeys.applied.len();
        let mut asked = Vec::new();
        let r = app
            .import_from(&path, None, |o| {
                asked = o.to_vec();
                false
            })
            .unwrap();
        assert_eq!(asked.len(), 1, "only the usable one is offered");
        let question = super::turn_on_question(&asked);
        assert!(question.contains("Sign-off"), "{question}");
        assert!(question.contains("trust where the file came from"));
        assert_eq!((r.turned_on, r.refused_shortcuts), (0, 1));
        assert!(!has(&app, "CmdOrCtrl+Alt+Shift+K") && !has(&app, "CmdOrCtrl+V"));
        assert_eq!(app.hotkeys.applied.len(), applied, "nothing registered");

        // Yes: the usable one is set and registered; the refused one never.
        std::fs::write(&path, pack("Pack two")).unwrap();
        let r = app.import_from(&path, None, |_| true).unwrap();
        assert_eq!(r.turned_on, 1);
        assert!(has(&app, "CmdOrCtrl+Alt+Shift+K") && !has(&app, "CmdOrCtrl+V"));
        assert_eq!(app.hotkeys.applied.len(), applied + 1);
        let last = app.hotkeys.applied.last().unwrap();
        assert!(last.iter().any(|(t, _)| t == "CmdOrCtrl+Alt+Shift+K"));
        assert!(!last.iter().any(|(t, _)| t == "CmdOrCtrl+V"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The message after an import, in both languages.
    #[test]
    fn import_messages_say_what_was_skipped() {
        use crate::i18n::{Language, set_language};
        use crate::importer::{Imported, imported_message};
        set_language(Language::English);
        assert_eq!(
            imported_message(
                &Imported {
                    skipped: 3,
                    ..Default::default()
                },
                Some("Replies")
            ),
            "Nothing new: those snippets are already here."
        );
        assert_eq!(
            imported_message(
                &Imported {
                    snippets: 2,
                    skipped: 1,
                    ..Default::default()
                },
                Some("Replies")
            ),
            "Added to “Replies”: 2 snippets. 1 was already there and was skipped."
        );
        assert_eq!(
            imported_message(
                &Imported {
                    new_folders: 1,
                    snippets: 1,
                    cleared_shortcuts: 2,
                    ..Default::default()
                },
                None
            ),
            "Added 1 folder with 1 snippet. The file came with 2 shortcuts. 2 shortcuts were \
             already in use and were left empty."
        );
        assert_eq!(
            imported_message(
                &Imported {
                    snippets: 4,
                    ..Default::default()
                },
                None
            ),
            "Added 4 snippets."
        );
        set_language(Language::Portuguese);
        assert_eq!(
            imported_message(
                &Imported {
                    snippets: 1,
                    ..Default::default()
                },
                Some("Respostas")
            ),
            "Adicionado a “Respostas”: 1 snippet."
        );
        set_language(Language::English);
    }

    /// The check-picture hooks open the right screen.
    #[test]
    fn hooks_open_their_screen() {
        let var = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(
            super::hook_tab(var(&[("CLIPCRAFT_OPEN_POPOVER", "folder")])),
            Some(Tab::Snippets)
        );
        assert_eq!(
            super::hook_tab(var(&[("CLIPCRAFT_CONFIRM", "delete-snippet")])),
            Some(Tab::Snippets)
        );
        assert_eq!(
            super::hook_tab(var(&[("CLIPCRAFT_CONFIRM", "delete-secret")])),
            Some(Tab::Secrets)
        );
        assert_eq!(
            super::hook_tab(var(&[("CLIPCRAFT_OPEN_DIALOG", "replace-value")])),
            Some(Tab::Secrets)
        );
        assert_eq!(
            super::hook_tab(var(&[("CLIPCRAFT_OPEN_DIALOG", "clear")])),
            None
        );
        assert_eq!(super::hook_tab(var(&[])), None);
    }

    /// #366: the Snippets list reads its keys from the keymap, exactly: ⌘N moved to another key
    /// makes a snippet there and no longer on ⌘N, and the key does nothing with ⇧ or ⌥ added.
    #[test]
    fn a_remapped_snippets_key_works_and_the_old_one_and_its_ghosts_do_not() {
        use crate::keymap::tests::{chord_press, remap};
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = four(&ctx);
        let count = |app: &ShelfApp| -> usize {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .map(|f| f.snippets.len())
                .sum()
        };
        let mut t = 1.0;
        let mut press = |app: &mut ShelfApp, text: &str| {
            let (key, mods) = chord_press(text);
            t += 0.1;
            frame_mods(
                &ctx,
                app,
                t,
                egui::Modifiers::NONE,
                vec![key_with(key, mods)],
            );
        };
        let _moved = remap(&[("snippets.new", "Mod+Alt+J")]);
        let four = count(&app);
        press(&mut app, "Mod+N");
        assert_eq!(count(&app), four, "the old key makes nothing");
        press(&mut app, "Mod+Shift+Alt+J");
        assert_eq!(
            count(&app),
            four,
            "the new key with Shift added is another key"
        );
        press(&mut app, "Mod+Alt+J");
        assert_eq!(count(&app), four + 1, "the new key makes a snippet");
    }
}
