//! Settings → General.

use super::controls::*;
use super::types::*;
use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store;
use crate::widgets::{self as w, StatusKind, checkbox};
use eframe::egui;

impl ShelfApp {
    pub(super) fn general(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        // The one shortcut most people want, first (#29). The others are under Shortcuts.
        group(ui, "Shortcut");
        row(ui, "Open ClipCraft", |ui| {
            self.shortcut_field(ui, st, HotAction::History);
            if let Some(e) = &self.hotkeys.error {
                w::status(ui, StatusKind::Danger, e);
            }
            if let Some(c) = &self.keys.editor.general_clash {
                w::status(ui, StatusKind::Warning, c);
                note(
                    ui,
                    "Press other keys here, or settle it on the Shortcuts page.",
                );
            }
            note(
                ui,
                "Works from any app. Click the box and press the keys you want.",
            );
        });
        anchored(ui, crate::tours::SettingKey::OpenMode, |ui| {
            row(ui, "Shortcut opens", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                radio_pick(
                    ui,
                    &mut st.open_mode,
                    store::OpenMode::Popup,
                    "The quick pop-up",
                );
                radio_pick(
                    ui,
                    &mut st.open_mode,
                    store::OpenMode::Window,
                    "The full ClipCraft window",
                );
            });
        });

        group(ui, "Search");
        search_mode(ui, st);

        group(ui, "Startup");
        let mut login = st.launch_at_login;
        // Never in practice mode (the section is disabled then, too).
        if checkbox(ui, &mut login, "Start ClipCraft when I log in", None).changed()
            && !self.practising()
        {
            match platform::set_launch_at_login(login) {
                Ok(()) => {
                    st.launch_at_login = login;
                    self.settings.login_error = None;
                }
                Err(e) => {
                    self.settings.login_error =
                        Some(tf("Couldn't change it: {}", &[&e.to_string()]));
                }
            }
        }
        if let Some(e) = &self.settings.login_error {
            w::status(ui, StatusKind::Danger, e);
        }
        checkbox(
            ui,
            &mut st.show_splash,
            "Show a splash screen when opening ClipCraft",
            None,
        );
        checkbox(
            ui,
            &mut st.start_in_tray,
            if cfg!(target_os = "macos") {
                t("Start hidden in the menu bar")
            } else {
                t("Start hidden in the tray")
            },
            None,
        );

        group(ui, "Window");
        let mac = cfg!(target_os = "macos");
        anchored(ui, crate::tours::SettingKey::KeepRunning, |ui| {
            checkbox(
                ui,
                &mut st.close_to_tray,
                if mac {
                    t("Keep ClipCraft running in the menu bar when I close the window")
                } else {
                    t("Keep ClipCraft running in the tray when I close the window")
                },
                None,
            )
        });
        if mac {
            checkbox(
                ui,
                &mut st.hide_dock_in_tray,
                "Hide the Dock icon while hidden",
                None,
            );
        }
    }
}
