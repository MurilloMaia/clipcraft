//! The undo toast and the Clear dialog, the demo data, and small drawing helpers. (The sidebar
//! and the status bar are in `shell.rs`.)

use crate::app::ShelfApp;
use crate::platform;
use crate::store::{self, Clip, ClipData, Store, ThemeChoice, hash_image, now_secs};
use crate::sync::LockExt;
use eframe::egui::{self, Align2, RichText, Sense, vec2};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

/// Pictures handed to egui: history and snippet pictures, and app icons.
#[derive(Default)]
pub(crate) struct Media {
    /// Pictures of history items and snippets by id, made smaller for the screen.
    pub(crate) textures: HashMap<u64, egui::TextureHandle>,
    /// App icons by path (None = this system gave none), and how many may still load this frame.
    pub(crate) app_icons: HashMap<String, Option<egui::TextureHandle>>,
    pub(crate) icon_budget: usize,
    /// When (a real, monotonic clock: egui's own time only moves in a drawn pass, and a hidden
    /// window runs none) a window was last drawn. `None` until the first look, which starts
    /// the count, so a window that begins hidden in the tray is let go of too.
    last_drawn: Option<Instant>,
    /// The timeout had passed at the last `logic` call with no frame drawn since. An idle
    /// window that is still on screen also draws nothing, so the eviction waits for a second
    /// `logic` call with no frame in between before it believes the window is hidden.
    hidden_candidate: bool,
}

/// How long after the first sign of a hidden window `logic` looks again to confirm it.
pub(crate) const EVICT_CONFIRM_SECS: f64 = 1.0;

/// How long the window must stay hidden before the pictures and app icons held for it are let
/// go (#348). Short enough that the memory comes back, long enough that a quick hide and show
/// (the pop-up) never reloads anything.
pub(crate) const EVICT_AFTER_HIDDEN_SECS: f64 = 30.0;

/// The app path whose icon a row shows over its tile: only with the setting on, never for a
/// secret, and only when the item has a source.
pub(crate) fn source_icon_path(on: bool, c: &Clip) -> Option<&str> {
    if !on || c.secret_id().is_some() {
        return None;
    }
    c.source.as_ref().map(|a| a.path.as_str())
}

impl Media {
    /// A window was drawn at `now`: it is not hidden.
    pub(crate) fn note_drawn(&mut self, now: Instant) {
        self.last_drawn = Some(now);
        self.hidden_candidate = false;
    }

    /// Whether the eviction is waiting to confirm the window is hidden: the caller asks for a
    /// repaint [`EVICT_CONFIRM_SECS`] later, which a shown window draws and a hidden one doesn't.
    pub(crate) fn eviction_pending(&self) -> bool {
        self.hidden_candidate
    }

    /// Once no window has been drawn for [`EVICT_AFTER_HIDDEN_SECS`], let go of every picture and
    /// app icon (they load again, a few per frame, the next time a list is drawn) and return the
    /// ids of the textures that went, so the caller can free them on the GPU right away: egui
    /// only does it in the next painted frame, and a hidden window paints none (#348).
    pub(crate) fn evict_if_hidden(&mut self, now: Instant) -> Vec<egui::TextureId> {
        let last = *self.last_drawn.get_or_insert(now);
        if now.saturating_duration_since(last).as_secs_f64() < EVICT_AFTER_HIDDEN_SECS {
            self.hidden_candidate = false;
            return Vec::new();
        }
        // An idle window on screen draws nothing either; a frame drawn before the next look
        // (`note_drawn`) clears this, so only a window that stays undrawn loses its pictures.
        if !self.hidden_candidate {
            self.hidden_candidate = true;
            return Vec::new();
        }
        self.hidden_candidate = false;
        let pictures = self.textures.drain().map(|(_, t)| t.id());
        let icons = self.app_icons.drain().filter_map(|(_, t)| Some(t?.id()));
        // The "this system gave none" answers go too: asked again on the next show.
        pictures.chain(icons).collect()
    }

    /// An app's icon (loaded a few per frame so long lists stay smooth).
    pub(crate) fn app_icon(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        if path.is_empty() {
            return None;
        }
        if let Some(t) = self.app_icons.get(path) {
            return t.clone();
        }
        if self.icon_budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.icon_budget -= 1;
        let tex = crate::platform::app_icon_rgba(path).map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            ctx.load_texture(
                format!("app-icon-{path}"),
                img,
                egui::TextureOptions::LINEAR,
            )
        });
        self.app_icons.insert(path.to_string(), tex.clone());
        tex
    }

    /// The icon of the app a history item came from, for the row widget: nothing when the
    /// setting is off, for a secret, with no known source, or while the system gives none.
    pub(crate) fn source_icon(
        &mut self,
        ctx: &egui::Context,
        on: bool,
        c: &Clip,
    ) -> Option<egui::TextureId> {
        let path = source_icon_path(on, c)?;
        self.app_icon(ctx, path).map(|t| t.id())
    }

    /// A history item's or snippet's picture, at most 640 pixels across (made the first time).
    pub(crate) fn texture(
        &mut self,
        ctx: &egui::Context,
        store: &Mutex<Store>,
        id: u64,
    ) -> Option<egui::TextureHandle> {
        if let Some(t) = self.textures.get(&id) {
            return Some(t.clone());
        }
        let img = store.lock_or_recover().image(id)?;
        let (w, h, rgba) = (img.0, img.1, &img.2);
        let buf = image::RgbaImage::from_raw(w as u32, h as u32, rgba.clone())?;
        let max = 640;
        let buf = if w > max || h > max {
            let scale = max as f32 / (w.max(h) as f32);
            image::imageops::thumbnail(&buf, (w as f32 * scale) as u32, (h as f32 * scale) as u32)
        } else {
            buf
        };
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [buf.width() as usize, buf.height() as usize],
            buf.as_raw(),
        );
        let tex = ctx.load_texture(format!("clip-{id}"), color, egui::TextureOptions::LINEAR);
        self.textures.insert(id, tex.clone());
        Some(tex)
    }
}

/// The dialogs drawn over the whole window, while open.
#[derive(Default)]
pub(crate) struct Dialogs {
    /// "Clear history?" is open.
    pub(crate) confirm_clear: bool,
    /// "Set the old history aside and start fresh?" is open: the time (seconds) its new name
    /// was made from.
    pub(crate) confirm_set_aside: Option<u64>,
    /// The welcome sheet, on its current page.
    pub(crate) welcome: Option<crate::onboarding::Welcome>,
    /// "Restore factory settings", at its current step.
    pub(crate) reset: Option<crate::onboarding::ResetDialog>,
    /// "ClipCraft is still running", shown the first time the window is closed.
    pub(crate) close_hint: bool,
    /// The sheet that asks for a snippet's `{ask:...}` fields before it is pasted (#225).
    pub(crate) ask: Option<crate::ask_ui::AskSheet>,
    /// "Restore from a backup" or "Import from …", showing what it will do (#217).
    pub(crate) data: Option<crate::data_ui::DataDialog>,
    /// The "Paste as" chooser (#224) is open for these items.
    pub(crate) transform: Option<crate::transform_ui::Target>,
    /// "May this tool change your snippet?" (#316) is open: the id of the question it shows.
    pub(crate) ai_confirm: Option<u64>,
    /// When it showed that question (egui's clock): "Allow change" works only after
    /// `ai_confirm_ui::ARM_SECS`.
    pub(crate) ai_confirm_since: f64,
    /// What the question dialog is showing, so a different one starts again (Deny focused, the
    /// time to wait): one question, or the list of one tool's (#359), and the tool.
    pub(crate) ai_confirm_shape: Option<(bool, String)>,
    /// The questions the list showed last frame: one that was not among them starts the wait
    /// again, so Allow all never allows a row the person has not had on screen for the wait.
    pub(crate) ai_confirm_seen: Vec<u64>,
    /// "Allow this tool's changes for 10 minutes" is ticked (#359).
    pub(crate) ai_confirm_trust: bool,
}

