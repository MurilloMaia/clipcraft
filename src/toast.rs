//! Short messages at the bottom of the window: success, info and error.
//!
//! Success and info leave on their own, after a time that grows with the length of the text.
//! Errors are drawn in the danger color with a warning sign, stay at least
//! `ERROR_MIN_SECS` (and while the pointer rests on them), and can be closed with ✕. An error
//! starts with a plain sentence; the system's own wording, if any, goes on a second, smaller
//! line (`detail`).

use crate::app::ShelfApp;
use crate::icons::Icon;
use crate::sync::LockExt;
use crate::theme as th;
use crate::widgets;
use eframe::egui::{self, Align2, Pos2, Rect, pos2};

/// The message at the bottom of the window, and the "Undo" offered after a deletion.
pub(crate) struct ToastState {
    /// The message showing, if any.
    pub(crate) current: Option<Toast>,
    /// The last deleted history item or snippet, while "Undo" is offered.
    pub(crate) undo: Option<crate::undo::Undo>,
    /// Data files that couldn't be read at start (and so are never saved over this session):
    /// said once, in an error toast on the first frame drawn (worded then, in the language
    /// the window shows).
    pub(crate) unreadable_note: bool,
    /// The store's `save_error` has been shown in a toast (once per run of failed saves).
    pub(crate) save_error_shown: bool,
    /// A tour step asks for the Undo (docs/specs/tours.md §6.5): in practice mode "Deleted ·
    /// Undo" stays up while it is on, instead of going after 5 s. Off on every practice swap.
    pub(crate) hold: bool,
}

impl Default for ToastState {
    fn default() -> Self {
        Self {
            current: None,
            undo: None,
            unreadable_note: true,
            save_error_shown: false,
            hold: false,
        }
    }
}

impl ToastState {
    /// The clipboard couldn't be read or written (another app may be holding it).
    pub(crate) fn clipboard_error(&mut self, ctx: &egui::Context) {
        self.error(
            ctx,
            crate::i18n::t("Couldn't reach the clipboard. Try again in a moment."),
            None,
        );
    }

    /// A success message ("Copied").
    pub(crate) fn success(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.show(ctx, ToastKind::Success, msg, None);
    }

    /// Something worth knowing that isn't a success or a failure.
    pub(crate) fn info(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.show(ctx, ToastKind::Info, msg, None);
    }

    /// Something failed. `msg` is a plain sentence; `detail` the system's own words, if any.
    pub(crate) fn error(
        &mut self,
        ctx: &egui::Context,
        msg: impl Into<String>,
        detail: Option<String>,
    ) {
        self.show(ctx, ToastKind::Error, msg, detail);
    }

    /// A message of `kind`, in place of the one showing.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        kind: ToastKind,
        msg: impl Into<String>,
        detail: Option<String>,
    ) {
        self.current = Some(Toast::new(kind, msg.into(), detail, ctx.input(|i| i.time)));
    }

    /// Which toast shows this frame (`front`).
    pub(crate) fn front(&self, ctx: &egui::Context) -> Option<Front> {
        let now = ctx.input(|i| i.time);
        let message = self
            .current
            .as_ref()
            .filter(|t| now <= t.until)
            .map(|t| t.shown_at);
        let undo = self
            .undo
            .as_ref()
            .filter(|u| now <= u.until)
            .map(|u| u.until - crate::undo::UNDO_SECS);
        front(message, undo)
    }
}

/// Where a toast's bottom edge sits: 12 points above the status bar (spec §4.13, §5.3).
pub const TOAST_Y: f32 = -(th::tok::STATUS_H + 12.0);

/// Which of the two toasts shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Front {
    /// The success, info or error toast.
    Message,
    /// "Deleted · Undo".
    Undo,
}

/// One toast at a time (spec §4.13: a new toast replaces the one showing; they never stack):
/// the one that showed last, given when each showed (None: not showing). The undo toast hidden
/// by a newer message still works through ⌘Z, and shows again if its time isn't up when the
/// message goes.
pub fn front(message_at: Option<f64>, undo_at: Option<f64>) -> Option<Front> {
    match (message_at, undo_at) {
        (None, None) => None,
        (Some(_), None) => Some(Front::Message),
        (None, Some(_)) => Some(Front::Undo),
        (Some(m), Some(u)) => Some(if m > u { Front::Message } else { Front::Undo }),
    }
}

/// Where a toast's bottom centre goes: the middle of `column` (History's list column, or the
/// content area), 12 points above the status bar of a window whose content ends at `bottom`.
pub fn toast_anchor(column: Rect, bottom: f32) -> Pos2 {
    pos2(column.center().x, bottom + TOAST_Y)
}

/// Where the toasts on screen are: the message toast and "Deleted · Undo", as of the frame they
/// were last drawn in. The tour's card keeps off them (docs/specs/tours.md §5.3).
pub(crate) fn shown_toasts(ctx: &egui::Context) -> Vec<Rect> {
    ["toast", "undo-toast"]
        .into_iter()
        .filter_map(|name| {
            let id = egui::Id::unique(name);
            let layer = egui::LayerId::new(egui::Order::Foreground, id);
            ctx.memory(|m| m.areas().is_visible(&layer).then(|| m.area_rect(id)))
                .flatten()
        })
        .collect()
}

