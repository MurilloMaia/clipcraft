//! Settings → General.

use super::controls::*;
use super::lowering::*;
use super::types::*;
use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{self, ClearEvery, SortBy};
use crate::views::paste_permission_row;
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

        group(ui, "Behavior");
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
            &mut st.auto_paste,
            "Paste automatically after choosing an item",
            None,
        );
        if cfg!(target_os = "macos") && st.auto_paste {
            nested(ui, true, paste_permission_row);
        }
        checkbox(
            ui,
            &mut st.hide_after_use,
            "Hide the window after choosing",
            None,
        );
        checkbox(
            ui,
            &mut st.snippet_cursor,
            "Move the cursor to {cursor} after pasting a snippet",
            Some(
                "After the paste, ClipCraft presses the left arrow to put the cursor back where the snippet has {cursor}. It needs the same permission as pasting for you, and a few apps ignore it. Off: the cursor stays at the end.",
            ),
        );
        row(ui, "Between items pasted together", |ui| {
            let opts: Vec<(clipcraft_selection::JoinSeparator, &str)> =
                clipcraft_selection::JoinSeparator::ALL
                    .iter()
                    .map(|s| (*s, s.label()))
                    .collect();
            pick(ui, &mut st.join_separator, &opts, 180.0);
            note(
                ui,
                "When you pick several history items or snippets with Shift-click or ⌘-click (Ctrl-click), they are pasted in the order you picked them, with this between them.",
            );
        });

        group(ui, "History");
        row(ui, "History limit", |ui| {
            ui.horizontal(|ui| {
                if let Some(v) =
                    committed_number(ui, "max-history", st.max_history, 5..=100_000, "")
                {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Limit(v));
                }
                unit_label(ui, t("items"));
            });
        });
        anchored(ui, crate::tours::SettingKey::SortBy, |ui| {
            row(ui, "Sort history by", |ui| {
                pick(
                    ui,
                    &mut st.sort_by,
                    &[
                        (SortBy::LastUsed, "Last used"),
                        (SortBy::Copied, "Time copied"),
                        (SortBy::MostUsed, "Most used"),
                    ],
                    180.0,
                );
            });
        });
        row(ui, "Pinned items", |ui| {
            pick(
                ui,
                &mut st.collapse_pins,
                &[(false, "At the top"), (true, "Folded into one line")],
                220.0,
            );
            note(
                ui,
                "Folded: History shows one line, “Pinned (7) ▸”, that opens them. A search always shows them.",
            );
        });
        anchored(ui, crate::tours::SettingKey::Duplicates, |ui| {
            row(ui, "Copying the same thing", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                checkbox(
                    ui,
                    &mut st.save_duplicates,
                    "Save it again when it is copied again",
                    None,
                );
                nested(ui, st.save_duplicates, |ui| {
                    checkbox(
                        ui,
                        &mut st.replace_duplicate,
                        "Replace the previous entry (move it to the top)",
                        None,
                    )
                });
            });
        });

        group(ui, "Automatic deletion");
        checkbox(
            ui,
            &mut st.clear_on_quit,
            "Clear history when ClipCraft quits",
            None,
        );
        let mut periodic = st.clear_every != ClearEvery::Never;
        if checkbox(ui, &mut periodic, "Clear history periodically", None).changed() {
            st.clear_every = if periodic {
                ClearEvery::Day
            } else {
                ClearEvery::Never
            };
        }
        nested(ui, st.clear_every != ClearEvery::Never, |ui| {
            let mut every = if st.clear_every == ClearEvery::Never {
                ClearEvery::Day
            } else {
                st.clear_every
            };
            if named(ui, "Clear history periodically", |ui| {
                pick(
                    ui,
                    &mut every,
                    &[
                        (ClearEvery::Hour, "Every hour"),
                        (ClearEvery::Day, "Every day"),
                        (ClearEvery::Week, "Every week"),
                    ],
                    160.0,
                )
            }) && st.clear_every != ClearEvery::Never
            {
                st.clear_every = every;
            }
        });
        // A tick box and a number, instead of "0 days" meaning off (#29). The number stays
        // remembered while the box is off.
        let mut on = st.max_age_days > 0;
        let days = if on {
            st.max_age_days
        } else {
            st.max_age_days_last.clamp(1, 365)
        };
        ui.horizontal(|ui| {
            if checkbox(ui, &mut on, "Remove items older than", None).changed() {
                if on {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Age(days));
                } else {
                    st.max_age_days_last = st.max_age_days;
                    st.max_age_days = 0;
                }
            }
            ui.add_enabled_ui(on, |ui| {
                if let Some(v) = committed_number(ui, "max-age-days", days, 1..=365, t(" days")) {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Age(v));
                }
            });
        });
        note(ui, "Pinned items, snippets and secrets are never removed.");
        self.lowering_dialog(ui.ctx(), st);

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
        checkbox(
            ui,
            &mut st.start_in_tray,
            if mac {
                t("Start hidden in the menu bar")
            } else {
                t("Start hidden in the tray")
            },
            None,
        );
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
