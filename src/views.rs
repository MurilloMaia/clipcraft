//! Top bar, status bar, snippets and settings screens, plus small drawing helpers.

use crate::app::{ShelfApp, Tab};
use crate::platform;
use crate::store::{self, Clip, ClipData, Store, ThemeChoice, hash_image, now_secs};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Panel, RichText, Sense, Stroke,
    pos2, vec2,
};

impl ShelfApp {
    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{self as th, alpha, anim, follow, lerp};
        let pal = th::pal(ui.ctx());
        Panel::top("top")
            .exact_size(48.0)
            .frame(egui::Frame::new().fill(alpha(pal.bg1, 235)).inner_margin(Margin::symmetric(14, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let sp = ui.spacing().item_spacing.x;
                    let tabs = [(Tab::History, "History"), (Tab::Snippets, "Snippets"), (Tab::Secrets, "Secrets"), (Tab::Settings, "Settings")];
                    let tab_icons = self.store.lock().unwrap().settings.tab_icons;
                    let paused = self.store.lock().unwrap().paused;
                    let update_dot = self.update_available().is_some();
                    // Measure first, then drop the wordmark, the tab labels and the pill's
                    // label (in that order) until everything fits on one line (#17).
                    let text_w = |ui: &egui::Ui, text: &str, size: f32| ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(size), pal.text).size().x;
                    let wordmark_w = text_w(ui, crate::i18n::t("ClipCraft"), 15.0);
                    let label_ws: Vec<f32> = tabs.iter().map(|(_, l)| text_w(ui, crate::i18n::t(l), 13.5)).collect();
                    let tabs_w = |labels: bool, icons: bool| -> f32 {
                        label_ws.iter().map(|w| if labels { w + 22.0 + if icons { 20.0 } else { 0.0 } } else { TAB_ICON_W }).sum::<f32>() + sp * 3.0
                    };
                    let pill_text = pill_label(!paused);
                    let widths = TopBarWidths {
                        logo: 22.0 + 4.0,
                        wordmark: wordmark_w + sp + 20.0,
                        tabs_full: tabs_w(true, tab_icons),
                        tabs_icons: tabs_w(false, true),
                        right: sp,
                        pill_label: text_w(ui, pill_text, 12.5) + 34.0,
                        pill_dot: PILL_DOT_W,
                    };
                    let fit = top_bar_fit(ui.available_width(), &widths);

                    // Logo: cyan→violet gradient tile with a dark clipboard glyph.
                    let (r, logo) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    th::gradient_rrect(ui.painter(), r, 6.0, pal.primary, pal.secret);
                    paint_glyph(ui.painter(), r.shrink(4.0), pal.on_primary);
                    ui.add_space(4.0 - sp);
                    if fit.wordmark {
                        ui.add_space(sp);
                        ui.label(RichText::new(crate::i18n::t("ClipCraft")).size(15.0).strong().color(pal.strong));
                        ui.add_space(20.0);
                    } else {
                        logo.on_hover_text(crate::i18n::t("ClipCraft"));
                        ui.add_space(sp + 6.0);
                    }

                    // Tabs with a sliding pill + neon bar behind the active one.
                    let mut rects = Vec::new();
                    let bg_idx = ui.painter().add(egui::Shape::Noop);
                    let bar_idx = ui.painter().add(egui::Shape::Noop);
                    let show_icons = tab_icons || !fit.tab_labels;
                    for (tab, label) in tabs {
                        use crate::icons::Icon;
                        let on = self.tab == tab;
                        let icon = match tab {
                            Tab::History => Icon::History,
                            Tab::Snippets => Icon::Snippet,
                            Tab::Secrets => Icon::Lock,
                            Tab::Settings => Icon::Gear,
                        };
                        let label = crate::i18n::t(label);
                        let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.5), pal.text);
                        let iw = if show_icons { 20.0 } else { 0.0 };
                        let w = if fit.tab_labels { g.size().x + 22.0 + iw } else { TAB_ICON_W };
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                        let col = if on { pal.strong } else { lerp(pal.weak, pal.text, h) };
                        let icon_col = if on { pal.primary } else { col };
                        if fit.tab_labels {
                            let left = rect.center().x - (g.size().x + iw) / 2.0;
                            if show_icons {
                                crate::icons::paint_at(ui.painter(), icon, pos2(left + 7.0, rect.center().y), 14.0, icon_col);
                            }
                            ui.painter().text(pos2(left + iw, rect.center().y), Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5), col);
                        } else {
                            crate::icons::paint_at(ui.painter(), icon, rect.center(), 15.0, icon_col);
                        }
                        let n = match tab {
                            Tab::History => "1",
                            Tab::Snippets => "2",
                            Tab::Secrets => "3",
                            Tab::Settings => "4",
                        };
                        crate::theme::paint_hint(ui.ctx(), rect, &crate::theme::sc("⌥⌘", n));
                        // The quiet "new version" indicator (#74): a small dot, nothing more.
                        let newer = tab == Tab::Settings && update_dot;
                        if newer {
                            update_dot_at(ui.painter(), pos2(rect.right() - 5.0, rect.top() + 6.0), &pal);
                        }
                        th::accessible(ui, &resp, rect, 8, egui::Role::Tab, label, Some(on));
                        let news = crate::i18n::t("A new version of ClipCraft is available");
                        let resp = match (newer, fit.tab_labels) {
                            (false, true) => resp,
                            (false, false) => resp.on_hover_text(label),
                            (true, true) => resp.on_hover_text(news),
                            (true, false) => resp.on_hover_text(format!("{label}\n{news}")),
                        };
                        if resp.clicked() {
                            self.tab = tab;
                            self.focus_search = true;
                        }
                        rects.push((on, rect));
                    }
                    if let Some((_, r)) = rects.iter().find(|(on, _)| *on) {
                        let x = follow(ui.ctx(), egui::Id::unique("tab-x"), r.left(), 0.22);
                        let w = follow(ui.ctx(), egui::Id::unique("tab-w"), r.width(), 0.22);
                        let pill = egui::Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
                        ui.painter().set(bg_idx, egui::Shape::rect_filled(pill, CornerRadius::same(8), alpha(pal.primary, 18)));
                        let bar = egui::Rect::from_min_size(pos2(x + 8.0, r.bottom() + 6.0), vec2(w - 16.0, 2.0));
                        ui.painter().set(bar_idx, egui::Shape::rect_filled(bar, CornerRadius::same(1), pal.primary));
                        th::glow(ui.painter(), bar, 1, alpha(pal.primary, (40.0 * pal.glow) as u8), 12, 0, [0, 0]);
                    }

                    // Quit lives in the tray menu and on ⌘Q / Ctrl+Q (and in the shortcuts card),
                    // which leaves the bar room for the tabs.
                    // The theme is chosen in Settings → Appearance, with its words (#45): three
                    // bare icons here said too little and took room from the tabs.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pill = saving_pill(ui, !paused, fit.pill_label);
                        // The pill is the pause button: say what a click does (and, without its
                        // label, what state it is in).
                        let action = if paused { crate::i18n::t("Click to save new copies again") } else { crate::i18n::t("Click to stop saving new copies") };
                        let tip = if fit.pill_label { action.to_string() } else { format!("{pill_text}\n{action}") };
                        if crate::theme::Hint::hint(pill, "⌥⌘", "P").on_hover_text(tip).clicked() {
                            let mut s = self.store.lock().unwrap();
                            s.paused = !s.paused;
                        }
                    });
                });
            });
    }

    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        use crate::theme as th;
        let pal = th::pal(ui.ctx());
        let (n, pinned, temporary, secrets, hotkey, paused) = {
            let s = self.store.lock().unwrap();
            (
                s.clips.len(),
                s.clips.iter().filter(|c| c.pinned).count(),
                s.clips.iter().filter(|c| c.expires_at.is_some()).count(),
                s.secrets.len(),
                s.settings.hotkey_history.clone(),
                s.paused,
            )
        };
        Panel::bottom("status")
            .exact_size(26.0)
            .frame(egui::Frame::new().fill(th::alpha(pal.bg0, 230)).inner_margin(Margin::symmetric(14, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    th::dot_label(ui, pal.primary, n, "items");
                    ui.add_space(8.0);
                    th::dot_label(ui, pal.pinned, pinned, "pinned");
                    ui.add_space(8.0);
                    th::dot_label(ui, pal.temp, temporary, "temporary");
                    ui.add_space(8.0);
                    th::dot_label(ui, pal.secret, secrets, "secrets");
                    // While paused, say so here too, not only in the top bar's pill (#51).
                    if paused && paused_note(ui).on_hover_text(crate::i18n::t("Click to save new copies again")).clicked() {
                        self.store.lock().unwrap().paused = false;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !hotkey.is_empty() {
                            for k in hotkey_keys(&hotkey).iter().rev() {
                                th::keycap(ui, k);
                            }
                            ui.label(RichText::new(crate::i18n::t("Open from any app")).size(11.5).color(pal.weak));
                        }
                    });
                });
            });
    }

    /// "Deleted · Undo" for a few seconds after a history item or snippet was deleted, however
    /// it was deleted. ⌘Z (Ctrl+Z) does the same while it shows.
    pub(crate) fn draw_undo(&mut self, ctx: &egui::Context) {
        use crate::theme::{self as th, Hint};
        let now = ctx.input(|i| i.time);
        let Some(until) = self.undo.as_ref().map(|u| u.until) else { return };
        // Over, or the history was cleared since (by hand, periodically or by a reset).
        if !self.undo_open(ctx) {
            self.undo = None;
            return;
        }
        let pal = th::pal(ctx);
        let left = (until - now) as f32;
        let mut undo = false;
        egui::Area::new(egui::Id::unique("undo-toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -46.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(th::alpha(pal.bg2, 245))
                    .stroke(Stroke::new(1.0, th::alpha(pal.primary, 90)))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(16, 7))
                    .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            crate::icons::show(ui, crate::icons::Icon::Trash, 15.0, pal.weak);
                            ui.label(RichText::new(crate::i18n::t("Deleted")).color(pal.strong));
                            ui.label(RichText::new("·").color(pal.weak));
                            let b = egui::Button::new(RichText::new(crate::i18n::t("Undo")).strong().color(pal.primary)).frame(false);
                            if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).hint("⌘", "Z").clicked() {
                                undo = true;
                            }
                            // How long "Undo" is still offered.
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            let track = if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_black_alpha(20) };
                            th::ring(ui.painter(), r.center(), 6.0, left / crate::undo::UNDO_SECS as f32, track, pal.weak, 1.5);
                        });
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if undo {
            self.undo_delete(ctx);
        }
    }

    pub(crate) fn clear_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("confirm-clear");
        if !self.confirm_clear {
            forget_focus(ctx, modal_id);
            return;
        }
        let pal = crate::theme::pal(ctx);
        let wipes_clipboard = self.store.lock().unwrap().settings.clear_system_clipboard;
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(470.0);
            crate::theme::dialog_title(ui, crate::i18n::t("Clear history?"));
            ui.label(crate::i18n::t("This removes what you copied. Pinned items can stay."));
            if wipes_clipboard {
                ui.label(crate::i18n::t("What is on the system clipboard now is cleared too."));
            }
            ui.label(RichText::new(crate::i18n::t("This can't be undone.")).strong().color(pal.danger));
            ui.add_space(10.0);
            // Cancel (safe, and focused: Enter or Space presses it) … Clear everything (danger)
            // … Keep pinned, clear the rest.
            ui.horizontal(|ui| {
                let cancel = crate::theme::Hint::hint(crate::theme::ghost_button(ui, "Cancel", false), "", "esc");
                focus_once(ui, modal_id, &cancel);
                if cancel.clicked() {
                    self.confirm_clear = false;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if crate::theme::primary_button(ui, "Keep pinned, clear the rest").clicked() {
                        self.clear_history(true);
                        self.confirm_clear = false;
                    }
                    if crate::theme::ghost_button(ui, "Clear everything", true).clicked() {
                        self.clear_history(false);
                        self.confirm_clear = false;
                    }
                });
            });
        });
        if resp.should_close() {
            self.confirm_clear = false;
        }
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
    let track = if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_black_alpha(20) };
    crate::theme::ring(ui.painter(), r.center(), 9.0, (left / REVEAL_SECS) as f32, track, pal.temp, 2.0);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, secs.to_string(), egui::FontId::proportional(11.0), pal.temp);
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
        let mut out: Vec<String> = pretty.chars().take_while(|c| MODS.contains(c)).map(|c| c.to_string()).collect();
        if !key.is_empty() {
            out.push(key);
        }
        out
    } else {
        pretty.split('+').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()
    }
}

