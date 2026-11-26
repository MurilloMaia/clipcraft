//! Short messages at the bottom of the window: success, info and error.
//!
//! Success and info leave on their own, after a time that grows with the length of the text.
//! Errors are drawn in the danger color with a warning sign, stay at least
//! `ERROR_MIN_SECS` (and while the pointer rests on them), and can be closed with ✕. An error
//! starts with a plain sentence; the system's own wording, if any, goes on a second, smaller
//! line (`detail`).

use crate::theme::Named as _;
use crate::app::ShelfApp;
use crate::icons::{self, Icon};
use crate::theme as th;
use eframe::egui::{self, Align2, Color32, CornerRadius, Margin, RichText, Sense, Stroke, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    /// It worked ("Copied").
    Success,
    /// Worth knowing, nothing went wrong ("Recording paused").
    Info,
    /// Something failed: say what, and what to do next.
    Error,
}

/// The shortest time an error stays on screen.
pub const ERROR_MIN_SECS: f64 = 6.0;
/// The shortest time any other message stays.
const MIN_SECS: f64 = 1.8;
/// Messages up to this many characters get the shortest time.
const SHORT_CHARS: f64 = 24.0;
/// Extra time per character past that (reading at about 15 characters a second).
const SECS_PER_CHAR: f64 = 0.065;

/// How long a message stays: longer text stays longer, errors at least `ERROR_MIN_SECS`.
pub fn hold_secs(kind: ToastKind, text: &str) -> f64 {
    hold_for(kind, text.chars().count())
}

fn hold_for(kind: ToastKind, chars: usize) -> f64 {
    let extra = (chars as f64 - SHORT_CHARS).max(0.0) * SECS_PER_CHAR;
    match kind {
        ToastKind::Error => (ERROR_MIN_SECS + extra).min(20.0),
        ToastKind::Success | ToastKind::Info => (MIN_SECS + extra).min(8.0),
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub kind: ToastKind,
    pub msg: String,
    /// The system's own words for an error, shown smaller under `msg`.
    pub detail: Option<String>,
    pub shown_at: f64,
    pub until: f64,
}

impl Toast {
    pub fn new(kind: ToastKind, msg: String, detail: Option<String>, now: f64) -> Self {
        let detail = detail.map(|d| d.trim().to_string()).filter(|d| !d.is_empty() && *d != msg);
        let secs = hold_secs(kind, &format!("{msg}{}", detail.as_deref().unwrap_or("")));
        Toast { kind, msg, detail, shown_at: now, until: now + secs }
    }
}

const QUEUED_ERROR: &str = "queued-error-toast";

/// An error toast from UI code that has no `ShelfApp` at hand (a free widget function).
/// `msg` is a plain, translated sentence; it shows when the toasts are next drawn.
pub fn queue_error(ctx: &egui::Context, msg: impl Into<String>) {
    let msg = msg.into();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(QUEUED_ERROR), msg));
    // The toasts may already be drawn for this frame (the welcome comes after them).
    ctx.request_repaint();
}

/// The error shown when System Settings would not open on the Accessibility page.
pub fn settings_open_failed() -> &'static str {
    crate::i18n::t("Couldn't open System Settings. Open it yourself and go to Privacy & Security → Accessibility.")
}

impl ShelfApp {
    /// A success message ("Copied").
    pub(crate) fn toast(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.toast_kind(ctx, ToastKind::Success, msg, None);
    }

    /// Something worth knowing that isn't a success or a failure.
    pub(crate) fn toast_info(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.toast_kind(ctx, ToastKind::Info, msg, None);
    }

    /// Something failed. `msg` is a plain sentence; `detail` the system's own words, if any.
    pub(crate) fn toast_error(&mut self, ctx: &egui::Context, msg: impl Into<String>, detail: Option<String>) {
        self.toast_kind(ctx, ToastKind::Error, msg, detail);
    }

    pub(crate) fn toast_kind(&mut self, ctx: &egui::Context, kind: ToastKind, msg: impl Into<String>, detail: Option<String>) {
        self.toast = Some(Toast::new(kind, msg.into(), detail, ctx.input(|i| i.time)));
    }