impl ShelfApp {
    /// "Deleted · Undo" for a few seconds after a history item or snippet was deleted, however
    /// it was deleted. ⌘Z (Ctrl+Z) does the same while it shows.
    pub(crate) fn draw_undo(&mut self, ctx: &egui::Context) {
        use crate::theme::{self as th, Hint};
        let now = ctx.input(|i| i.time);
        let Some(until) = self.toasts.undo.as_ref().map(|u| u.until) else {
            return;
        };
        // Over, or the history was cleared since (by hand, periodically or by a reset).
        if !self.undo_open(ctx) {
            self.toasts.undo = None;
            return;
        }
        // A newer message toast is showing in its place (⌘Z still undoes).
        if self.toasts.front(ctx) != Some(crate::toast::Front::Undo) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let pal = th::pal(ctx);
        let left = (until - now) as f32;
        let label = self
            .toasts
            .undo
            .as_ref()
            .map(|u| u.deleted.label())
            .unwrap_or_default();
        let mut undo = false;
        let column = self.toast_rect(ctx);
        let area = egui::Area::new(egui::Id::unique("undo-toast"))
            // The bottom centre of the list column, like every toast (spec §4.13).
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(crate::toast::toast_anchor(
                column,
                ctx.content_rect().bottom(),
            ))
            .constrain(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                // The Slate toast (spec §4.13, `08-01`): its card and shadow come from the theme's
                // palette (no shadow in High contrast).
                crate::widgets::toast_frame(&pal).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (icon, color) =
                            crate::widgets::toast_icon(&pal, crate::widgets::ToastLook::Deleted);
                        crate::widgets::toast_leading_icon(ui, icon, color);
                        crate::widgets::toast_text(ui, &label, None);
                        if crate::widgets::text_button(
                            ui,
                            "Undo",
                            crate::keymap::shown("window.undo_delete").as_deref(),
                        )
                        .hint_action("window.undo_delete")
                        .clicked()
                        {
                            undo = true;
                        }
                        // How long "Undo" is still offered.
                        let (r, _) =
                            ui.allocate_exact_size(vec2(16.0, th::tok::CONTROL_H), Sense::hover());
                        th::ring(
                            ui.painter(),
                            r.center(),
                            6.0,
                            left / crate::undo::UNDO_SECS as f32,
                            pal.border_subtle,
                            pal.text_tertiary,
                            1.5,
                        );
                    });
                });
            });
        crate::tour_ui::TourAnchor::tour_anchor(area.response, crate::tour_ui::Anchor::UndoToast);
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if undo {
            self.undo_delete(ctx);
        }
    }

    /// "Clear history?" (`07-01`, `07-11`): Clear everything (Danger outline) at the far left,
    /// then Cancel and Keep pinned, clear the rest (Danger fill) in this system's order. Cancel is
    /// the safe default: it has the focus, so Enter or Space presses it, and Tab goes from it to
    /// Keep pinned, then Clear everything (never straight to the most destructive choice).
    pub(crate) fn clear_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("confirm-clear");
        if !self.dialogs.confirm_clear {
            forget_focus(ctx, modal_id);
            return;
        }
        let wipes_clipboard = self.store.lock_or_recover().settings.clear_system_clipboard;
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
            match clear_dialog_body(ui, wipes_clipboard, modal_id) {
                Some(ClearChoice::Cancel) => self.dialogs.confirm_clear = false,
                Some(ClearChoice::KeepPinned) => {
                    self.clear_history(true);
                    self.dialogs.confirm_clear = false;
                }
                Some(ClearChoice::Everything) => {
                    self.clear_history(false);
                    self.dialogs.confirm_clear = false;
                }
                None => {}
            }
        });
        if resp.should_close() {
            self.dialogs.confirm_clear = false;
        }
    }
}

impl ShelfApp {
    /// Open "Set the old history aside and start fresh?" (only when it is offered).
    /// Never in practice mode (docs/specs/tours.md §4.3).
    pub(crate) fn ask_set_history_aside(&mut self) {
        // Never by a tour itself either: `start-fresh` points at Start fresh… and never
        // presses it (docs/specs/tours.md §4.1).
        if self.practising() || self.tours.acting {
            return;
        }
        if self.store.lock_or_recover().history_can_be_set_aside() {
            self.dialogs.confirm_set_aside = Some(now_secs());
        }
    }

    /// "Set the old history aside and start fresh?": what happens to the old file (kept, with
    /// its new name; nothing deleted), then Cancel (the default, with the focus) and the
    /// confirm. It is offered only while history.db couldn't be read or is from a newer
    /// ClipCraft.
    pub(crate) fn set_aside_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("confirm-set-aside");
        let Some(secs) = self.dialogs.confirm_set_aside else {
            forget_focus(ctx, modal_id);
            return;
        };
        let newer = {
            let s = self.store.lock_or_recover();
            if !s.history_can_be_set_aside() {
                drop(s);
                self.dialogs.confirm_set_aside = None;
                return;
            }
            s.newer_history.is_some()
        };
        let name = Store::history_aside_name(secs);
        let mut choice = None;
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
            choice = set_aside_dialog_body(ui, newer, &name, modal_id);
        });
        match choice {
            Some(true) => {
                self.dialogs.confirm_set_aside = None;
                let done = self.store.lock_or_recover().set_history_aside(secs);
                match done {
                    Ok(name) => self.toasts.success(
                        ctx,
                        crate::i18n::tf(
                            "Started a new history. The old one is kept as {}.",
                            &[&name],
                        ),
                    ),
                    Err(e) => self.toasts.error(
                        ctx,
                        crate::i18n::t("Couldn't set the old history aside and start fresh."),
                        Some(e.to_string()),
                    ),
                }
            }
            Some(false) => self.dialogs.confirm_set_aside = None,
            None if resp.should_close() => self.dialogs.confirm_set_aside = None,
            None => {}
        }
    }
}

/// The texts of "Set the old history aside and start fresh?"'s buttons: (cancel, confirm).
pub const SET_ASIDE_BUTTONS: (&str, &str) = ("Cancel", "Set aside and start fresh");

/// The inside of "Set the old history aside and start fresh?": title, why, what happens to the
/// old file (`name`), and the buttons. Some(true): confirmed; Some(false): cancelled.
pub fn set_aside_dialog_body(
    ui: &mut egui::Ui,
    newer: bool,
    name: &str,
    modal_id: egui::Id,
) -> Option<bool> {
    use crate::i18n::{t, tf};
    use crate::theme::{Step, Weight};
    let pal = crate::theme::pal(ui.ctx());
    let (cancel, confirm) = SET_ASIDE_BUTTONS;
    let buttons = crate::widgets::dialog_buttons_width(ui, cancel, confirm, None) + 40.0;
    ui.set_width(buttons.max(crate::theme::tok::DIALOG_W_FORM) - 40.0);
    ui.spacing_mut().item_spacing.y = 12.0;
    crate::theme::dialog_title(ui, t("Set the old history aside and start fresh?"));
    let body = |ui: &mut egui::Ui, text: &str| {
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .font(crate::theme::font_at(ui.ctx(), Step::Body, Weight::Regular))
                    .color(pal.text_secondary),
            )
            .wrap(),
        );
    };
    body(
        ui,
        if newer {
            t(
                "The history in your data folder was saved by a newer ClipCraft, so this one can't use it and new copies aren't saved.",
            )
        } else {
            t(
                "The history in your data folder (history.db) couldn't be read, so new copies aren't saved.",
            )
        },
    );
    body(
        ui,
        &tf(
            "The old file is kept: it is renamed to {} in the same folder. Nothing is deleted. A new history starts with what you copied since ClipCraft opened.",
            &[&name],
        ),
    );
    crate::widgets::status(
        ui,
        crate::widgets::StatusKind::Info,
        t(
            "To go back to the old history later, see “If your history can't be read” in the README.",
        ),
    );
    let b =
        crate::widgets::dialog_buttons(ui, cancel, confirm, crate::widgets::Kind::Primary, None);
    let cancel = crate::theme::Hint::hint_action(b.cancel, "dialog.cancel");
    focus_once(ui, modal_id, &cancel);
    if cancel.clicked() {
        Some(false)
    } else if b.confirm.clicked() {
        Some(true)
    } else {
        None
    }
}

/// What was chosen in "Clear history?".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClearChoice {
    Cancel,
    KeepPinned,
    Everything,
}

/// The texts of "Clear history?"'s buttons: (cancel, confirm, the third at the far left).
pub const CLEAR_BUTTONS: (&str, &str, &str) =
    ("Cancel", "Keep pinned, clear the rest", "Clear everything");

/// The width of "Clear history?": 480 (its three buttons need more than a confirm's 400 in both
/// languages, `07-01` and `07-11`), wider only if the buttons need it.
pub fn clear_dialog_width(ui: &egui::Ui) -> f32 {
    let (cancel, confirm, extra) = CLEAR_BUTTONS;
    let buttons = crate::widgets::dialog_buttons_width(ui, cancel, confirm, Some(extra)) + 40.0;
    buttons.max(crate::theme::tok::DIALOG_W_FORM)
}