/// A shortcut drawn as keycaps, in a row.
pub fn shortcut_keycaps(ui: &mut egui::Ui, hotkey: &str) {
    ui.spacing_mut().item_spacing.x = 4.0;
    for k in hotkey_keys(hotkey) {
        crate::theme::keycap(ui, &k);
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

/// An empty screen that says what to do next: an icon, one bold line, one helper line, then
/// any buttons (`actions`), all centered. Same look as the Secrets screen with nothing chosen.
pub fn empty_state(ui: &mut egui::Ui, icon: crate::icons::Icon, color: Color32, title: &str, helper: &str, actions: impl FnOnce(&mut egui::Ui)) {
    let weak = ui.visuals().weak_text_color();
    ui.vertical_centered(|ui| {
        crate::icons::show(ui, icon, 40.0, color);
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(title).strong()).wrap());
        if !helper.is_empty() {
            ui.add(egui::Label::new(RichText::new(helper).color(weak)).wrap());
        }
        ui.add_space(8.0);
        centered_row(ui, egui::Id::unique(("empty-actions", title)), actions);
    });
}

/// Shows whether macOS lets us paste for the person, with buttons to fix it.
pub fn paste_permission_row(ui: &mut egui::Ui) {
    if platform::can_paste() {
        ui.horizontal(|ui| {
            let ok = crate::theme::pal(ui.ctx()).success;
            crate::icons::show(ui, crate::icons::Icon::Check, 14.0, ok);
            ui.colored_label(ok, crate::i18n::t("Allowed to paste into other apps"));
        });
    } else {
        let who = platform::permission_app_name();
        let msg = if who == "ClipCraft" {
            crate::i18n::t("Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility.").to_string()
        } else {
            crate::i18n::tf("Not allowed to paste yet: ClipCraft was started by “{}”, so macOS wants “{}” switched on under Privacy & Security → Accessibility.", &[&who, &who])
        };
        ui.colored_label(crate::theme::pal(ui.ctx()).temp, msg);
        ui.horizontal_wrapped(|ui| {
            if crate::theme::ghost_button(ui, "Ask for permission", false).clicked() {
                platform::ask_paste_permission();
            }
            if crate::theme::ghost_button(ui, "Open Accessibility settings", false).clicked() {
                if !platform::open_paste_permission_settings() {
                    crate::toast::queue_error(ui.ctx(), crate::toast::settings_open_failed());
                }
            }
        });
        paste_permission_hints(ui, &who);
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
    }
}