/// How wide a toast may grow in `column`: 12 from each side, at most 460.
pub fn toast_max_width(column: Rect) -> f32 {
    (column.width() - 24.0).clamp(160.0, 460.0)
}

/// A toast's (opacity, downward offset) `age` seconds after it showed, with `left` seconds to go:
/// in, a fade and an 8-point rise over `MOTION_BASE`; out, a fade over `MOTION_FAST`. Reduce
/// motion keeps the fades (they move nothing) and drops the rise (spec §2.4).
pub fn toast_motion(age: f32, left: f32, reduce: bool) -> (f32, f32) {
    let fade_in = th::fade_secs(reduce, th::tok::MOTION_BASE);
    let rise = th::move_secs(reduce, th::tok::MOTION_BASE);
    let fade_out = th::fade_secs(reduce, th::tok::MOTION_FAST);
    let opacity = (age / fade_in).min(left / fade_out).clamp(0.0, 1.0);
    let dy = if rise > 0.0 {
        8.0 * (1.0 - (age / rise).clamp(0.0, 1.0))
    } else {
        0.0
    };
    (opacity, dy)
}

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
        let detail = detail
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty() && *d != msg);
        let secs = hold_secs(kind, &format!("{msg}{}", detail.as_deref().unwrap_or("")));
        Toast {
            kind,
            msg,
            detail,
            shown_at: now,
            until: now + secs,
        }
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
    crate::i18n::t(
        "Couldn't open System Settings. Open it yourself and go to Privacy & Security → Accessibility.",
    )
}

impl ShelfApp {
    /// Changes couldn't be saved (`Store::save_error`): said once, in an error toast with the
    /// system's words, until a save works again. The store keeps trying meanwhile.
    pub(crate) fn note_save_error(&mut self, ctx: &egui::Context) {
        let error = self.real_store().lock_or_recover().save_error.clone();
        match error {
            Some(detail) if !self.toasts.save_error_shown => {
                self.toasts.save_error_shown = true;
                self.toasts.error(
                    ctx,
                    crate::i18n::t("Couldn't save your changes. ClipCraft will keep trying."),
                    Some(detail),
                );
            }
            Some(_) => {}
            None => self.toasts.save_error_shown = false,
        }
    }

    /// Where toasts go this frame: History's list column, else the content right of the sidebar.
    pub(crate) fn toast_rect(&self, ctx: &egui::Context) -> Rect {
        let window = ctx.content_rect();
        self.shell.toast_column.unwrap_or_else(|| {
            Rect::from_min_max(
                pos2(window.left() + self.shell.content_left, window.top()),
                window.max,
            )
        })
    }