/// The inside of "Clear history?": title, what it does, the warning, and the buttons. Returns
/// what was pressed.
pub fn clear_dialog_body(
    ui: &mut egui::Ui,
    wipes_clipboard: bool,
    modal_id: egui::Id,
) -> Option<ClearChoice> {
    use crate::theme::{Step, Weight};
    let pal = crate::theme::pal(ui.ctx());
    ui.set_width(clear_dialog_width(ui) - 40.0);
    ui.spacing_mut().item_spacing.y = 12.0;
    crate::theme::dialog_title(ui, crate::i18n::t("Clear history?"));
    ui.add(
        egui::Label::new(
            RichText::new(crate::i18n::t(
                "This removes what you copied. Pinned items can stay.",
            ))
            .font(crate::theme::font_at(ui.ctx(), Step::Body, Weight::Regular))
            .color(pal.text_secondary),
        )
        .wrap(),
    );
    let warning = if wipes_clipboard {
        crate::i18n::t("This can't be undone. What is on the system clipboard now is cleared too.")
    } else {
        crate::i18n::t("This can't be undone.")
    };
    crate::widgets::status(ui, crate::widgets::StatusKind::Danger, warning);
    let (cancel, confirm, extra) = CLEAR_BUTTONS;
    let b = crate::widgets::dialog_buttons(
        ui,
        cancel,
        confirm,
        crate::widgets::Kind::DangerFill,
        Some((extra, crate::widgets::Kind::Danger)),
    );
    let cancel = crate::theme::Hint::hint_action(b.cancel, "dialog.cancel");
    focus_once(ui, modal_id, &cancel);
    use crate::tour_ui::{Anchor, TourAnchor};
    let keep_pinned = b.confirm.tour_anchor(Anchor::ClearDialogKeepPinned);
    let everything = b
        .extra
        .map(|r| r.tour_anchor(Anchor::ClearDialogEverything));
    if cancel.clicked() {
        Some(ClearChoice::Cancel)
    } else if keep_pinned.clicked() {
        Some(ClearChoice::KeepPinned)
    } else if everything.is_some_and(|r| r.clicked()) {
        Some(ClearChoice::Everything)
    } else {
        None
    }
}

/// Give a dialog's safe button (Cancel) the keyboard focus once, as the dialog opens, so Enter
/// or Space cancels instead of doing something that can't be taken back.
pub fn focus_once(ui: &egui::Ui, dialog: egui::Id, button: &egui::Response) {
    let key = dialog.with("safe-focus");
    if ui.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        return;
    }
    // Ask until it sticks (a field behind the dialog may ask for the focus in the same frame),
    // then leave the focus to the person.
    if ui.memory(|m| m.has_focus(button.id)) {
        ui.data_mut(|d| d.insert_temp(key, true));
    } else {
        button.request_focus();
    }
}

/// The dialog closed: focus its safe button again the next time it opens.
pub fn forget_focus(ctx: &egui::Context, dialog: egui::Id) {
    ctx.data_mut(|d| d.remove::<bool>(dialog.with("safe-focus")));
}

/// The countdown ring beside "Hide": how long until a shown value is masked again.
pub fn reveal_ring(ui: &mut egui::Ui, shown_at: f64) {
    use crate::app::REVEAL_SECS;
    let pal = crate::theme::pal(ui.ctx());
    let now = ui.input(|i| i.time);
    let left = (REVEAL_SECS - (now - shown_at)).clamp(0.0, REVEAL_SECS);
    let secs = left.ceil() as u64;
    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    let track = pal.border_subtle;
    crate::theme::ring(
        ui.painter(),
        r.center(),
        9.0,
        (left / REVEAL_SECS) as f32,
        track,
        pal.temporary,
        2.0,
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        secs.to_string(),
        egui::FontId::proportional(11.0),
        pal.temporary,
    );
    resp.on_hover_text(crate::i18n::tf("Hidden again in {} s", &[&secs]));
}

// ------------------------------------------------------------------ helpers

/// A shortcut as the keys to press, as this computer names them: ["⌘", "⇧", "V"] on a Mac,
/// ["Ctrl", "Shift", "V"] elsewhere. A key with a longer name ("F5", "SPACE") stays whole.
pub fn hotkey_keys(hotkey: &str) -> Vec<String> {
    let pretty = platform::pretty_hotkey(hotkey);
    if cfg!(target_os = "macos") {
        const MODS: [char; 4] = ['⌘', '⌃', '⌥', '⇧'];
        let key: String = pretty.chars().skip_while(|c| MODS.contains(c)).collect();
        let mut out: Vec<String> = pretty
            .chars()
            .take_while(|c| MODS.contains(c))
            .map(|c| c.to_string())
            .collect();
        if !key.is_empty() {
            out.push(key);
        }
        out
    } else {
        pretty
            .split('+')
            .filter(|s| !s.is_empty())
            .map(std::string::ToString::to_string)
            .collect()
    }
}

/// Lay out a row of widgets centered in the space available (measured on the frame before).
pub fn centered_row(ui: &mut egui::Ui, id: egui::Id, add: impl FnOnce(&mut egui::Ui)) {
    let width: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let pad = ((ui.available_width() - width) / 2.0).max(0.0);
    let r = ui.horizontal(|ui| {
        ui.add_space(pad);
        add(ui);
    });
    let used = r.response.rect.width() - pad;
    if (used - width).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
}

/// Shows whether macOS lets us paste for the person, with the steps and the buttons to fix it
/// (#92, #94): what to switch on, to quit and reopen after, what to do when the switch already
/// shows on, then "Ask for permission" and "Open Accessibility settings" (System Settings opened
/// on that page through NSWorkspace). The paste-blocked banner shows this when "Fix…" opens it;
/// Settings → General, About and the welcome call it as it is.
pub fn paste_permission_row(ui: &mut egui::Ui) {
    use crate::widgets::{Kind, StatusKind, button, button_icon, status};
    if platform::can_paste() {
        status(
            ui,
            StatusKind::Success,
            crate::i18n::t("Allowed to paste into other apps"),
        );
        return;
    }
    let who = platform::permission_app_name();
    let msg = if who == "ClipCraft" {
        crate::i18n::t("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility.").to_string()
    } else {
        crate::i18n::tf(
            "Not allowed to paste yet: ClipCraft was started by “{}”, so macOS wants “{}” switched on under Privacy & Security → Accessibility.",
            &[&who, &who],
        )
    };
    let pal = crate::theme::pal(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add(
            egui::Label::new(
                RichText::new(msg)
                    .font(crate::theme::font_at(
                        ui.ctx(),
                        crate::theme::Step::Label,
                        crate::theme::Weight::Regular,
                    ))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        paste_permission_hints(ui, &who);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if button(ui, Kind::Secondary, "Ask for permission").clicked() {
                platform::ask_paste_permission();
            }
            if button_icon(
                ui,
                Kind::Secondary,
                Some(crate::icons::Icon::External),
                "Open Accessibility settings",
            )
            .clicked()
                && !platform::open_paste_permission_settings()
            {
                crate::toast::queue_error(ui.ctx(), crate::toast::settings_open_failed());
            }
        });
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(2));
}

/// The small print under "Not allowed to paste yet": restart after switching it on, and what
/// to do when the switch already shows on. macOS keeps the switch of an earlier build of the
/// app that it no longer matches to this one, so the old entry has to go first.
pub fn paste_permission_hints(ui: &mut egui::Ui, who: &str) {
    let pal = crate::theme::pal(ui.ctx());
    let font = crate::theme::font_at(
        ui.ctx(),
        crate::theme::Step::Label,
        crate::theme::Weight::Regular,
    );
    ui.add(
        egui::Label::new(
            RichText::new(crate::i18n::t(
                "After switching it on, quit ClipCraft and open it again.",
            ))
            .font(font.clone())
            .color(pal.text_secondary),
        )
        .wrap(),
    );
    if who == "ClipCraft" {
        ui.add(egui::Label::new(RichText::new(crate::i18n::t("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.")).font(font).color(pal.text_secondary)).wrap());
    }
}

/// The snippet a history item was pasted from, by its title (#373), while that snippet still
/// exists (`names` holds the titles of the snippets history items point to, with the secrets'
/// names: ids are never shared between kinds). An empty title is still a snippet. `None` for an
/// item that points to none, one whose snippet is gone (it is plain text then) and a hidden one.
pub fn snippet_title<'a>(
    c: &Clip,
    names: &'a std::collections::HashMap<u64, String>,
) -> Option<&'a str> {
    if c.sensitive.is_some() {
        return None;
    }
    names.get(&c.snippet?.id()).map(String::as_str)
}

