//! What more than one tour group needs: the practice tours' last card, the keycaps, and the
//! Real tours' step helpers and bases.

use crate::app::{ShelfApp, Tab};
use crate::i18n::t;
use crate::settings_ui::Section;
use crate::sync::LockExt;
use crate::tours::{CardAction, Ctx, StepCopy};
use eframe::egui;

// ------------------------------------------------------------------ batch A (§7.3, T7)

/// The final card of a practice tour says once that real copies are kept (§4.4).
pub(super) fn last_body(c: &Ctx, body: &str) -> String {
    if c.copied_during_tour {
        format!(
            "{body} {}",
            t("Things you copied during the tour are in your history as usual.")
        )
    } else {
        body.to_string()
    }
}

/// The pop-up steps are shown only when the shortcut opens the pop-up (§7.3: in full-window
/// mode `popup` skips P2 and P3).
pub(super) fn opens_popup(c: &Ctx) -> bool {
    !c.opens_window
}

/// The keycaps of an action's first key, as the keymap has it now (empty: it has no key).
pub(super) fn caps_for(id: &str) -> Vec<String> {
    let km = crate::keymap::current();
    km.bound(id)
        .first()
        .map(|b| b.chord.caps(km.os()))
        .unwrap_or_default()
}

/// A "Try it" line that names a key: `with_key` when the action has one (the keycaps follow),
/// `without` when the person removed it.
pub(super) fn try_text(id: &str, with_key: &'static str, without: &'static str) -> &'static str {
    if crate::keymap::shown(id).is_some() {
        with_key
    } else {
        without
    }
}

/// The keycaps for a fixed shortcut, in this system's words (`theme::sc`): "⇧", "⌘", "N" on a
/// Mac, "Ctrl", "Shift", "N" elsewhere.
pub(super) fn caps(mods: &str, key: &str) -> Vec<String> {
    let shown = crate::theme::sc(mods, key);
    if crate::theme::os() != crate::theme::Os::Mac {
        return shown.split('+').map(str::to_string).collect();
    }
    let mut out: Vec<String> = Vec::new();
    let mut rest = String::new();
    for ch in shown.chars() {
        if rest.is_empty() && "⌃⌥⇧⌘".contains(ch) {
            out.push(ch.to_string());
        } else {
            rest.push(ch);
        }
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

// ------------------------------------------------------------------ batch C (§7.4, T9)
//
// The Real tours: they run on the person's own app, never in practice mode (§4.1). The
// settings tours point at real controls, and the person may change real settings with them,
// as anywhere in Settings (Q10); the last step lists what changed and offers "Put back what I
// had" (§4.5). Show me never changes a setting for them: on a Real tour it only marks the step
// shown. `import-export`, `reset` and `start-fresh` are Look only, and every setup runs with
// `ToursUi::acting` on, so the calls that export, import, reset, set the history aside or check
// for updates refuse while a tour's own code runs.

/// The `{menu}` of §7.4 in a whole sentence: the macOS words or the others'.
pub(super) fn per_os<'a>(c: &Ctx, mac: &'a str, other: &'a str) -> &'a str {
    if c.mac { mac } else { other }
}

/// A settings tour's last step: what it says, plus the put-back card when the person changed
/// any of the tour's own settings (§4.5).
pub(super) fn with_put_back(c: &Ctx, copy: StepCopy) -> StepCopy {
    if c.changes.is_empty() {
        return copy;
    }
    let title = crate::i18n::tn(
        c.changes.len(),
        "You changed {} setting during this tour.",
        "You changed {} settings during this tour.",
    );
    copy.changes(&title, c.changes.clone())
        .primary(t("Keep them"))
        .finish(t("Put back what I had"), CardAction::PutBack)
}

/// A Real Do step's success line: what happened, or, after Show me (which changes nothing on
/// a Real tour), where it is.
pub(super) fn real_success<'a>(c: &Ctx, done: &'a str) -> &'a str {
    if c.shown {
        t("That's where it is. Nothing was changed.")
    } else {
        done
    }
}

/// While saving is paused (from the `privacy` tour's first step, or before), its other steps
/// carry Resume (§7.4: "Next step's setup offers Resume").
pub(super) fn offer_resume(c: &Ctx, copy: StepCopy) -> StepCopy {
    if c.paused {
        copy.finish(t("Resume saving"), CardAction::ResumeSaving)
    } else {
        copy
    }
}

impl ShelfApp {
    /// Where a Real tour's step starts: the full window (never the pop-up) on `tab`, with no
    /// Clear history? open.
    pub(super) fn real_base(&mut self, ctx: &egui::Context, tab: Tab) {
        if self.popup.open.is_some() {
            self.restore_full_layout(ctx);
        }
        self.tab = tab;
        self.dialogs.confirm_clear = false;
    }

    /// Settings → `section`.
    pub(super) fn settings_at(&mut self, ctx: &egui::Context, section: Section) {
        self.real_base(ctx, Tab::Settings);
        self.settings.section = section;
    }

    /// The Snippets screen on its first folder, where the folder's ··· menu is.
    pub(super) fn snippets_folder_base(&mut self, ctx: &egui::Context) {
        self.real_base(ctx, Tab::Snippets);
        crate::snippets_ui::set_popover_open(ctx, false);
        let first = self.store.lock_or_recover().default_folder_id();
        if first.is_some() {
            self.snippets.all = false;
            self.snippets.sel_folder = first;
        }
    }
}