/// The small print under "Not allowed to paste yet": restart after switching it on, and what
/// to do when the switch already shows on. macOS keeps the switch of an earlier build of the
/// app that it no longer matches to this one, so the old entry has to go first.
pub fn paste_permission_hints(ui: &mut egui::Ui, who: &str) {
    let weak = ui.visuals().weak_text_color();
    ui.add(egui::Label::new(RichText::new(crate::i18n::t("After switching it on, quit ClipCraft and open it again.")).size(12.0).color(weak)).wrap());
    if who == "ClipCraft" {
        ui.add(
            egui::Label::new(
                RichText::new(crate::i18n::t("If it's already on, remove ClipCraft from the list with −, then press Ask for permission again."))
                    .size(12.0)
                    .color(weak),
            )
            .wrap(),
        );
    }
}

pub fn clip_title(c: &Clip, st: &store::Settings, revealed: bool, names: &std::collections::HashMap<u64, String>) -> String {
    title_up_to(c, st, revealed, names, st.title_length.max(10))
}

/// The title for a History row: the whole first line, which the row cuts by its width (#37).
/// (Long lines are capped, so a huge copy is never laid out whole.)
/// What a screen reader says for a History or pop-up row (#41): its title, or "Hidden item"
/// while a hidden item is masked (not even its masked form), and a secret's name only.
pub fn spoken_title(c: &Clip, st: &store::Settings, revealed: bool, names: &std::collections::HashMap<u64, String>) -> String {
    if c.sensitive.is_some() && st.mask_sensitive && !revealed {
        return crate::i18n::t("Hidden item").to_string();
    }
    list_title(c, st, revealed, names)
}