pub fn clip_title(
    c: &Clip,
    st: &store::Settings,
    revealed: bool,
    names: &std::collections::HashMap<u64, String>,
) -> String {
    title_up_to(c, st, revealed, names, st.title_length.max(10))
}

/// The title for a History row: the whole first line, which the row cuts by its width (#37).
/// (Long lines are capped, so a huge copy is never laid out whole.)
/// What a screen reader says for a History or pop-up row (#41): its title, or "Hidden item"
/// while a hidden item is masked (not even its masked form), and a secret's name only.
pub fn spoken_title(
    c: &Clip,
    st: &store::Settings,
    revealed: bool,
    names: &std::collections::HashMap<u64, String>,
) -> String {
    // A pin the person named is read by its title, even while its text is hidden.
    if c.sensitive.is_some() && st.mask_sensitive && !revealed && c.pin_title().is_none() {
        return crate::i18n::t("Hidden item").to_string();
    }
    list_title(c, st, revealed, names)
}

pub fn list_title(
    c: &Clip,
    st: &store::Settings,
    revealed: bool,
    names: &std::collections::HashMap<u64, String>,
) -> String {
    title_up_to(c, st, revealed, names, 400)
}

/// What a row of a text item shows beside its title (#222, #232): a link is its host, with the
/// start of its path after it in a quiet colour; with Settings → "Show spaces and line breaks at
/// the ends" the marks for them go before and after, also quiet. Display only: the title a
/// screen reader hears and the text on the clipboard are the item's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowText {
    /// The title, or a link's host.
    pub title: String,
    /// A link's path, ` · /docs/…` (quiet, right after the title); empty for anything else.
    pub tail: String,
    /// Marks for the blanks at the start of the text (quiet, before the title).
    pub before: String,
    /// Marks for the blanks at the end of a one-line text (quiet, after everything).
    pub after: String,
}

/// The row's text for a clip: `list_title` unless it is a link or has marks to show. Hidden
/// items, pictures and secrets are never touched.
pub fn row_text(
    c: &Clip,
    st: &store::Settings,
    revealed: bool,
    names: &std::collections::HashMap<u64, String>,
) -> RowText {
    let mut out = RowText {
        title: list_title(c, st, revealed, names),
        ..RowText::default()
    };
    // Copied files: the name or the count, then the folder they are in, quietly (#221).
    if let Some(paths) = c.files() {
        let folder = clipcraft_model::files::folder_line(paths);
        if !folder.is_empty() {
            out.tail = format!(" · {folder}");
        }
        return out;
    }
    let Some(text) = c.text().filter(|_| c.sensitive.is_none()) else {
        return out;
    };
    // A pin with a title shows the title, and the start of its text quietly after it (#228).
    if c.pin_title().is_some() {
        let line = first_line(text, 120);
        if !line.is_empty() {
            out.tail = format!(" · {line}");
        }
        return out;
    }
    // A snippet's item: its name, then the start of the text, quietly.
    if snippet_title(c, names).is_some_and(|n| !n.trim().is_empty()) {
        let line = first_line(text, 120);
        if !line.is_empty() {
            out.tail = format!(" · {line}");
        }
        return out;
    }
    if let Some((host, path)) = clipcraft_text::link::row_parts(text) {
        out.title = host;
        if !path.is_empty() {
            out.tail = format!(" · {path}");
        }
    }
    if st.show_marks {
        (out.before, out.after) = crate::marks::row_marks(text);
    }
    out
}

/// The first non-empty line of `text`, at most `n` characters.
fn first_line(text: &str, n: usize) -> String {
    text.trim()
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(n)
        .collect()
}

fn title_up_to(
    c: &Clip,
    st: &store::Settings,
    revealed: bool,
    names: &std::collections::HashMap<u64, String>,
    n: usize,
) -> String {
    if let Some(title) = c.pin_title() {
        return title.chars().take(n).collect();
    }
    // An item pasted from a snippet is called by the snippet's name (#373).
    if let Some(name) = snippet_title(c, names)
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        return name.chars().take(n).collect();
    }
    match &c.data {
        ClipData::Image { .. } | ClipData::Files { .. } => c.display_name().unwrap_or_default(),
        ClipData::Secret { secret_id } => names
            .get(secret_id)
            .cloned()
            .unwrap_or_else(|| "Secret".into()),
        ClipData::Text(t) => {
            if let Some(k) = c.sensitive
                && st.mask_sensitive
                && !revealed
            {
                return format!("{} — {}", k.label(), store::mask(t, k));
            }
            let line = t
                .trim()
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("");
            let mut out: String = line.chars().take(n).collect();
            if line.chars().count() > n || t.trim().lines().count() > 1 {
                out.push('…');
            }
            out
        }
    }
}

/// How long ago, in a row's 44-point time slot (spec §4.3): "now", "32 s", "2 min", "3 h",
/// "1 d" (number, no-break space, unit).
pub fn short_ago(t: u64) -> String {
    let d = now_secs().saturating_sub(t);
    let s = match d {
        0..=9 => return crate::i18n::t("now").to_string(),
        10..=59 => crate::i18n::tf("{} s", &[&d]),
        60..=3599 => crate::i18n::tf("{} min", &[&(d / 60)]),
        3600..=86_399 => crate::i18n::tf("{} h", &[&(d / 3600)]),
        _ => crate::i18n::tf("{} d", &[&(d / 86_400)]),
    };
    s.replacen(' ', "\u{a0}", 1)
}

/// The time a temporary item has left, beside its ring in the list (#39): "40 s", "12 min",
/// "1 h".
pub fn time_left(s: u64) -> String {
    if s >= 3600 {
        crate::i18n::tf("{} h", &[&(s / 3600)])
    } else if s >= 60 {
        crate::i18n::tf("{} min", &[&(s / 60)])
    } else {
        crate::i18n::tf("{} s", &[&s])
    }
}

pub fn short_dur(s: u64) -> String {
    if s >= 3600 {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

/// A part that folds away under a section header with a chevron (#36), in place of egui's
/// own collapsing header: the Slate disclosure (`widgets::disclosure_header`, 32 high, Space /
/// Enter toggles it). The open state is kept under `id_salt`; the text goes through `t`.
pub fn fold_section<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &str,
    count: Option<usize>,
    default_open: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );
    let openness = state.openness(ui.ctx());
    let text = crate::i18n::t(text);
    let label = match count {
        Some(n) => format!("{text}  {n}"),
        None => text.to_string(),
    };
    if crate::widgets::disclosure_header(ui, &label, openness).clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, add).map(|r| r.inner)
}

/// How long a text is: "196 characters · 20 words · 9 lines" (the singular for 1).
pub fn text_size(text: &str, with_lines: bool) -> String {
    use crate::i18n::tn;
    let mut parts = vec![
        tn(text.chars().count(), "{} character", "{} characters"),
        tn(text.split_whitespace().count(), "{} word", "{} words"),
    ];
    if with_lines {
        parts.push(tn(text.lines().count().max(1), "{} line", "{} lines"));
    }
    parts.join(" · ")
}

/// The quiet "a new version is out" dot (#74), on the Settings tab and beside About: the 6-point
/// `accent_fill` dot (`widgets::update_dot`), ringed in the bar's colour so it stays a separate
/// dot on the tab's pill.
pub(crate) fn update_dot_at(p: &egui::Painter, center: egui::Pos2, pal: &crate::theme::Pal) {
    p.circle_filled(center, 4.5, pal.surface);
    crate::widgets::update_dot(p, center);
}

pub fn window_icon() -> egui::IconData {
    let icon = crate::app_icon::window();
    egui::IconData {
        rgba: icon.rgba,
        width: icon.size,
        height: icon.size,
    }
}

/// Nothing at all (no history, snippets or secrets), for pictures of the empty states.
pub fn empty_demo_store() -> Store {
    let mut s = Store::empty(None);
    s.settings.theme = ThemeChoice::Dark;
    s
}

