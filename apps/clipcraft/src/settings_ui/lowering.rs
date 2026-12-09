//! The "Lower the history limit?" / "Remove old items?" question that a limit or age change can raise.

use super::Section;
use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::store;
use crate::sync::LockExt;
use crate::theme::{self as th, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui;

/// A committed change to a setting that can remove history items.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lowering {
    /// New "History limit".
    Limit(usize),
    /// New "Remove items older than" (days; 0 = off).
    Age(u32),
}

impl Lowering {
    /// How many items this change would remove right away.
    pub(super) fn removes(self, s: &store::Store) -> usize {
        match self {
            Lowering::Limit(v) => s.trim_count(v),
            Lowering::Age(d) => s.age_count(d, store::now_secs()),
        }
    }

    pub(super) fn apply(self, st: &mut store::Settings) {
        match self {
            Lowering::Limit(v) => st.max_history = v,
            Lowering::Age(d) => {
                st.max_age_days = d;
                if d > 0 {
                    st.max_age_days_last = d;
                }
            }
        }
    }
}

pub(super) fn lowering_id() -> egui::Id {
    egui::Id::unique("settings-lowering-confirm")
}

/// Is "Lower the history limit?" / "Remove old items?" open (the tour offer card waits)?
pub(crate) fn lowering_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Lowering>(lowering_id()).is_some())
}

/// Open "Lower the history limit?" for `change`, as typing a lower limit would (tests).
#[cfg(test)]
pub(crate) fn ask_lowering(ctx: &egui::Context, change: Lowering) {
    ctx.data_mut(|d| d.insert_temp(lowering_id(), change));
}

/// Close it, as Cancel would (tests).
#[cfg(test)]
pub(crate) fn close_lowering(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
}

impl ShelfApp {
    /// Apply the change, or ask first when it would remove items.
    pub(super) fn lower_or_ask(
        &mut self,
        ctx: &egui::Context,
        st: &mut store::Settings,
        change: Lowering,
    ) {
        if change.removes(&self.store.lock_or_recover()) == 0 {
            change.apply(st);
        } else {
            ctx.data_mut(|d| d.insert_temp(lowering_id(), change));
        }
    }

    /// Check pictures only (`CLIPCRAFT_OPEN_DIALOG=lower|old-items`): open "Lower the history
    /// limit?" or "Remove old items?" for a value that would remove some of the sample items.
    pub(crate) fn open_lowering_demo(&mut self, ctx: &egui::Context, age: bool) {
        let s = self.store.lock_or_recover();
        let change = if age {
            (1..=365)
                .rev()
                .map(Lowering::Age)
                .find(|c| c.removes(&s) > 0)
        } else {
            (5..s.clips.len().max(5))
                .map(Lowering::Limit)
                .find(|c| c.removes(&s) > 0)
        };
        drop(s);
        if let Some(c) = change {
            self.settings.section = Section::History;
            ctx.data_mut(|d| d.insert_temp(lowering_id(), c));
        }
    }

    /// "This removes the N oldest items. Lower the limit?"
    pub(super) fn lowering_dialog(&mut self, ctx: &egui::Context, st: &mut store::Settings) {
        let Some(change) = ctx.data(|d| d.get_temp::<Lowering>(lowering_id())) else {
            return;
        };
        // Counted again each frame: the history may have changed since the value was typed.
        let n = change.removes(&self.store.lock_or_recover());
        if n == 0 {
            change.apply(st);
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
            return;
        }
        let (title, body, ok) = match change {
            Lowering::Limit(_) => (
                t("Lower the history limit?"),
                if n == 1 {
                    t("This removes the oldest item. Lower the limit?").to_string()
                } else {
                    tf("This removes the {} oldest items. Lower the limit?", &[&n])
                },
                "Lower the limit",
            ),
            Lowering::Age(days) => (
                t("Remove old items?"),
                {
                    let age = crate::i18n::tn(days as usize, "{} day", "{} days");
                    if n == 1 {
                        tf("This removes 1 item older than {}. Continue?", &[&age])
                    } else {
                        tf(
                            "This removes {} items older than {}. Continue?",
                            &[&n, &age],
                        )
                    }
                },
                "Remove them",
            ),
        };
        let mut done = false;
        let modal_id = egui::Id::unique("settings-lowering-modal");
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_CONFIRM - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(ui, title);
            dialog_body(ui, &body);
            w::status(
                ui,
                StatusKind::Info,
                t("Pinned items, snippets and secrets are never removed."),
            );
            let b = w::dialog_buttons(ui, "Cancel", ok, Kind::DangerFill, None);
            // Cancel is the safe default (it has the focus: Enter or Space presses it).
            crate::views::focus_once(ui, modal_id, &b.cancel);
            if b.confirm.clicked() {
                change.apply(st);
                done = true;
            }
            if th::Hint::hint_action(b.cancel, "dialog.cancel").clicked() {
                done = true;
            }
        });
        if done || resp.should_close() {
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
            crate::views::forget_focus(ctx, modal_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowering_counts_and_applies() {
        let mut s = store::Store::empty(None);
        for i in 0..40 {
            s.add_text(format!("item {i}"));
        }
        assert_eq!(Lowering::Limit(500).removes(&s), 0);
        assert_eq!(Lowering::Limit(2).removes(&s), 38);
        assert_eq!(Lowering::Age(0).removes(&s), 0);
        assert_eq!(Lowering::Age(1).removes(&s), 0); // all copied just now
        let mut st = store::Settings::default();
        Lowering::Limit(500).apply(&mut st);
        Lowering::Age(7).apply(&mut st);
        assert_eq!((st.max_history, st.max_age_days), (500, 7));
        assert_eq!(
            st.max_age_days_last, 7,
            "the number is remembered for when the box is ticked again"
        );
        Lowering::Age(0).apply(&mut st);
        assert_eq!((st.max_age_days, st.max_age_days_last), (0, 7));
    }
}