pub fn list_title(c: &Clip, st: &store::Settings, revealed: bool, names: &std::collections::HashMap<u64, String>) -> String {
    title_up_to(c, st, revealed, names, 400)
}

fn title_up_to(c: &Clip, st: &store::Settings, revealed: bool, names: &std::collections::HashMap<u64, String>, n: usize) -> String {
    match &c.data {
        ClipData::Image { .. } => c.display_name().unwrap_or_default(),
        ClipData::Secret { secret_id } => names.get(secret_id).cloned().unwrap_or_else(|| "Secret".into()),
        ClipData::Text(t) => {
            if let Some(k) = c.sensitive {
                if st.mask_sensitive && !revealed {
                    return format!("{} — {}", k.label(), store::mask(t, k));
                }
            }
            let line = t.trim().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            let mut out: String = line.chars().take(n).collect();
            if line.chars().count() > n || t.trim().lines().count() > 1 {
                out.push('…');
            }
            out
        }
    }
}

pub fn ago(t: u64) -> String {
    let d = now_secs().saturating_sub(t);
    match d {
        0..=9 => crate::i18n::t("just now").into(),
        10..=59 => crate::i18n::tf("{}s ago", &[&d]),
        60..=3599 => crate::i18n::tf("{} min ago", &[&(d / 60)]),
        3600..=86_399 => crate::i18n::tf("{} h ago", &[&(d / 3600)]),
        // Short in English for the History row ("3 d ago"); Portuguese needs "há 1 dia" / "há 3
        // dias", so one day has its own entry (#40).
        _ => {
            let n = d / 86_400;
            let template = if n == 1 { crate::i18n::tc("one", "{} d ago") } else { crate::i18n::t("{} d ago") };
            template.replacen("{}", &n.to_string(), 1)
        }
    }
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

/// Height of a section header (the spec's 28 points).
pub const SECTION_HEADER_H: f32 = 28.0;

/// The one section header of the app (#36), for every list and folding part: the label in
/// capitals with a little letter spacing, in its color (PINNED in amber, the rest weak), a
/// hairline that fades out to the right, and the count at the right when there is one.
/// The text goes through `t` and is shown in capitals.
pub fn section_header(ui: &mut egui::Ui, text: &str, color: Color32, count: Option<usize>) -> egui::Response {
    paint_section_header(ui, text, color, count, None)
}

/// "RECENTLY USED" as a screen reader should say it: "Recently used" (written in capitals,
/// a short word could be spelled out letter by letter).
pub fn spoken_case(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut c = lower.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The same header with a chevron that turns as it opens (`openness` from 0 shut to 1
/// open); it is clickable.
fn paint_section_header(ui: &mut egui::Ui, text: &str, color: Color32, count: Option<usize>, openness: Option<f32>) -> egui::Response {
    // Read out as the word it is; painted in capitals with the letter spacing (#41).
    let text = crate::i18n::t(text).to_uppercase();
    let name = spoken_case(&text);
    let pal = crate::theme::pal(ui.ctx());
    let sense = if openness.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION_HEADER_H), sense);
    // Lit when hovered, or focused from the keyboard (Space / Enter toggles it, as egui's
    // collapsing header did).
    let hover = openness.is_some() && (resp.hovered() || resp.has_focus());
    let color = if hover { crate::theme::lerp(color, pal.strong, 0.5) } else { color };
    let p = ui.painter();
    let cy = rect.center().y;
    let mut left = rect.left() + 6.0;
    if let Some(t) = openness {
        // ▸ turning to ▾ (0 to 90 degrees).
        let c = pos2(left + 4.0, cy);
        let a = t * std::f32::consts::FRAC_PI_2;
        let rot = |x: f32, y: f32| c + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos());
        p.add(egui::Shape::convex_polygon(vec![rot(-2.5, -4.0), rot(3.5, 0.0), rot(-2.5, 4.0)], color, Stroke::NONE));
        left += 16.0;
    }
    let mut job = egui::text::LayoutJob::default();
    job.append(&text, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(11.0), color, extra_letter_spacing: 1.2, ..Default::default() });
    let galley = p.layout_job(job);
    let tr = egui::Rect::from_min_size(pos2(left, cy - galley.size().y / 2.0), galley.size());
    p.galley(tr.min, galley, color);
    let line_end = match count {
        Some(n) => p.text(pos2(rect.right() - 8.0, cy), Align2::RIGHT_CENTER, n.to_string(), egui::FontId::monospace(11.0), pal.weak).left() - 10.0,
        None => rect.right() - 8.0,
    };
    if line_end > tr.right() + 20.0 {
        crate::theme::fade_line(p, pos2(tr.right() + 10.0, cy), pos2(line_end, cy), crate::theme::alpha(color, 90));
    }
    if let Some(t) = openness {
        // Its name is the word as written ("Pinned", not "P I N N E D": the spacing is drawn).
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, ui.is_enabled(), t > 0.5, &name));
        crate::theme::focus_ring(p, &resp, rect, 6);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &name));
        resp
    }
}