/// Sample history for pictures taken by checks (never the person's real clipboard).
pub fn demo_store() -> Store {
    let mut s = Store::empty(None);
    s.settings.theme = ThemeChoice::Dark;
    let now = now_secs();
    let texts = [
        (
            "Meeting notes: move the launch review to Thursday 3pm and invite the design team.",
            30,
        ),
        ("https://example.com/docs/getting-started", 95),
        ("4111 1111 1111 1111", 12),
        (
            "git commit -m \"Fix toolbar spacing on small screens\"",
            400,
        ),
        ("221B Example Street\nSpringfield 01234", 1800),
        ("Tr0ub4dor&3x!", 8),
        ("The quick brown fox jumps over the lazy dog.", 4000),
        ("SELECT name, email FROM users WHERE active = 1;", 7200),
        ("Order #48213 — tracking 1Z999AA10123456784", 86_400),
        (
            "Thanks for the update! Let's sync tomorrow morning.",
            90_000,
        ),
        ("#4078FF", 100_000),
        ("cargo build --release", 120_000),
        ("Remember to water the plants", 200_000),
    ];
    for (t, age) in texts.iter().rev() {
        s.add_text(t.to_string());
        if let Some(c) = s.clips.first_mut() {
            c.created = now - age;
        }
    }
    let (w, h) = (320usize, 200usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            rgba.extend_from_slice(&[
                (60.0 + 180.0 * fx) as u8,
                (90.0 + 100.0 * fy) as u8,
                (220.0 - 120.0 * fx) as u8,
                255,
            ]);
        }
    }
    let hsh = hash_image(w, h, &rgba);
    s.add_image(w, h, rgba, hsh);
    if let Some(c) = s.clips.first_mut() {
        c.created = now - 240;
    }
    let img = s.clips.remove(0);
    s.clips.insert(2, img);
    if let Some(c) = s
        .clips
        .iter_mut()
        .find(|c| c.text().is_some_and(|t| t.starts_with("Order")))
    {
        c.pinned = true;
    }
    for c in &mut s.clips {
        if let Some(e) = c.expires_at.as_mut() {
            *e = now + 42;
        }
    }
    // Where some sample items "came from", for the pop-up's details.
    let apps = [
        ("Notes", "com.apple.Notes", "/System/Applications/Notes.app"),
        ("Safari", "com.apple.Safari", "/Applications/Safari.app"),
        (
            "Terminal",
            "com.apple.Terminal",
            "/System/Applications/Utilities/Terminal.app",
        ),
    ];
    for (i, c) in s.clips.iter_mut().enumerate() {
        let (name, id, path) = apps[i % apps.len()];
        if c.secret_id().is_none() {
            c.source = Some(store::AppRef {
                name: name.into(),
                id: id.into(),
                path: path.into(),
            });
            c.copies = 1 + (i as u32 * 3) % 5;
            c.first_copied = c.created.saturating_sub(3600 * (i as u64 + 1));
        }
    }
    s.folders = store::starter_folders(&mut s.next_id);
    // A folder with its own shortcut, a snippet with one, and a picture snippet.
    if let Some(f) = s.folders.first_mut() {
        f.hotkey = "CmdOrCtrl+Alt+R".into();
        if let Some(sn) = f.snippets.get_mut(1) {
            sn.hotkey = "CmdOrCtrl+Alt+S".into();
        }
    }
    let folder = s.folders.first().map(|f| f.id);
    if let Some(pic) = s.clips.iter().find(|c| c.is_image()).map(|c| c.id) {
        s.add_snippet_from_clip(pic, folder);
    }
    // CLIPCRAFT_NESTED: folders in folders and a snippet in no folder (#229), for check pictures.
    if crate::hooks::is_set("CLIPCRAFT_NESTED") {
        nested_demo(&mut s);
    }
    for (name, value) in [
        ("Wi-Fi at home", "sample-wifi-pass"),
        ("Bank card", "4000 0000 0000 0002"),
        ("GitHub token", "ghp_sampleSAMPLEsample0000"),
    ] {
        let _ = s.add_secret(name, value);
    }
    // Show one secret in the history, by name with its padlock.
    if let Some(id) = s
        .secrets
        .iter()
        .find(|x| x.name == "GitHub token")
        .map(|x| x.id)
    {
        s.add_secret_ref(id);
        let c = s.clips.remove(0);
        let mut c = c;
        c.created = now - 600;
        c.pinned = true;
        s.clips.insert(4, c);
    }
    // Some items shown as code, and a code snippet.
    let py = "import json\n\ndef load_settings(path):\n    # Read the settings file\n    with open(path) as f:\n        data = json.load(f)\n    return data.get(\"theme\", \"dark\")\n\nprint(load_settings(\"settings.json\"))";
    s.add_text(py.to_string());
    if !s.clips.is_empty() {
        let mut c = s.clips.remove(0);
        c.created = now - 150;
        c.lang = Some(crate::code::Lang::Python);
        c.source = Some(store::AppRef {
            name: "Terminal".into(),
            id: "com.apple.Terminal".into(),
            path: "/System/Applications/Utilities/Terminal.app".into(),
        });
        let at = 3.min(s.clips.len());
        s.clips.insert(at, c);
    }
    for c in &mut s.clips {
        if let Some(t) = c.text() {
            if t.starts_with("SELECT") {
                c.lang = Some(crate::code::Lang::Sql);
            } else if t.starts_with("git ") || t.starts_with("cargo ") {
                c.lang = Some(crate::code::Lang::Shell);
            }
        }
    }
    let json = "{\n    \"name\": \"clipcraft\",\n    \"version\": 1,\n    \"tags\": [\"clipboard\", \"snippets\"],\n    \"enabled\": true\n}";
    let sid = s.add_text_snippet(folder, "Sample config", json);
    if let Some(sn) = s.snippet_mut(sid) {
        sn.lang = Some(crate::code::Lang::Json);
        sn.description = "Starting settings file for a new project. Change the name and the tags before using it.".into();
    }
    // The status bar's "Last copy" line, as just after copying in Notes.
    s.last_copy = store::LastCopy {
        app: Some("Notes".into()),
        saved: true,
        reason: "",
        at: now,
    };
    s
}

/// Make the sample history `n` items longer, with older plain-text items at the end (for check
/// pictures of a long History, CLIPCRAFT_DEMO_ITEMS=10000). Never saved anywhere.
pub fn add_demo_items(s: &mut Store, n: usize) {
    let Some(template) = s
        .clips
        .iter()
        .find(|c| c.text().is_some() && c.sensitive.is_none())
        .cloned()
    else {
        return;
    };
    let oldest = s
        .clips
        .iter()
        .map(|c| c.created)
        .min()
        .unwrap_or_else(now_secs);
    s.clips.reserve(n);
    for i in 0..n {
        let text = format!(
            "Sample item {} of {n}: a line of text copied earlier",
            i + 1
        );
        let mut c = template.clone();
        c.id = s.next_id;
        s.next_id += 1;
        c.hash = store::hash_text(&text);
        c.data = ClipData::Text(text);
        c.pinned = false;
        c.lang = None;
        c.created = oldest.saturating_sub(60 * (i as u64 + 1));
        s.clips.push(c);
    }
    s.settings.max_history = s.settings.max_history.max(s.clips.len());
}

/// Sample folders in folders, and snippets in no folder (`CLIPCRAFT_NESTED`).
fn nested_demo(s: &mut Store) {
    // Sample text for check pictures: English only, as the other sample data.
    let en = |text: &'static str| text;
    let Some(replies) = s.folders.first().map(|f| f.id) else {
        return;
    };
    for (name, items) in [
        (
            en("Greetings"),
            [
                (en("Hello"), en("Hello! Thanks for reaching out.")),
                (en("Good morning"), en("Good morning, hope you are well.")),
            ],
        ),
        (
            en("Sign-offs"),
            [
                (en("Warm regards"), en("Warm regards,\nYour Name")),
                (en("See you soon"), en("See you soon!")),
            ],
        ),
    ] {
        let id = s.new_id();
        crate::folder_tree::add_folder(
            &mut s.folders,
            store::Folder {
                id,
                name: name.into(),
                enabled: true,
                ..Default::default()
            },
            Some(replies),
        );
        for (title, text) in items {
            s.add_text_snippet(Some(id), title, text);
        }
    }
    let work = s.new_id();
    crate::folder_tree::add_folder(
        &mut s.folders,
        store::Folder {
            id: work,
            name: en("Work").into(),
            enabled: true,
            collapsed: true,
            ..Default::default()
        },
        None,
    );
    let standups = s.new_id();
    crate::folder_tree::add_folder(
        &mut s.folders,
        store::Folder {
            id: standups,
            name: en("Standups").into(),
            enabled: true,
            ..Default::default()
        },
        Some(work),
    );
    s.add_text_snippet(
        Some(standups),
        en("Yesterday / today"),
        "Yesterday: …\nToday: …",
    );
    let loose = s.ensure_loose();
    s.add_text_snippet(
        Some(loose),
        en("Meeting link"),
        "https://meet.example.com/room",
    );
    s.add_text_snippet(
        Some(loose),
        en("Out of office"),
        en("I am away until Monday."),
    );
}