    pub(crate) fn draw_toast(&mut self, ctx: &egui::Context) {
        if let Some(msg) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::unique(QUEUED_ERROR)))
        {
            self.toasts.error(ctx, msg, None);
        }
        let Some(toast) = self.toasts.current.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        if now > toast.until {
            self.toasts.current = None;
            return;
        }
        let pal = th::pal(ctx);
        let error = toast.kind == ToastKind::Error;
        let age = (now - toast.shown_at) as f32;
        let left = (toast.until - now) as f32;
        let (opacity, dy) = toast_motion(age, left, th::reduce_motion(ctx));
        ctx.request_repaint();
        let look = match toast.kind {
            ToastKind::Success => widgets::ToastLook::Success,
            ToastKind::Info => widgets::ToastLook::Info,
            ToastKind::Error => widgets::ToastLook::Error,
        };
        let (icon, icon_color) = widgets::toast_icon(&pal, look);
        // A newer "Deleted · Undo" is showing in its place.
        if self.toasts.front(ctx) != Some(Front::Message) {
            return;
        }
        let column = self.toast_rect(ctx);
        let mut close = false;
        let area = egui::Area::new(egui::Id::unique("toast"))
            // The bottom centre of the list column, 12 points above the status bar (spec §4.13).
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(toast_anchor(column, ctx.content_rect().bottom()) + egui::vec2(0.0, dy))
            .constrain(false)
            .order(egui::Order::Foreground)
            .interactable(error)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                widgets::toast_frame(&pal).show(ui, |ui| {
                    ui.set_max_width(toast_max_width(column));
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        widgets::toast_leading_icon(ui, icon, icon_color);
                        widgets::toast_text(ui, &toast.msg, toast.detail.as_deref());
                        if error {
                            // Errors stay until read; ✕ closes one sooner.
                            if widgets::ghost_icon_button(ui, Icon::Close, "Close").clicked() {
                                close = true;
                            }
                        }
                    });
                });
            });
        if close {
            self.toasts.current = None;
        } else if error && area.response.contains_pointer() {
            // Kept while the pointer rests on it, so it can be read to the end.
            if let Some(t) = &mut self.toasts.current {
                t.until = t.until.max(now + 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec §4.13: one toast at a time, the newest. An error after a deletion takes the undo
    /// toast's place (so they never overlap); a deletion after a message takes the message's.
    #[test]
    fn one_toast_at_a_time_the_newest() {
        assert_eq!(front(None, None), None);
        assert_eq!(front(Some(1.0), None), Some(Front::Message));
        assert_eq!(front(None, Some(1.0)), Some(Front::Undo));
        assert_eq!(
            front(Some(2.0), Some(1.0)),
            Some(Front::Message),
            "an error after a deletion"
        );
        assert_eq!(
            front(Some(1.0), Some(2.0)),
            Some(Front::Undo),
            "a deletion after a message"
        );
        assert_eq!(front(Some(1.0), Some(1.0)), Some(Front::Undo));
    }

    /// Spec §4.13: toasts sit at the bottom centre of the list column (not the window), 12 points
    /// above the 32-point status bar, and never wider than the column less 12 on each side.
    #[test]
    fn toasts_sit_in_the_list_column() {
        // 900 × 600: sidebar 224, list 336, detail 340.
        let column = Rect::from_min_max(pos2(224.0, 0.0), pos2(560.0, 568.0));
        let at = toast_anchor(column, 600.0);
        assert_eq!(at, pos2(392.0, 600.0 - 32.0 - 12.0));
        assert!(
            at.x < 900.0 / 2.0 + 224.0 / 2.0,
            "left of the content's middle: the detail panel is not under it"
        );
        assert_eq!(toast_max_width(column), 312.0);
        // Narrow 760 × 480 with the rail: list 760 - 52 - 300.
        let narrow = Rect::from_min_max(pos2(52.0, 0.0), pos2(460.0, 448.0));
        assert_eq!(toast_anchor(narrow, 480.0).x, 256.0);
        assert!(toast_max_width(narrow) <= narrow.width() - 24.0);
    }

    #[test]
    fn errors_stay_at_least_six_seconds() {
        assert!(hold_secs(ToastKind::Error, "Oops") >= ERROR_MIN_SECS);
        assert!(hold_secs(ToastKind::Success, "Copied") < ERROR_MIN_SECS);
        let t = Toast::new(
            ToastKind::Error,
            "Couldn't reach the clipboard".into(),
            None,
            100.0,
        );
        assert!(t.until - t.shown_at >= ERROR_MIN_SECS);
    }

    #[test]
    fn longer_text_stays_longer() {
        let short = hold_secs(ToastKind::Success, "Copied");
        let long = hold_secs(
            ToastKind::Success,
            "Copied. To paste for you, allow “ClipCraft” under Accessibility",
        );
        assert_eq!(short, MIN_SECS);
        assert!(long > short + 2.0, "{long}");
        assert!(hold_secs(ToastKind::Info, &"x".repeat(10_000)) <= 8.0);
        assert!(hold_secs(ToastKind::Error, &"x".repeat(200)) > hold_secs(ToastKind::Error, "x"));
    }

    /// Reduce motion (spec §2.4): the toast still fades in and out, at `MOTION_FAST`, but never
    /// rises; with motion it rises 8 points over `MOTION_BASE`.
    #[test]
    fn reduce_motion_keeps_only_the_toast_fades() {
        use th::tok::{MOTION_BASE, MOTION_FAST};
        for age in [0.0, 0.01, 0.05, 0.2, 2.0] {
            assert_eq!(toast_motion(age, 5.0, true).1, 0.0, "age {age}: no rise");
        }
        assert!(toast_motion(0.0, 5.0, true).0 < 0.01);
        let mid = toast_motion(MOTION_FAST / 2.0, 5.0, true).0;
        assert!(mid > 0.3 && mid < 0.7, "{mid}");
        assert_eq!(toast_motion(MOTION_FAST, 5.0, true).0, 1.0);
        let out = toast_motion(3.0, MOTION_FAST / 2.0, true).0;
        assert!(out > 0.3 && out < 0.7, "{out}");
        assert_eq!(toast_motion(0.0, 5.0, false).1, 8.0);
        assert!(toast_motion(MOTION_BASE / 2.0, 5.0, false).1 > 0.0);
        assert_eq!(toast_motion(MOTION_BASE, 5.0, false), (1.0, 0.0));
        assert!(toast_motion(MOTION_FAST, 5.0, false).0 < 1.0);
    }

    #[test]
    fn detail_counts_and_is_dropped_when_empty_or_repeated() {
        let plain = Toast::new(
            ToastKind::Error,
            "Couldn't save the backup.".into(),
            None,
            0.0,
        );
        let with = Toast::new(
            ToastKind::Error,
            "Couldn't save the backup.".into(),
            Some("Permission denied (os error 13), a long reason".into()),
            0.0,
        );
        assert!(with.until > plain.until);
        assert!(
            Toast::new(ToastKind::Error, "A".into(), Some("  ".into()), 0.0)
                .detail
                .is_none()
        );
        assert!(
            Toast::new(ToastKind::Error, "A".into(), Some("A".into()), 0.0)
                .detail
                .is_none()
        );
    }
}
