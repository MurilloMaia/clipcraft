//! Settings → History & clearing: how much history is kept, in which order, when it clears itself,
//! and clearing it by hand.

use super::controls::*;
use super::lowering::*;
use crate::app::ShelfApp;
use crate::i18n::t;
use crate::store::{self, ClearEvery, SortBy};
use crate::widgets::{self as w, Kind, checkbox};
use eframe::egui;

impl ShelfApp {
    pub(super) fn history(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        group(ui, "How much to keep");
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

        group(ui, "Order");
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

        checkbox(
            ui,
            &mut st.keep_pasted_snippets,
            "Keep pasted snippets in the history",
            Some(
                "A snippet you paste or copy is added to the history, marked as a snippet. Using that item pastes the snippet as it is now, and asks its fields again. It is kept like a copy of the same text: never while saving is paused, and never if a rule says so.",
            ),
        );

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
        note(ui, "Pinned items, snippets and secrets are never removed.");
        self.lowering_dialog(ui.ctx(), st);

        group(ui, "Clear history");
        checkbox(
            ui,
            &mut st.confirm_clear,
            "Ask before clearing the history",
            None,
        );
        checkbox(
            ui,
            &mut st.clear_system_clipboard,
            "Also clear the system clipboard",
            None,
        );
        if w::button(ui, Kind::Danger, "Clear history…").clicked() {
            self.dialogs.confirm_clear = true;
        }
    }
}