#[cfg(test)]
mod pin_title_tests {
    use super::*;

    /// #228: a pin with a title is read, listed and spoken by its title, also while its text is
    /// hidden; without a title, or unpinned, nothing changes.
    #[test]
    fn a_pinned_titles_is_what_the_row_and_a_screen_reader_say() {
        let mut s = Store::empty(None);
        s.add_text("first line\nsecond line".into());
        let st = s.settings.clone();
        let names = std::collections::HashMap::new();
        let id = s.clips[0].id;
        let plain = row_text(&s.clips[0], &st, false, &names);
        assert_eq!(plain.title, "first line…");
        s.clips[0].set_pinned(true);
        s.rename_clip(id, "Greeting");
        let c = s.clips[0].clone();
        let r = row_text(&c, &st, false, &names);
        assert_eq!(
            (r.title.as_str(), r.tail.as_str()),
            ("Greeting", " · first line")
        );
        assert_eq!(list_title(&c, &st, false, &names), "Greeting");
        assert_eq!(spoken_title(&c, &st, false, &names), "Greeting");
        // Hidden text: the title is still what it is called, and the text stays hidden.
        let mut hidden = c.clone();
        hidden.sensitive = Some(crate::store::Sensitive::Manual);
        let r = row_text(&hidden, &st, false, &names);
        assert_eq!((r.title.as_str(), r.tail.as_str()), ("Greeting", ""));
        assert_eq!(spoken_title(&hidden, &st, false, &names), "Greeting");
        // Unpinned: the text again.
        let mut loose = c;
        loose.set_pinned(false);
        assert_eq!(spoken_title(&loose, &st, false, &names), "first line…");
    }
}

#[cfg(test)]
mod tests {
    use super::{EVICT_AFTER_HIDDEN_SECS, Media};
    use std::time::{Duration, Instant};

    fn media_with_textures(ctx: &egui::Context) -> Media {
        let img = || egui::ColorImage::filled([2, 2], egui::Color32::WHITE);
        let mut m = Media::default();
        m.textures.insert(
            1,
            ctx.load_texture("t-1", img(), egui::TextureOptions::LINEAR),
        );
        m.app_icons.insert(
            "/Applications/A.app".into(),
            Some(ctx.load_texture("t-icon", img(), egui::TextureOptions::LINEAR)),
        );
        m.app_icons.insert("/Applications/None.app".into(), None);
        m
    }