    pub(crate) fn draw_toast(&mut self, ctx: &egui::Context) {
        if let Some(msg) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::unique(QUEUED_ERROR))) {
            self.toast_error(ctx, msg, None);
        }
        let Some(toast) = self.toast.clone() else { return };
        let now = ctx.input(|i| i.time);
        if now > toast.until {
            self.toast = None;
            return;
        }
        let pal = th::pal(ctx);
        let error = toast.kind == ToastKind::Error;
        let age = (now - toast.shown_at) as f32;
        let left = (toast.until - now) as f32;
        let reduce = th::reduce_motion(ctx);
        // In: 180ms rise + fade. Out: 220ms fade + small drop.
        let (opacity, dy) = if reduce {
            (1.0, 0.0)
        } else if age < 0.18 {
            let t = age / 0.18;
            (t, 12.0 * (1.0 - t))
        } else if left < 0.22 {
            let t = left / 0.22;
            (t, 6.0 * (1.0 - t))
        } else {
            (1.0, 0.0)
        };
        ctx.request_repaint();
        let (icon, icon_color, border) = match toast.kind {
            ToastKind::Success => (Icon::Check, pal.success, th::alpha(pal.primary, 90)),
            ToastKind::Info => (Icon::Info, pal.primary, th::alpha(pal.primary, 90)),
            ToastKind::Error => (Icon::Warning, pal.danger, th::alpha(pal.danger, 170)),
        };
        // Above the "Deleted · Undo" toast when that one is showing.
        let base = if self.undo.is_some() { -96.0 } else { -46.0 };
        let mut close = false;
        let area = egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, base + dy))
            .order(egui::Order::Foreground)
            .interactable(error)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                egui::Frame::new()
                    .fill(th::alpha(pal.bg2, 245))
                    .stroke(Stroke::new(if error { 1.5 } else { 1.0 }, border))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(16, 9))
                    .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) })
                    .show(ui, |ui| {
                        ui.set_max_width(460.0);
                        ui.horizontal(|ui| {
                            icons::show(ui, icon, 15.0, icon_color);
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(RichText::new(&toast.msg).color(pal.strong)).wrap());
                                if let Some(d) = &toast.detail {
                                    ui.add(egui::Label::new(RichText::new(d).size(11.5).color(pal.weak)).wrap());
                                }
                            });
                            if error {
                                let x = icons::show(ui, Icon::Close, 13.0, pal.weak)
                                    .interact(Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(crate::i18n::t("Close"))
                                    .named(crate::i18n::t("Close"));
                                th::focus_ring(ui.painter(), &x, x.rect.expand(3.0), 4);
                                if x.clicked() {
                                    close = true;
                                }
                            }
                        });
                    });
            });
        if close {
            self.toast = None;
        } else if error && area.response.contains_pointer() {
            // Kept while the pointer rests on it, so it can be read to the end.
            if let Some(t) = &mut self.toast {
                t.until = t.until.max(now + 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_stay_at_least_six_seconds() {
        assert!(hold_secs(ToastKind::Error, "Oops") >= ERROR_MIN_SECS);
        assert!(hold_secs(ToastKind::Success, "Copied") < ERROR_MIN_SECS);
        let t = Toast::new(ToastKind::Error, "Couldn't reach the clipboard".into(), None, 100.0);
        assert!(t.until - t.shown_at >= ERROR_MIN_SECS);
    }

    #[test]
    fn longer_text_stays_longer() {
        let short = hold_secs(ToastKind::Success, "Copied");
        let long = hold_secs(ToastKind::Success, "Copied. To paste for you, allow “ClipCraft” under Accessibility");
        assert_eq!(short, MIN_SECS);
        assert!(long > short + 2.0, "{long}");
        assert!(hold_secs(ToastKind::Info, &"x".repeat(10_000)) <= 8.0);
        assert!(hold_secs(ToastKind::Error, &"x".repeat(200)) > hold_secs(ToastKind::Error, "x"));
    }

    #[test]
    fn detail_counts_and_is_dropped_when_empty_or_repeated() {
        let plain = Toast::new(ToastKind::Error, "Couldn't save the backup.".into(), None, 0.0);
        let with = Toast::new(ToastKind::Error, "Couldn't save the backup.".into(), Some("Permission denied (os error 13), a long reason".into()), 0.0);
        assert!(with.until > plain.until);
        assert!(Toast::new(ToastKind::Error, "A".into(), Some("  ".into()), 0.0).detail.is_none());
        assert!(Toast::new(ToastKind::Error, "A".into(), Some("A".into()), 0.0).detail.is_none());
    }
}
