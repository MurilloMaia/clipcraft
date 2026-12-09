//! Settings → Exclusions: the list of apps, and the note about skipping one copy. The texts never
//! saved ("Don't save text like this" before #367) are the "Don't save" rules of Privacy & secrets
//! → Text rules.

use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{self, AppRef};
use crate::sync::LockExt;
use crate::theme::{self as th, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, CornerRadius, Margin, Stroke};

impl ShelfApp {
    pub(super) fn exclude(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use crate::icons::Icon;
        // Linux on Wayland (or an X11 desktop that doesn't publish the active window) can't say
        // which app is in front: say so and switch the list off rather than ignore it silently.
        let unsupported = match platform::front_app_support() {
            platform::FrontAppSupport::Available => None,
            platform::FrontAppSupport::Wayland => Some(
                "On Wayland, apps can't see which app is in front, so ClipCraft can't exclude apps or tell where a copy came from. To use this list, sign in with an X11 (Xorg) session.",
            ),
            platform::FrontAppSupport::Unavailable => Some(
                "This desktop doesn't say which app is in front, so ClipCraft can't exclude apps or tell where a copy came from.",
            ),
        };
        if let Some(msg) = unsupported {
            ui.add_space(8.0);
            w::status(ui, StatusKind::Warning, t(msg));
        }
        anchored(ui, crate::tours::SettingKey::ExcludedApps, |ui| {
            group(ui, "Apps");
        });
        ui.scope(|ui| {
            if unsupported.is_some() {
                ui.disable();
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            radio_pick(
                ui,
                &mut st.exclude_all_except,
                false,
                "Ignore the apps listed",
            );
            radio_pick(
                ui,
                &mut st.exclude_all_except,
                true,
                "Ignore all apps except the ones listed",
            );
            ui.spacing_mut().item_spacing.y = 8.0;
            note(
                ui,
                if st.exclude_all_except {
                    "Only what you copy in the listed apps is saved."
                } else {
                    "Nothing you copy while one of these apps is in front is saved."
                },
            );
            // What ClipCraft saw on the last copy, to check the list works for an app.
            let last = self.store.lock_or_recover().last_copy.clone();
            if last.app.is_some() || !last.reason.is_empty() {
                let app = last
                    .app
                    .clone()
                    .unwrap_or_else(|| t("an unknown app").to_string());
                if last.saved {
                    w::status(
                        ui,
                        StatusKind::Success,
                        &tf("Last copy: from {} — saved", &[&app]),
                    );
                } else {
                    let why = t(last.reason);
                    w::status(
                        ui,
                        StatusKind::Warning,
                        &tf("Last copy: from {} — not saved ({})", &[&app, &why]),
                    );
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
            }
            let pal = th::pal(ui.ctx());
            egui::Frame::new()
                .fill(pal.window)
                .stroke(Stroke::new(1.0, pal.border_subtle))
                .corner_radius(CornerRadius::same(tok::R_CARD))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_min_height(120.0);
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if st.excluded_apps.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            note(ui, "No apps excluded.");
                        });
                    }
                    for (i, a) in st.excluded_apps.iter().enumerate() {
                        // Icon and name only (the id shows on hover).
                        let on = self.settings.exclude_sel == Some(i);
                        let icon = self.media.app_icon(ui.ctx(), &a.path);
                        if Self::picker_row(ui, a, icon, on, false).clicked() {
                            self.settings.exclude_sel = Some(i);
                        }
                    }
                });
            ui.horizontal(|ui| {
                let recent: Vec<AppRef> = self.store.lock_or_recover().recent_apps.clone();
                // "+" opens a picker to choose the app itself (like Finder's Open dialog).
                if w::icon_button(ui, Icon::Plus, "Choose apps to exclude").clicked() {
                    self.settings.open_app_picker();
                }
                if w::icon_button(ui, Icon::Minus, "Remove the selected app").clicked()
                    && let Some(i) = self.settings.exclude_sel.take()
                    && i < st.excluded_apps.len()
                {
                    st.excluded_apps.remove(i);
                }
                let button = w::button(ui, Kind::Secondary, "Recent apps ▾");
                egui::Popup::menu(&button)
                    .frame(w::menu_frame(&pal))
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_min_width(220.0);
                        w::menu_header(ui, "Apps you used recently");
                        let candidates: Vec<AppRef> = recent
                            .into_iter()
                            .filter(|a| !st.excluded_apps.iter().any(|e| e.matches(a)))
                            .collect();
                        for a in &candidates {
                            if w::menu_item(ui, None, &a.name, None, w::MenuFlags::default())
                                .on_hover_text(&a.id)
                                .clicked()
                            {
                                st.excluded_apps.push(a.clone());
                                ui.close();
                            }
                        }
                        if candidates.is_empty() {
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                note(ui, "Switch to the app once, then come back here.");
                            });
                        }
                    });
            });
            ui.spacing_mut().item_spacing.y = 8.0;
            row(ui, "Add by name", |ui| {
                ui.horizontal(|ui| {
                    let r = text_field(
                        ui,
                        &mut self.settings.exclude_new,
                        t("App name"),
                        220.0,
                        false,
                        false,
                    );
                    let valid = !self.settings.exclude_new.trim().is_empty();
                    let add = ui
                        .add_enabled_ui(valid, |ui| w::button(ui, Kind::Secondary, "Add"))
                        .inner
                        .clicked()
                        || (valid
                            && r.lost_focus()
                            // ast-grep-ignore: no-raw-key (Enter in a text row adds what was typed)
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if add {
                        st.excluded_apps.push(AppRef {
                            name: self.settings.exclude_new.trim().to_string(),
                            ..Default::default()
                        });
                        self.settings.exclude_new.clear();
                    }
                });
            });
        });
        anchored(ui, crate::tours::SettingKey::SkipOneCopy, |ui| {
            group(ui, "Skip one copy");
            note(
                ui,
                th::per_os(
                    "Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.",
                    "Use “Ignore next copy” in the tray menu before copying something you don't want saved.",
                ),
            );
        });
        ui.add_space(8.0);
        note(
            ui,
            "Texts you never want saved, like one-time codes, are rules in Privacy & secrets → Text rules.",
        );
    }
}