    /// A drawn pass through egui's real `run_ui`.
    fn draw(ctx: &egui::Context, mut f: impl FnMut()) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |_ui| f());
        out.textures_delta.clear();
    }

    /// A fixed start and seconds after it, so a test drives the clock.
    fn at(base: Instant, secs: f64) -> Instant {
        base + Duration::from_secs_f64(secs)
    }

    /// #348: nothing is let go while a window is being drawn or soon after; once it has stayed
    /// hidden for the timeout, every picture and icon goes, and the ids come back so the GPU
    /// side can be freed too.
    #[test]
    fn media_is_kept_while_shown_and_let_go_after_the_hidden_timeout() {
        let ctx = egui::Context::default();
        let mut m = media_with_textures(&ctx);
        let t0 = Instant::now();
        m.note_drawn(t0);
        assert!(m.evict_if_hidden(t0).is_empty());
        assert!(
            m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS - 1.0))
                .is_empty()
        );
        assert_eq!(m.textures.len(), 1, "kept");
        assert_eq!(m.app_icons.len(), 2, "kept");

        // The first look past the timeout only marks it; the second, with no frame drawn in
        // between, lets go.
        assert!(
            m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 1.0))
                .is_empty()
        );
        assert!(m.eviction_pending());
        let ids = m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 2.0));
        assert_eq!(ids.len(), 2, "a picture and an icon");
        assert!(!m.eviction_pending());
        assert!(m.textures.is_empty() && m.app_icons.is_empty());
        assert!(
            m.evict_if_hidden(at(t0, 1000.0)).is_empty(),
            "nothing is left to free"
        );
    }

    /// #348: drawing again starts the wait again, and what loads after an eviction is kept.
    #[test]
    fn media_loads_again_after_an_eviction_and_the_wait_restarts_on_show() {
        let ctx = egui::Context::default();
        let mut m = media_with_textures(&ctx);
        let t0 = Instant::now();
        m.note_drawn(t0);
        assert!(
            m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 1.0))
                .is_empty()
        );
        assert!(
            !m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 2.0))
                .is_empty()
        );
        // Shown again: a picture loads, and counts from the new time.
        let again = ctx.load_texture(
            "t-2",
            egui::ColorImage::filled([2, 2], egui::Color32::BLACK),
            egui::TextureOptions::LINEAR,
        );
        m.textures.insert(2, again);
        let t1 = at(t0, 500.0);
        m.note_drawn(t1);
        assert!(
            m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS - 1.0))
                .is_empty()
        );
        assert_eq!(m.textures.len(), 1);
        assert!(
            m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS + 1.0))
                .is_empty()
        );
        assert_eq!(
            m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS + 2.0))
                .len(),
            1
        );
    }

    /// #348: a window left open and idle draws nothing for a while too. When a frame comes
    /// (a copy arrives), `logic` runs before the frame is drawn: that look must not take the
    /// pictures of a window that is on screen.
    #[test]
    fn an_idle_window_on_screen_keeps_its_pictures() {
        let ctx = egui::Context::default();
        let mut m = media_with_textures(&ctx);
        let t0 = Instant::now();
        m.note_drawn(t0);
        // Idle for a minute, then a frame: `logic` looks first, then the frame is drawn.
        assert!(m.evict_if_hidden(at(t0, 60.0)).is_empty());
        m.note_drawn(at(t0, 60.0));
        // The confirming look a second later finds a window that was drawn.
        assert!(m.evict_if_hidden(at(t0, 61.0)).is_empty());
        assert!(!m.eviction_pending());
        assert_eq!(m.textures.len(), 1);
        assert_eq!(m.app_icons.len(), 2);
        // The same after another long idle spell.
        assert!(m.evict_if_hidden(at(t0, 200.0)).is_empty());
        m.note_drawn(at(t0, 200.0));
        assert!(m.evict_if_hidden(at(t0, 201.0)).is_empty());
        assert_eq!(m.textures.len(), 1);
    }

    /// #348, through egui's real calls: a hidden window gets `Context::run_logic` only, which
    /// does not move egui's input time, so the eviction must run on a real clock. A drawn pass
    /// (`run_ui`) is followed by hidden `run_logic` calls with the clock past the timeout.
    #[test]
    fn a_hidden_window_that_only_runs_logic_is_evicted_on_the_real_clock() {
        let ctx = egui::Context::default();
        let mut m = media_with_textures(&ctx);
        let t0 = Instant::now();
        draw(&ctx, || m.note_drawn(t0));
        let mut freed = 0;
        for secs in [10.0, 31.0, 32.0, 33.0] {
            let now = at(t0, secs);
            let _ = ctx.run_logic(&egui::RawInput::default(), |_| {
                freed += m.evict_if_hidden(now).len();
            });
        }
        assert_eq!(freed, 2, "the picture and the icon went");
        assert!(m.textures.is_empty() && m.app_icons.is_empty());
    }

    /// #348, through egui's real calls: an idle window that is on screen runs `logic` and then
    /// `ui` in the same pass; it keeps its pictures however long it sat idle.
    #[test]
    fn a_visible_idle_window_running_logic_then_ui_keeps_its_pictures() {
        let ctx = egui::Context::default();
        let mut m = media_with_textures(&ctx);
        let t0 = Instant::now();
        draw(&ctx, || m.note_drawn(t0));
        for secs in [40.0, 41.0, 100.0, 101.0] {
            let now = at(t0, secs);
            let _ = ctx.run_logic(&egui::RawInput::default(), |_| {
                assert!(m.evict_if_hidden(now).is_empty());
            });
            draw(&ctx, || m.note_drawn(now));
        }
        assert_eq!(m.textures.len(), 1);
        assert_eq!(m.app_icons.len(), 2);
    }

    /// The row's time slot, short and in the person's language (spec §4.3): "now", "32 s",
    /// "2 min", "3 h", "1 d", the number and its unit held together by a no-break space.
    #[test]
    fn row_times_are_short_in_both_languages() {
        use crate::i18n::{Language, set_language};
        let now = crate::store::now_secs();
        set_language(Language::English);
        assert_eq!(super::short_ago(now), "now");
        assert_eq!(super::short_ago(now - 32), "32\u{a0}s");
        assert_eq!(super::short_ago(now - 150), "2\u{a0}min");
        assert_eq!(super::short_ago(now - 3 * 3600 - 5), "3\u{a0}h");
        assert_eq!(super::short_ago(now - 86_400 - 5), "1\u{a0}d");
        set_language(Language::Portuguese);
        assert_eq!(super::short_ago(now), "agora");
        assert_eq!(super::short_ago(now - 32), "32\u{a0}s");
        assert_eq!(super::short_ago(now - 3 * 86_400 - 5), "3\u{a0}d");
        set_language(Language::English);
    }
    use eframe::egui;

    /// #383: both lists (pop-up and History) ask for a source-app icon through the same call:
    /// only with the setting on, never for a secret, and only for an item with a known source.
    #[test]
    fn source_icon_is_asked_for_only_when_on_known_and_not_a_secret() {
        let mut s = crate::store::Store::empty(None);
        s.add_text("from an app".into());
        s.add_text("from nowhere".into());
        s.add_secret_ref(77);
        let app = crate::store::AppRef {
            name: "Notes".into(),
            id: "com.example.notes".into(),
            path: "/Applications/Notes.app".into(),
        };
        let mut clips = s.clips.clone();
        for c in &mut clips {
            if c.text() != Some("from nowhere") {
                c.source = Some(app.clone());
            }
        }
        let by = |f: &dyn Fn(&crate::store::Clip) -> bool| clips.iter().find(|c| f(c)).unwrap();
        let known = by(&|c| c.text() == Some("from an app"));
        let unknown = by(&|c| c.text() == Some("from nowhere"));
        let secret = by(&|c| c.secret_id().is_some());
        assert_eq!(
            super::source_icon_path(true, known),
            Some(app.path.as_str())
        );
        assert_eq!(super::source_icon_path(false, known), None, "setting off");
        assert_eq!(super::source_icon_path(true, unknown), None, "no source");
        assert_eq!(
            super::source_icon_path(true, secret),
            None,
            "a secret never shows an app"
        );
    }

    /// #41: a screen reader hears a row's title, "Hidden item" for a masked one (not even its
    /// masked form) and only the name of a secret.
    #[test]
    fn rows_are_read_by_title_and_never_by_secret_value() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let mut s = crate::store::Store::empty(None);
        s.add_text("4111 1111 1111 1111".into());
        s.add_text("Meeting notes\nsecond line".into());
        s.add_secret_ref(77);
        let names = std::collections::HashMap::from([(77, "Bank card".to_string())]);
        let st = s.settings.clone();
        let find = |p: &dyn Fn(&crate::store::Clip) -> bool| s.clips.iter().find(|c| p(c)).unwrap();
        let card = find(&|c| c.sensitive.is_some());
        assert_eq!(super::spoken_title(card, &st, false, &names), "Hidden item");
        assert_eq!(
            super::spoken_title(card, &st, true, &names),
            "4111 1111 1111 1111"
        );
        let note = find(&|c| c.text().is_some_and(|t| t.starts_with("Meeting")));
        assert_eq!(
            super::spoken_title(note, &st, false, &names),
            "Meeting notes…"
        );
        let secret = find(&|c| c.secret_id().is_some());
        assert_eq!(super::spoken_title(secret, &st, false, &names), "Bank card");
    }

    /// #41: section headers are read as words ("Pinned", not letter by letter); a folding one
    /// says if it is open. (The saving pill's switch is now the sidebar's Saving row:
    /// `shell::tests::sidebar_and_rail_items_are_named`.)
    #[test]
    fn headers_are_named() {
        use crate::theme::a11y_check::{context, frame, input, named};
        use eframe::egui::accesskit::{Role, Toggled};
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = context();
        let draw = |ui: &mut egui::Ui| {
            crate::widgets::section_header(ui, "Pinned");
            super::fold_section(ui, "fold", "Details", None, true, |_| ());
        };
        frame(&ctx, input(vec![]), draw);
        let (nodes, _) = frame(&ctx, input(vec![]), draw);
        assert_eq!(named(&nodes, "Pinned").role, Role::Heading);
        let fold = named(&nodes, "Details");
        assert_eq!(
            (fold.role, fold.toggled),
            (Role::DisclosureTriangle, Some(Toggled::True))
        );
    }

    /// #39: the time beside a temporary item's ring, up to the hour the setting allows.
    #[test]
    fn time_left_is_short_and_readable() {
        use super::time_left;
        assert_eq!(time_left(0), "0 s");
        assert_eq!(time_left(40), "40 s");
        assert_eq!(time_left(59), "59 s");
        assert_eq!(time_left(60), "1 min");
        assert_eq!(time_left(12 * 60 + 30), "12 min");
        assert_eq!(time_left(3600), "1 h");
    }

    /// The shortcut as keys: modifiers one by one, a longer key name kept whole.
    #[test]
    fn shortcut_keys_split_like_this_computer_names_them() {
        let keys = super::hotkey_keys("CmdOrCtrl+Shift+V");
        let f5 = super::hotkey_keys("CmdOrCtrl+F5");
        if cfg!(target_os = "macos") {
            assert_eq!(keys, ["⇧", "⌘", "V"], "Apple order (10-05)");
            assert_eq!(f5, ["⌘", "F5"]);
        } else {
            assert_eq!(keys, ["Ctrl", "Shift", "V"]);
            assert_eq!(f5, ["Ctrl", "F5"]);
        }
        assert!(super::hotkey_keys("").is_empty());
    }

    /// #49: keys by their symbol, not the library's name.
    #[test]
    fn keys_are_shown_by_their_symbol() {
        use crate::platform::key_label;
        assert_eq!(key_label("ArrowLeft"), "←");
        assert_eq!(key_label("ArrowDown"), "↓");
        assert_eq!(key_label("BracketLeft"), "[");
        assert_eq!(key_label("Semicolon"), ";");
        assert_eq!(key_label("Backslash"), "\\");
        assert_eq!(key_label("KeyA"), "A");
        assert_eq!(key_label("Digit5"), "5");
        assert_eq!(key_label("v"), "V");
        assert_eq!(key_label("F5"), "F5");
        assert_eq!(key_label("PageUp"), "Page Up");
        // Every key the by-hand builder offers has a short, readable name.
        for k in crate::shortcuts::manual_keys() {
            let l = key_label(&k);
            assert!(!l.is_empty() && l.chars().count() <= 9, "{k} -> {l}");
            assert!(!l.contains("Arrow") && !l.contains("Bracket"), "{k} -> {l}");
        }
        let left = super::hotkey_keys("CmdOrCtrl+Shift+ArrowLeft");
        if cfg!(target_os = "macos") {
            assert_eq!(left, ["⇧", "⌘", "←"]);
        } else {
            assert_eq!(left, ["Ctrl", "Shift", "←"]);
        }
    }

    /// One frame of "Clear history?" as `clear_dialog` draws it. Returns what was pressed and
    /// the name of the button that has the keyboard focus.
    fn clear_frame(
        ctx: &egui::Context,
        input: egui::RawInput,
    ) -> (Option<super::ClearChoice>, Option<String>) {
        let id = egui::Id::unique("test-clear-dialog");
        let mut choice = None;
        let mut out = ctx.run_ui(input, |ui| {
            egui::Modal::new(id).show(ui.ctx(), |ui| {
                choice = super::clear_dialog_body(ui, true, id);
            });
        });
        out.textures_delta.clear();
        let focused = out.platform_output.accesskit_update.take().and_then(|u| {
            let focus = u.focus;
            u.nodes
                .into_iter()
                .find(|(nid, _)| *nid == focus)
                .and_then(|(_, n)| n.label().map(str::to_string))
        });
        (choice, focused)
    }

    fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    /// Cancel is the safe default: Enter presses it, and nothing else, whichever side of the
    /// confirm this system puts it.
    #[test]
    fn enter_in_a_dialog_presses_cancel() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        clear_frame(&ctx, egui::RawInput::default());
        let (choice, focused) = clear_frame(&ctx, egui::RawInput::default());
        assert_eq!(choice, None);
        assert_eq!(focused.as_deref(), Some("Cancel"));
        let (choice, _) = clear_frame(&ctx, key(egui::Key::Enter, egui::Modifiers::NONE));
        assert_eq!(
            choice,
            Some(super::ClearChoice::Cancel),
            "Enter presses only Cancel"
        );
    }

    /// Tab from the focused Cancel goes to "Keep pinned, clear the rest", then "Clear everything",
    /// then back to Cancel; Shift-Tab walks back. Before, the buttons were made left to right, so
    /// Tab from Cancel (on macOS) wrapped round to "Clear everything", the most destructive one.
    #[test]
    fn clear_dialog_tab_order_is_safe() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        clear_frame(&ctx, egui::RawInput::default());
        assert_eq!(
            clear_frame(&ctx, egui::RawInput::default()).1.as_deref(),
            Some("Cancel")
        );
        let mut order = Vec::new();
        for _ in 0..3 {
            clear_frame(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE));
            let (choice, focused) = clear_frame(&ctx, egui::RawInput::default());
            assert_eq!(choice, None, "Tab presses nothing");
            order.push(focused.unwrap_or_default());
        }
        assert_eq!(
            order,
            ["Keep pinned, clear the rest", "Clear everything", "Cancel"]
        );
        clear_frame(&ctx, key(egui::Key::Tab, egui::Modifiers::SHIFT));
        assert_eq!(
            clear_frame(&ctx, egui::RawInput::default()).1.as_deref(),
            Some("Clear everything"),
            "Shift-Tab from Cancel reaches it last of all, not first"
        );
    }

    /// P5's two-button dialogs ("Replace value", "Save new value") and in-place confirms ("Delete
    /// secret", "Delete folder", "Delete snippet") with `dialog_buttons`' placement: Cancel has the
    /// focus, Tab goes to the confirm, then back round to Cancel; Enter on Cancel cancels.
    #[test]
    fn two_button_dialogs_tab_cancel_then_confirm() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let focused_after =
            |ctx: &egui::Context, input: egui::RawInput, draw: &mut dyn FnMut(&mut egui::Ui)| {
                let mut out = ctx.run_ui(input, |ui| draw(ui));
                out.textures_delta.clear();
                out.platform_output.accesskit_update.take().and_then(|u| {
                    let focus = u.focus;
                    u.nodes
                        .into_iter()
                        .find(|(nid, _)| *nid == focus)
                        .and_then(|(_, n)| n.label().map(str::to_string))
                })
            };
        // A modal like "Replace the value saved in …?".
        for (confirm, kind) in [
            ("Replace value", crate::widgets::Kind::DangerFill),
            ("Save new value", crate::widgets::Kind::Primary),
        ] {
            let ctx = crate::theme::a11y_check::context();
            let id = egui::Id::unique(("test-two-button", confirm));
            let mut pressed = None;
            let mut draw = |ui: &mut egui::Ui| {
                egui::Modal::new(id).show(ui.ctx(), |ui| {
                    let b = crate::widgets::dialog_buttons(ui, "Cancel", confirm, kind, None);
                    super::focus_once(ui, id, &b.cancel);
                    if b.cancel.clicked() {
                        pressed = Some("Cancel");
                    } else if b.confirm.clicked() {
                        pressed = Some(confirm);
                    }
                });
            };
            focused_after(&ctx, egui::RawInput::default(), &mut draw);
            assert_eq!(
                focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
                Some("Cancel")
            );
            focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
            assert_eq!(
                focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
                Some(confirm),
                "Tab from Cancel"
            );
            focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
            assert_eq!(
                focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
                Some("Cancel"),
                "and round again"
            );
            focused_after(
                &ctx,
                key(egui::Key::Enter, egui::Modifiers::NONE),
                &mut draw,
            );
            assert_eq!(pressed, Some("Cancel"), "Enter presses Cancel only");
        }
        // The in-place confirm of the Snippets and Secrets screens.
        let ctx = crate::theme::a11y_check::context();
        let id = egui::Id::unique("test-in-place");
        let mut draw = |ui: &mut egui::Ui| {
            let _ = crate::snippets_ui::confirm_in_place(
                ui,
                id,
                "Delete this secret? You can't undo this.",
                "Delete secret",
            );
        };
        focused_after(&ctx, egui::RawInput::default(), &mut draw);
        assert_eq!(
            focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
            Some("Cancel")
        );
        focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
        assert_eq!(
            focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
            Some("Delete secret")
        );
    }

    /// Spec §7.4 `dialog_buttons_fit`: "Clear history?"'s three buttons fit its row in English
    /// and in Portuguese (`07-11`, the tightest dialog), at 480 points.
    #[test]
    fn dialog_buttons_fit() {
        use crate::i18n::{Language, set_language};
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply_style(&ctx);
        for lang in Language::CONCRETE.iter().copied() {
            set_language(lang);
            let mut got = (0.0, 0.0);
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let (c, f, e) = super::CLEAR_BUTTONS;
                got = (
                    crate::widgets::dialog_buttons_width(ui, c, f, Some(e)),
                    super::clear_dialog_width(ui),
                );
            });
            out.textures_delta.clear();
            let (buttons, width) = got;
            assert_eq!(
                width,
                crate::theme::tok::DIALOG_W_FORM,
                "{lang:?}: the dialog keeps its 480 points"
            );
            assert!(
                buttons <= width - 40.0,
                "{lang:?}: {buttons} points of buttons in {width}"
            );
        }
        set_language(Language::English);
    }

    /// #36: one header for every section, 24 points high (Slate), and a folding part that shows its
    /// body only when open (and opens on a click on its header).
    #[test]
    fn section_header_and_fold() {
        let ctx = egui::Context::default();
        let run = |ctx: &egui::Context, input: egui::RawInput| {
            let mut out = (0.0, None, None, egui::Rect::NOTHING);
            let mut full = ctx.run_ui(input, |ui| {
                out.0 = crate::widgets::section_header(ui, "Pinned").rect.height();
                let top = ui.cursor().top();
                out.1 = super::fold_section(ui, "closed", "Code", None, false, |_| 1);
                out.2 = super::fold_section(ui, "open", "Details", None, true, |_| 2);
                out.3 = egui::Rect::from_min_size(
                    egui::pos2(ui.max_rect().left(), top),
                    egui::vec2(ui.available_width(), crate::theme::tok::SECTION_HEADER_H),
                );
            });
            full.textures_delta.clear();
            out
        };
        let (h, closed, open, header) = run(&ctx, egui::RawInput::default());
        assert_eq!(h, crate::theme::tok::SECTION_HEADER_H);
        assert_eq!(closed, None);
        assert_eq!(open, Some(2));
        // A click on the closed part's header opens it.
        let at = header.center();
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run(
            &ctx,
            egui::RawInput {
                events: vec![egui::Event::PointerMoved(at)],
                ..Default::default()
            },
        );
        run(
            &ctx,
            egui::RawInput {
                events: vec![click(true)],
                ..Default::default()
            },
        );
        run(
            &ctx,
            egui::RawInput {
                events: vec![click(false)],
                ..Default::default()
            },
        );
        let (_, closed, _, _) = run(&ctx, egui::RawInput::default());
        assert_eq!(closed, Some(1));
    }

    /// #222, #232: a link's row is its host and the start of its path; with the setting on, the
    /// blanks at the ends of a text are marked, but never on a hidden item.
    #[test]
    fn rows_show_a_links_host_and_the_marks_when_asked() {
        use super::{RowText, row_text};
        use crate::store::{self, Store};
        let names = std::collections::HashMap::new();
        let mut s = Store::empty(None);
        for t in [
            "https://github.com/MurilloMaia/clipcraft?tab=x",
            "  indented text\n",
            "plain",
        ] {
            s.add_text(t.to_string());
        }
        let row = |s: &Store, i: usize| row_text(&s.clips[i], &s.settings, false, &names);
        // Newest first: plain, indented, link.
        let link = row(&s, 2);
        assert_eq!(link.title, "github.com");
        assert_eq!(link.tail, " · /MurilloMaia/clipcraft…");
        assert_eq!((link.before.as_str(), link.after.as_str()), ("", ""));
        assert_eq!(row(&s, 1).title, "indented text");
        assert_eq!(row(&s, 1).before, "");
        s.settings.show_marks = true;
        let ind = row(&s, 1);
        assert_eq!((ind.before.as_str(), ind.after.as_str()), ("␣␣", "↵"));
        assert_eq!(
            row(&s, 0),
            RowText {
                title: "plain".into(),
                ..Default::default()
            }
        );
        // A hidden item keeps its masked title and no marks.
        s.clips[1].sensitive = Some(store::Sensitive::Manual);
        let hidden = row(&s, 1);
        assert_eq!(
            (
                hidden.before.as_str(),
                hidden.after.as_str(),
                hidden.tail.as_str()
            ),
            ("", "", "")
        );
    }
}
