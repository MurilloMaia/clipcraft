//! Settings → Advanced.

use super::controls::*;
use crate::app::ShelfApp;
use crate::store;
use crate::sync::LockExt;
use crate::theme as th;
use crate::tour_ui::TourAnchor;
use crate::widgets::{self as w, Kind, checkbox};
use eframe::egui;

impl ShelfApp {
    pub(super) fn advanced(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use crate::icons::Icon;
        group(ui, "Start over");
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Undo),
            "Restore factory settings…",
        )
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::FactoryReset,
        ))
        .clicked()
        {
            self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                level: crate::onboarding::ResetLevel::Settings,
                confirm: String::new(),
            });
        }
        note(ui, "Choose how much to reset; you can save a backup first.");
        // Only while history.db couldn't be read or is from a newer ClipCraft (#137).
        if self.store.lock_or_recover().history_can_be_set_aside() {
            group(ui, "History file");
            note(
                ui,
                "The saved history can't be used, so new copies aren't saved. Set it aside to start a new one: the old file is kept and renamed, and nothing is deleted.",
            );
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::History),
                "Set the old history aside and start fresh…",
            )
            .clicked()
            {
                self.ask_set_history_aside();
            }
        }
        group(ui, "Clearing the history");
        checkbox(
            ui,
            &mut st.clear_system_clipboard,
            "Also clear the system clipboard",
            None,
        );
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
        group(ui, "While choosing an item");
        checkbox(
            ui,
            &mut st.alt_deletes,
            th::per_os(
                "Hold ⌥ Option to delete it from the history",
                "Hold Alt to delete it from the history",
            ),
            None,
        );
        checkbox(
            ui,
            &mut st.shift_paste_deletes,
            "Hold ⇧ Shift to paste it and then delete it",
            None,
        );
        note(
            ui,
            th::per_os(
                "Works with Return and clicks in the window (Shift with a double-click).",
                "Works with Enter and clicks in the window (Shift with a double-click).",
            ),
        );
        // ⇧⏎ was "Paste as plain text" (#220); say where that went (#326).
        if st.shift_paste_deletes {
            note(
                ui,
                th::per_os(
                    "⇧⏎ then pastes and deletes, not as plain text. To paste as plain text, use More actions or ⇧⌘A, then P.",
                    "Shift+Enter then pastes and deletes, not as plain text. To paste as plain text, use More actions or Ctrl+Shift+A, then P.",
                ),
            );
        }
    }
}