/// A part that folds away under a section header with a chevron (#36), in place of egui's
/// own collapsing header. The open state is kept under `id_salt`.
pub fn fold_section<R>(ui: &mut egui::Ui, id_salt: &str, text: &str, count: Option<usize>, default_open: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let openness = state.openness(ui.ctx());
    let weak = crate::theme::pal(ui.ctx()).weak;
    if paint_section_header(ui, text, weak, count, Some(openness)).clicked() {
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

/// A small tinted tag. The text is shown as given (it can be a folder's or a language's name),
/// so pass interface words through `t` / `tc`.
pub fn badge(ui: &mut egui::Ui, text: &str, col: Color32) {
    let pal = crate::theme::pal(ui.ctx());
    let fill = badge_fill(col);
    // The badge sits on a panel (bg1); its text must stay readable on the tint (#53).
    let text_col = badge_text(col, crate::theme::over(fill, pal.bg1), &pal);
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(text_col));
        });
}

/// A badge's tint.
pub(crate) fn badge_fill(col: Color32) -> Color32 {
    col.gamma_multiply(0.18)
}

/// A badge's text color on its (opaque, composed) tint: its own color, darkened in the light
/// theme (or lightened in the dark one) only as far as 4.5:1 needs.
pub(crate) fn badge_text(col: Color32, fill: Color32, pal: &crate::theme::Pal) -> Color32 {
    crate::theme::readable_on(col, fill, pal)
}





/// The quiet "a new version is out" dot (#74), on the Settings tab and beside About. Ringed in
/// the bar's color so it stays a separate dot on the tab's pill.
pub(crate) fn update_dot_at(p: &egui::Painter, center: egui::Pos2, pal: &crate::theme::Pal) {
    p.circle_filled(center, 4.5, pal.bg1);
    p.circle_filled(center, 3.2, pal.primary);
}

/// Width of a tab drawn as its icon alone.
const TAB_ICON_W: f32 = 36.0;
/// The saving pill without its label.
const PILL_DOT_W: f32 = 26.0;

/// What the top bar needs, in points (each part includes the spacing after it).
pub(crate) struct TopBarWidths {
    pub logo: f32,
    pub wordmark: f32,
    pub tabs_full: f32,
    pub tabs_icons: f32,
    /// Gaps on the right-hand side.
    pub right: f32,
    pub pill_label: f32,
    pub pill_dot: f32,
}

/// Which parts of the top bar are drawn in full.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TopBarFit {
    pub wordmark: bool,
    pub tab_labels: bool,
    pub pill_label: bool,
}

/// Fit the top bar into `avail` points: first the "ClipCraft" wordmark goes, then the tab
/// labels (icons stay, with the name on hover), then the pill's label. Nothing overlaps.
pub(crate) fn top_bar_fit(avail: f32, w: &TopBarWidths) -> TopBarFit {
    const GAP: f32 = 12.0; // breathing room between the tabs and the right-hand controls
    let need = |f: TopBarFit| {
        w.logo
            + if f.wordmark { w.wordmark } else { 10.0 }
            + if f.tab_labels { w.tabs_full } else { w.tabs_icons }
            + GAP
            + w.right
            + if f.pill_label { w.pill_label } else { w.pill_dot }
    };
    let steps = [
        TopBarFit { wordmark: true, tab_labels: true, pill_label: true },
        TopBarFit { wordmark: false, tab_labels: true, pill_label: true },
        TopBarFit { wordmark: false, tab_labels: false, pill_label: true },
    ];
    steps.into_iter().find(|f| need(*f) <= avail).unwrap_or(TopBarFit { wordmark: false, tab_labels: false, pill_label: false })
}

#[cfg(test)]
mod top_bar_tests {
    use super::*;

    // Roughly the Portuguese labels ("Configurações", "Salvando cópias").
    const W: TopBarWidths =
        TopBarWidths { logo: 26.0, wordmark: 98.0, tabs_full: 470.0, tabs_icons: 168.0, right: 122.0, pill_label: 124.0, pill_dot: PILL_DOT_W };

    #[test]
    fn the_top_bar_gives_up_parts_in_order_and_never_overlaps() {
        let full = TopBarFit { wordmark: true, tab_labels: true, pill_label: true };
        assert_eq!(top_bar_fit(900.0, &W), full);
        assert_eq!(top_bar_fit(780.0, &W), TopBarFit { wordmark: false, ..full });
        assert_eq!(top_bar_fit(600.0, &W), TopBarFit { wordmark: false, tab_labels: false, pill_label: true });
        assert_eq!(top_bar_fit(300.0, &W), TopBarFit { wordmark: false, tab_labels: false, pill_label: false });
        // Whatever is chosen fits whenever anything can.
        for avail in (380..1200).step_by(10) {
            let f = top_bar_fit(avail as f32, &W);
            let need = W.logo
                + if f.wordmark { W.wordmark } else { 10.0 }
                + if f.tab_labels { W.tabs_full } else { W.tabs_icons }
                + 12.0
                + W.right
                + if f.pill_label { W.pill_label } else { W.pill_dot };
            assert!(need <= avail as f32, "{avail}: {f:?}");
        }
    }
}

/// The clipboard glyph inside the logo tile.
fn paint_glyph(p: &egui::Painter, r: egui::Rect, col: Color32) {
    p.rect_stroke(r.shrink2(vec2(1.0, 0.0)), CornerRadius::same(2), Stroke::new(1.5, col), egui::StrokeKind::Inside);
    for i in 0..2 {
        let y = r.top() + 5.0 + i as f32 * 4.0;
        p.line_segment([pos2(r.left() + 3.5, y), pos2(r.right() - 3.5, y)], Stroke::new(1.3, col));
    }
}

/// The pill's label: what ClipCraft is doing with new copies.
fn pill_label(on: bool) -> &'static str {
    if on { crate::i18n::t("Saving copies") } else { crate::i18n::t("Paused") }
}

/// "● Saving copies" pill whose dot pulses; hollow and still when paused. It is the pause
/// button, so it reacts like one: on hover the dot becomes a pause (or play) glyph and the
/// pill lights up, and it dips when pressed.
/// With `label` false only the dot is drawn (a tight top bar).
fn saving_pill(ui: &mut egui::Ui, on: bool, label: bool) -> egui::Response {
    use crate::theme as th;
    let pal = th::pal(ui.ctx());
    let text = pill_label(on);
    let g = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.5), pal.text);
    let w = if label { g.size().x + 34.0 } else { PILL_DOT_W };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let h = th::anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let rect = if resp.is_pointer_button_down_on() { rect.translate(vec2(0.0, 1.0)) } else { rect };
    let p = ui.painter();
    let hover_fill = if pal.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(10) };
    p.rect_filled(rect, CornerRadius::same(13), th::alpha(pal.bg0, 160));
    p.rect_filled(rect, CornerRadius::same(13), th::lerp(Color32::TRANSPARENT, hover_fill, h));
    p.rect_stroke(rect, CornerRadius::same(13), Stroke::new(1.0, th::lerp(pal.hair_strong, pal.weak, h)), egui::StrokeKind::Inside);
    let c = if label { pos2(rect.left() + 14.0, rect.center().y) } else { rect.center() };
    if resp.hovered() {
        // What a click does: pause while saving, play while paused.
        let col = if on { pal.strong } else { pal.success };
        if on {
            for dx in [-2.0, 2.0] {
                p.rect_filled(egui::Rect::from_center_size(pos2(c.x + dx, c.y), vec2(2.2, 9.0)), CornerRadius::same(1), col);
            }
        } else {
            let pts = vec![pos2(c.x - 3.0, c.y - 4.5), pos2(c.x + 4.5, c.y), pos2(c.x - 3.0, c.y + 4.5)];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
    } else if on {
        // Pulse ring: 3.5 → 9px, fading out, every 1.6s.
        let t = th::time(ui.ctx());
        if !th::reduce_motion(ui.ctx()) {
            let phase = ((t % 1.6) / 1.6) as f32;
            let e = 1.0 - (1.0 - phase).powi(2);
            p.circle_stroke(c, 3.5 + 5.5 * e, Stroke::new(1.5, th::alpha(pal.success, (120.0 * (1.0 - e)) as u8)));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        p.circle_filled(c, 3.5, pal.success);
        th::glow(p, egui::Rect::from_center_size(c, vec2(7.0, 7.0)), 4, th::alpha(pal.success, (60.0 * pal.glow) as u8), 8, 0, [0, 0]);
    } else {
        p.circle_stroke(c, 3.5, Stroke::new(1.3, pal.weak));
    }
    if label {
        p.text(pos2(rect.left() + 24.0, rect.center().y), Align2::LEFT_CENTER, text, egui::FontId::proportional(12.5), th::lerp(pal.text, pal.strong, h));
    }
    // A switch: on while saving. Its name is the same with or without the label.
    th::accessible(ui, &resp, rect, 13, egui::Role::Switch, crate::i18n::t("Save new copies"), Some(on));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// "○ Paused: new copies aren't saved" in the status bar: the same hollow dot as the pill.
fn paused_note(ui: &mut egui::Ui) -> egui::Response {
    use crate::theme as th;
    let pal = th::pal(ui.ctx());
    ui.add_space(12.0);
    let text = crate::i18n::t("Paused: new copies aren't saved");
    let g = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(11.5), pal.temp);
    let (rect, resp) = ui.allocate_exact_size(vec2(12.0 + g.size().x, 14.0), Sense::click());
    let col = if resp.hovered() { pal.strong } else { th::readable_on(pal.temp, pal.bg0, &pal) };
    ui.painter().circle_stroke(pos2(rect.left() + 4.0, rect.center().y), 3.0, Stroke::new(1.2, col));
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, text, egui::FontId::proportional(11.5), col);
    th::accessible(ui, &resp, rect.expand2(vec2(3.0, 2.0)), 4, egui::Role::Button, text, None);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn window_icon() -> egui::IconData {
    let n = 64;
    egui::IconData { rgba: crate::app_icon::rgba(n), width: n, height: n }
}

pub fn setup_style(ctx: &egui::Context) {
    use crate::theme::{Pal, alpha};
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 26.0;
        // No text under 11 points anywhere (#41), egui's own small text included.
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.spacing.menu_margin = Margin::same(8);
        // A thin scroll handle stays visible, so a cut-off panel shows that it scrolls.
        s.spacing.scroll.dormant_handle_opacity = 0.5;
        s.visuals.window_corner_radius = CornerRadius::same(14);
        s.visuals.menu_corner_radius = CornerRadius::same(10);
        s.visuals.popup_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) };
        s.visuals.window_shadow = s.visuals.popup_shadow;
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(9);
            w.expansion = 0.0;
        }
    });
    // Map the "Cryo Console" palette onto egui's own widgets (ghost-style buttons, glass inputs).
    let apply = |s: &mut egui::Style, p: &Pal| {
        let v = &mut s.visuals;
        v.panel_fill = p.bg1;
        // Menus, drop-downs and tooltips sit raised above the panels (#36); dialogs use
        // `theme::dialog`.
        v.window_fill = p.bg2;
        v.faint_bg_color = p.bg2;
        v.extreme_bg_color = p.bg0;
        v.code_bg_color = p.bg0;
        v.window_stroke = Stroke::new(1.0, p.hair_strong);
        v.hyperlink_color = p.primary;
        // Secondary text in the theme's weak color, which reaches 4.5:1 (#41); egui's own is
        // the normal text made see-through.
        v.weak_text_color = Some(p.weak);
        v.text_cursor.stroke = Stroke::new(2.0, p.primary);
        v.selection.bg_fill = alpha(p.primary, if p.dark { 70 } else { 60 });
        v.selection.stroke = Stroke::new(1.0, p.primary);
        v.warn_fg_color = p.temp;
        v.error_fg_color = p.danger;
        let hover_fill = crate::theme::egui_hover_fill(p);
        v.widgets.noninteractive.bg_fill = p.bg1;
        v.widgets.noninteractive.weak_bg_fill = p.bg1;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.hair);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.inactive.bg_fill = p.bg2;
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.hair_strong);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.hovered.bg_fill = p.bg2;
        v.widgets.hovered.weak_bg_fill = hover_fill;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.weak);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.strong);
        v.widgets.active.bg_fill = alpha(p.primary, 40);
        v.widgets.active.weak_bg_fill = alpha(p.primary, 40);
        v.widgets.active.bg_stroke = Stroke::new(1.5, p.primary);
        v.widgets.active.fg_stroke = Stroke::new(1.5, p.strong);
        v.widgets.open.bg_fill = p.bg2;
        v.widgets.open.weak_bg_fill = p.bg2;
        v.widgets.open.bg_stroke = Stroke::new(1.0, p.weak);
        v.widgets.open.fg_stroke = Stroke::new(1.0, p.strong);
    };
    let prefs = crate::theme::prefs(ctx);
    let dark = crate::theme::palette_for(true, &prefs);
    let light = crate::theme::palette_for(false, &prefs);
    ctx.style_mut_of(egui::Theme::Dark, |s| apply(s, &dark));
    ctx.style_mut_of(egui::Theme::Light, |s| apply(s, &light));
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
        ("Meeting notes: move the launch review to Thursday 3pm and invite the design team.", 30),
        ("https://example.com/docs/getting-started", 95),
        ("4111 1111 1111 1111", 12),
        ("git commit -m \"Fix toolbar spacing on small screens\"", 400),
        ("221B Example Street\nSpringfield 01234", 1800),
        ("Tr0ub4dor&3x!", 8),
        ("The quick brown fox jumps over the lazy dog.", 4000),
        ("SELECT name, email FROM users WHERE active = 1;", 7200),
        ("Order #48213 — tracking 1Z999AA10123456784", 86_400),
        ("Thanks for the update! Let's sync tomorrow morning.", 90_000),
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
            rgba.extend_from_slice(&[(60.0 + 180.0 * fx) as u8, (90.0 + 100.0 * fy) as u8, (220.0 - 120.0 * fx) as u8, 255]);
        }
    }
    let hsh = hash_image(w, h, &rgba);
    s.add_image(w, h, rgba, hsh);
    if let Some(c) = s.clips.first_mut() {
        c.created = now - 240;
    }
    let img = s.clips.remove(0);
    s.clips.insert(2, img);
    if let Some(c) = s.clips.iter_mut().find(|c| c.text().is_some_and(|t| t.starts_with("Order"))) {
        c.pinned = true;
    }
    for c in s.clips.iter_mut() {
        if let Some(e) = c.expires_at.as_mut() {
            *e = now + 42;
        }
    }
    // Where some sample items "came from", for the pop-up's details.
    let apps = [
        ("Notes", "com.apple.Notes", "/System/Applications/Notes.app"),
        ("Safari", "com.apple.Safari", "/Applications/Safari.app"),
        ("Terminal", "com.apple.Terminal", "/System/Applications/Utilities/Terminal.app"),
    ];
    for (i, c) in s.clips.iter_mut().enumerate() {
        let (name, id, path) = apps[i % apps.len()];
        if c.secret_id().is_none() {
            c.source = Some(store::AppRef { name: name.into(), id: id.into(), path: path.into() });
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
    for (name, value) in [("Wi-Fi at home", "sample-wifi-pass"), ("Bank card", "4000 0000 0000 0002"), ("GitHub token", "ghp_sampleSAMPLEsample0000")] {
        let _ = s.add_secret(name, value);
    }
    // Show one secret in the history, by name with its padlock.
    if let Some(id) = s.secrets.iter().find(|x| x.name == "GitHub token").map(|x| x.id) {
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
        c.source = Some(store::AppRef { name: "Terminal".into(), id: "com.apple.Terminal".into(), path: "/System/Applications/Utilities/Terminal.app".into() });
        let at = 3.min(s.clips.len());
        s.clips.insert(at, c);
    }
    for c in s.clips.iter_mut() {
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
    s
}

/// Make the sample history `n` items longer, with older plain-text items at the end (for check
/// pictures of a long History, CLIPCRAFT_DEMO_ITEMS=10000). Never saved anywhere.
pub fn add_demo_items(s: &mut Store, n: usize) {
    let Some(template) = s.clips.iter().find(|c| c.text().is_some() && c.sensitive.is_none()).cloned() else { return };
    let oldest = s.clips.iter().map(|c| c.created).min().unwrap_or_else(now_secs);
    s.clips.reserve(n);
    for i in 0..n {
        let text = format!("Sample item {} of {n}: a line of text copied earlier", i + 1);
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

#[cfg(test)]
mod tests {

    #[test]
    fn days_ago_in_both_languages() {
        use crate::i18n::{Language, set_language};
        let now = crate::store::now_secs();
        set_language(Language::English);
        assert_eq!(super::ago(now - 86_400 - 5), "1 d ago");
        assert_eq!(super::ago(now - 3 * 86_400 - 5), "3 d ago");
        set_language(Language::Portuguese);
        assert_eq!(super::ago(now - 86_400 - 5), "há 1 dia");
        assert_eq!(super::ago(now - 3 * 86_400 - 5), "há 3 dias");
        assert_eq!(super::ago(now - 32), "há 32 s");
        set_language(Language::English);
    }
    use eframe::egui;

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
        assert_eq!(super::spoken_title(card, &st, true, &names), "4111 1111 1111 1111");
        let note = find(&|c| c.text().is_some_and(|t| t.starts_with("Meeting")));
        assert_eq!(super::spoken_title(note, &st, false, &names), "Meeting notes…");
        let secret = find(&|c| c.secret_id().is_some());
        assert_eq!(super::spoken_title(secret, &st, false, &names), "Bank card");
    }

    /// #41: the saving pill is a switch with one name, on while saving; section headers are
    /// read as words ("Pinned", not letter by letter); a folding one says if it is open.
    #[test]
    fn pill_and_headers_are_named() {
        use crate::theme::a11y_check::{context, frame, input, named};
        use eframe::egui::accesskit::{Role, Toggled};
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = context();
        let draw = |ui: &mut egui::Ui| {
            super::saving_pill(ui, false, true);
            super::section_header(ui, "PINNED", egui::Color32::WHITE, Some(2));
            super::fold_section(ui, "fold", "Details", None, true, |_| ());
        };
        frame(&ctx, input(vec![]), draw);
        let (nodes, _) = frame(&ctx, input(vec![]), draw);
        let pill = named(&nodes, "Save new copies");
        assert_eq!((pill.role, pill.toggled), (Role::Switch, Some(Toggled::False)));
        assert_eq!(named(&nodes, "Pinned").role, Role::Heading);
        let fold = named(&nodes, "Details");
        assert_eq!((fold.role, fold.toggled), (Role::DisclosureTriangle, Some(Toggled::True)));
        assert_eq!(super::spoken_case("RECENTLY USED"), "Recently used");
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
            assert_eq!(keys, ["⌘", "⇧", "V"]);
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
            assert_eq!(left, ["⌘", "⇧", "←"]);
        } else {
            assert_eq!(left, ["Ctrl", "Shift", "←"]);
        }
    }

    /// One frame of a dialog with a Cancel button that should be the safe default.
    fn frame(ctx: &egui::Context, input: egui::RawInput) -> bool {
        let id = egui::Id::unique("test-dialog");
        let mut cancelled = false;
        let mut out = ctx.run_ui(input, |ui| {
            egui::Modal::new(id).show(ui.ctx(), |ui| {
                let cancel = crate::theme::ghost_button(ui, "Cancel", false);
                super::focus_once(ui, id, &cancel);
                cancelled = cancel.clicked();
                let _ = crate::theme::ghost_button(ui, "Clear everything", true);
            });
        });
        out.textures_delta.clear();
        cancelled
    }

    /// #36: one header for every section, 28 points high, and a folding part that shows its
    /// body only when open (and opens on a click on its header).
    #[test]
    fn section_header_and_fold() {
        let ctx = egui::Context::default();
        let run = |ctx: &egui::Context, input: egui::RawInput| {
            let mut out = (0.0, None, None, egui::Rect::NOTHING);
            let mut full = ctx.run_ui(input, |ui| {
                out.0 = super::section_header(ui, "PINNED", egui::Color32::WHITE, Some(2)).rect.height();
                let top = ui.cursor().top();
                out.1 = super::fold_section(ui, "closed", "Code", None, false, |_| 1);
                out.2 = super::fold_section(ui, "open", "Details", None, true, |_| 2);
                out.3 = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left(), top), egui::vec2(ui.available_width(), super::SECTION_HEADER_H));
            });
            full.textures_delta.clear();
            out
        };
        let (h, closed, open, header) = run(&ctx, egui::RawInput::default());
        assert_eq!(h, super::SECTION_HEADER_H);
        assert_eq!(closed, None);
        assert_eq!(open, Some(2));
        // A click on the closed part's header opens it.
        let at = header.center();
        let click = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        run(&ctx, egui::RawInput { events: vec![egui::Event::PointerMoved(at)], ..Default::default() });
        run(&ctx, egui::RawInput { events: vec![click(true)], ..Default::default() });
        run(&ctx, egui::RawInput { events: vec![click(false)], ..Default::default() });
        let (_, closed, _, _) = run(&ctx, egui::RawInput::default());
        assert_eq!(closed, Some(1));
    }

    #[test]
    fn enter_in_a_dialog_presses_cancel() {
        let ctx = egui::Context::default();
        assert!(!frame(&ctx, egui::RawInput::default()));
        assert!(!frame(&ctx, egui::RawInput::default()));
        let enter = egui::RawInput {
            events: vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
            ..Default::default()
        };
        assert!(frame(&ctx, enter));
    }
}
