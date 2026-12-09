//! The splash screen (#294, spec: docs/specs/splash/README.md, direction A "Quiet"): a small
//! borderless window with the app icon, "ClipCraft" and the version, shown when ClipCraft is
//! opened by hand and starts slowly.
//!
//! What decides it is [`plan`], a pure function of the time since the process started
//! (`startup::elapsed_ms`) and a few facts, so the rules are tested without a window:
//!
//! * never shown at login or with `--hidden`, when the window starts hidden in the menu bar /
//!   tray, in a `--screenshot` run, for the relaunch after an in-app update, or when Settings →
//!   General has it off ([`Eligibility`]);
//! * a start that is ready before [`DELAY_MS`] (300 ms) shows nothing; a slower one shows the
//!   splash, which then stays at least [`MIN_ON_MS`] (so it cannot flash for a few frames) and
//!   at most [`MAX_ON_MS`], and goes away at once on a click or Esc.
//!
//! "Ready" is the first frame of the main window: `ShelfApp::new` (fonts, the store, tray,
//! hotkeys) runs inside eframe's creation callback, before any frame can be painted, so no
//! window of ours can be on screen earlier than that (see docs/specs/splash/README.md §9, and
//! the measurements in the pull request for #294). The splash is a second native window of
//! its own (an immediate viewport, like the paste-queue indicator in `queue.rs`), created
//! inactive and out of the task bar, so it never takes the keyboard from the app in front.
//! Its one fade (140 ms in, 90 ms out) is painted opacity and is left out with Reduce motion.

use crate::theme::{self as th, Step as Type, Weight, tok};
use eframe::egui;

/// A start that is ready sooner than this never shows the splash (spec §7).
pub const DELAY_MS: u64 = 300;
/// Once shown, it stays at least this long, unless dismissed.
pub const MIN_ON_MS: u64 = 400;
/// It never stays longer than this.
pub const MAX_ON_MS: u64 = 1500;
/// The fade in and the fade out (`tok::MOTION_BASE`, `tok::MOTION_FAST`).
pub const FADE_IN_MS: u64 = 140;
pub const FADE_OUT_MS: u64 = 90;

/// The native window and the card in it, in points (spec §2): the card is 360 × 216, with room
/// round it for the painted shadow. Where the window cannot be transparent it is the card alone.
const CARD: egui::Vec2 = egui::vec2(360.0, 216.0);
const WINDOW: egui::Vec2 = egui::vec2(408.0, 264.0);
/// The card's top-left corner in the transparent window.
const CARD_AT: egui::Vec2 = egui::vec2(24.0, 16.0);

/// Linux has no splash transparency: without a compositing manager the margin would be black,
/// and Wayland compositors differ. There the window is the opaque card, square, with no shadow.
const TRANSPARENT: bool = !cfg!(target_os = "linux");

/// Everything about how ClipCraft was started that can rule the splash out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Eligibility {
    /// The window starts hidden: `--hidden` (login items pass it) or "Start hidden in the tray".
    pub hidden_start: bool,
    /// A `--screenshot` run.
    pub screenshot: bool,
    /// ClipCraft was relaunched by its own update (`startup::take_update_relaunch`).
    pub after_update: bool,
    /// Settings → General → "Show a splash screen when opening ClipCraft".
    pub setting_on: bool,
}

impl Eligibility {
    pub fn allowed(self) -> bool {
        self.setting_on && !self.hidden_start && !self.screenshot && !self.after_update
    }
}

/// What to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Not on screen (yet, or ever).
    Hidden,
    /// On screen, or to be put on screen now.
    Show,
    /// Take it away.
    Close,
}

/// The decision, from the times in ms since the process started: `now`, when startup became
/// `ready` (None: not yet), when the splash `shown_at` (None: not yet), and whether the person
/// `dismissed` it (click, Esc, the window's close request).
pub fn plan(
    eligible: Eligibility,
    now: u64,
    ready: Option<u64>,
    shown_at: Option<u64>,
    dismissed: bool,
) -> Plan {
    if !eligible.allowed() {
        return Plan::Hidden;
    }
    let Some(since) = shown_at else {
        // Ready in time: never shown. Otherwise from DELAY_MS on, or at once if the start
        // only just became ready and was already late.
        return match ready {
            Some(r) if r < DELAY_MS => Plan::Hidden,
            _ if now >= DELAY_MS => Plan::Show,
            _ => Plan::Hidden,
        };
    };
    let on = now.saturating_sub(since);
    let done = ready.is_some() && on >= MIN_ON_MS;
    if dismissed || on >= MAX_ON_MS || done {
        Plan::Close
    } else {
        Plan::Show
    }
}

/// The opacity of the whole window: 0 → 1 over `FADE_IN_MS` (ease-out cubic), and with
/// `closing` (ms since it started to close, and the opacity it had then) down over `FADE_OUT_MS`.
/// Reduce motion: no fade, so 1 until it goes.
pub fn opacity(on: u64, closing: Option<(u64, f32)>, reduce_motion: bool) -> f32 {
    if reduce_motion {
        return if closing.is_some() { 0.0 } else { 1.0 };
    }
    match closing {
        Some((t, from)) => {
            let k = (t as f32 / FADE_OUT_MS as f32).clamp(0.0, 1.0);
            from * (1.0 - k)
        }
        None => th::ease_out((on as f32 / FADE_IN_MS as f32).clamp(0.0, 1.0)),
    }
}

/// When to look again, in ms from now, while it is on screen: every frame during the fades,
/// otherwise at the next time something changes.
pub fn wake_in(on: u64, closing: bool, ready: bool) -> u64 {
    if closing || on < FADE_IN_MS {
        return 16;
    }
    let end = if ready { MIN_ON_MS } else { MAX_ON_MS };
    end.saturating_sub(on).max(1)
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Not decided yet.
    Waiting,
    /// On screen since this time.
    Open { since: u64 },
    /// Fading out since this time, from this opacity.
    Closing { since: u64, from: f32 },
    /// Over, or never to be.
    Done,
}

/// The splash's state in `ShelfApp`.
#[derive(Clone, Copy, Debug)]
pub struct Splash {
    eligible: Eligibility,
    phase: Phase,
    ready: Option<u64>,
}

impl Default for Splash {
    /// Never shown (the state of a `--screenshot` run and of the tests).
    fn default() -> Self {
        Self {
            eligible: Eligibility::default(),
            phase: Phase::Done,
            ready: None,
        }
    }
}

impl Splash {
    pub fn new(eligible: Eligibility) -> Self {
        Self {
            eligible,
            phase: if eligible.allowed() {
                Phase::Waiting
            } else {
                Phase::Done
            },
            ready: None,
        }
    }

    /// Is the window on screen (even while it fades out)? `ShelfApp::clear_color` is
    /// transparent then, for the splash's transparent window.
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Open { .. } | Phase::Closing { .. })
    }

    /// Called once per frame of the main window, from `ui`.
    pub fn frame(&mut self, ctx: &egui::Context) {
        let now = crate::startup::elapsed_ms();
        // The main window's first frame is the moment startup is ready.
        let ready = *self.ready.get_or_insert(now);
        let reduce = th::reduce_motion(ctx);
        match self.phase {
            Phase::Done => {}
            Phase::Waiting => match plan(self.eligible, now, Some(ready), None, false) {
                Plan::Show => self.phase = Phase::Open { since: now },
                _ => self.phase = Phase::Done,
            },
            Phase::Open { .. } | Phase::Closing { .. } => {}
        }
        let (on, closing) = match self.phase {
            Phase::Open { since } => (now.saturating_sub(since), None),
            Phase::Closing { since, from } => (u64::MAX, Some((now.saturating_sub(since), from))),
            _ => return,
        };
        let alpha = opacity(on, closing, reduce);
        let dismissed = show_window(ctx, alpha);
        match self.phase {
            Phase::Open { since } => {
                let p = plan(self.eligible, now, Some(ready), Some(since), dismissed);
                if p == Plan::Close {
                    self.phase = if reduce {
                        Phase::Done
                    } else {
                        Phase::Closing {
                            since: now,
                            from: alpha,
                        }
                    };
                    ctx.request_repaint();
                } else {
                    let ms = wake_in(on, false, true);
                    ctx.request_repaint_after(std::time::Duration::from_millis(ms));
                }
            }
            Phase::Closing { since, .. } => {
                if now.saturating_sub(since) >= FADE_OUT_MS {
                    self.phase = Phase::Done;
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
            }
            _ => {}
        }
    }
}

/// The window itself. Returns true when the person asked to close it.
fn show_window(ctx: &egui::Context, alpha: f32) -> bool {
    let (size, _) = layout(TRANSPARENT);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(crate::i18n::t("ClipCraft is starting"))
        .with_inner_size(size)
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(TRANSPARENT)
        .with_has_shadow(false)
        .with_taskbar(false)
        .with_active(false)
        .with_window_type(egui::X11WindowType::Splash)
        .with_icon(std::sync::Arc::new(crate::views::window_icon()));
    // Over the middle of the main window, so on the screen it opens on.
    if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
        let (_, card) = layout(TRANSPARENT);
        builder = builder.with_position(r.center() - card.center().to_vec2());
    }
    let mut dismissed = false;
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("clipcraft-splash"),
        builder,
        |ui, _class| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new())
                .show(ui, |ui| {
                    paint(ui, TRANSPARENT, alpha);
                });
            dismissed = ui.ctx().input(asked_to_close);
        },
    );
    dismissed
}

/// A click anywhere on the splash (card or shadow margin), Esc while it has the keyboard (it
/// never asks for it; no global key hook is installed), or the window's own close request.
fn asked_to_close(i: &egui::InputState) -> bool {
    i.viewport().close_requested()
        || i.pointer.any_pressed()
        || crate::keymap::pressed_in(i, "dialog.cancel")
}

/// The window's size and the card's rectangle in it.
fn layout(transparent: bool) -> (egui::Vec2, egui::Rect) {
    if transparent {
        (WINDOW, egui::Rect::from_min_size(CARD_AT.to_pos2(), CARD))
    } else {
        (CARD, egui::Rect::from_min_size(egui::Pos2::ZERO, CARD))
    }
}

/// Paint the splash into `ui`, whose rectangle starts at the window's corner (spec §2 to §5):
/// the shadow, the card, the icon at 72 pt, "ClipCraft" and "Version x.y.z". No widget, and one
/// accessibility node that says "ClipCraft is starting" politely, once.
pub fn paint(ui: &mut egui::Ui, transparent: bool, alpha: f32) {
    let ctx = ui.ctx().clone();
    let pal = th::pal(&ctx);
    let (size, card_local) = layout(transparent);
    let origin = ui.max_rect().min;
    let card = card_local.translate(origin.to_vec2());
    ui.set_opacity(alpha);
    let high_contrast = pal.theme == th::ColorTheme::HighContrast;
    let radius = if transparent {
        egui::CornerRadius::same(tok::R_DIALOG)
    } else {
        egui::CornerRadius::ZERO
    };
    let p = ui.painter().clone();
    if transparent {
        // Transparent in High contrast, which is why its edge is the strong one.
        p.add(th::shadow(&pal, tok::ELEV_POPOVER).as_shape(card, radius));
    }
    let edge = if high_contrast {
        pal.border_control
    } else {
        pal.border_subtle
    };
    p.rect(
        card,
        radius,
        pal.raised,
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    // Icon 72 pt at (144, 41) of the card; name and version are line boxes at y 129 and 159.
    let icon = egui::Rect::from_min_size(
        card.min + egui::vec2((CARD.x - 72.0) / 2.0, 41.0),
        egui::vec2(72.0, 72.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(icon), |ui| {
        crate::app_icon::badge(ui, 72.0);
    });
    let x = card.center().x;
    p.text(
        egui::pos2(x, card.min.y + 131.0),
        egui::Align2::CENTER_TOP,
        "ClipCraft",
        th::font_at(&ctx, Type::Title, Weight::SemiBold),
        pal.text_primary,
    );
    let version = crate::i18n::tf("Version {}", &[&env!("CARGO_PKG_VERSION")]);
    p.text(
        egui::pos2(x, card.min.y + 159.0),
        egui::Align2::CENTER_TOP,
        version,
        th::font_at(&ctx, Type::Label, Weight::Regular),
        pal.text_secondary,
    );
    let node = ui.interact(
        egui::Rect::from_min_size(origin, size),
        egui::Id::unique("clipcraft-splash-card"),
        egui::Sense::hover(),
    );
    let said = crate::i18n::t("ClipCraft is starting").to_string();
    ctx.accesskit_node_builder(node.id, |n| {
        n.set_role(egui::accesskit::Role::Label);
        n.set_label(said);
        n.set_live(egui::accesskit::Live::Polite);
    });
}

/// Check pictures only (`CLIPCRAFT_SPLASH=1`): the splash window's content drawn in the middle of
/// the main window, as the person sees it over the app. `CLIPCRAFT_SPLASH=opaque` draws the
/// square card Linux gets.
pub fn hook(ctx: &egui::Context) {
    let Some(v) = crate::hooks::var("CLIPCRAFT_SPLASH") else {
        return;
    };
    let transparent = v != "opaque";
    let (size, _) = layout(transparent);
    egui::Area::new(egui::Id::unique("clipcraft-splash-hook"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                paint(ui, transparent, 1.0);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_hand() -> Eligibility {
        Eligibility {
            setting_on: true,
            ..Eligibility::default()
        }
    }

    #[test]
    fn it_is_never_shown_where_it_would_be_noise() {
        assert!(by_hand().allowed());
        for off in [
            Eligibility {
                hidden_start: true,
                ..by_hand()
            },
            Eligibility {
                screenshot: true,
                ..by_hand()
            },
            Eligibility {
                after_update: true,
                ..by_hand()
            },
            Eligibility {
                setting_on: false,
                ..by_hand()
            },
        ] {
            assert!(!off.allowed());
            // However late the start is, it stays hidden.
            assert_eq!(plan(off, 5000, Some(5000), None, false), Plan::Hidden);
            assert_eq!(plan(off, 5000, None, None, false), Plan::Hidden);
        }
    }

    #[test]
    fn a_fast_start_never_shows_it_and_a_slow_one_does() {
        let e = by_hand();
        // Ready before the delay: nothing, whatever the clock says afterwards.
        assert_eq!(plan(e, 120, Some(120), None, false), Plan::Hidden);
        assert_eq!(plan(e, 2000, Some(DELAY_MS - 1), None, false), Plan::Hidden);
        // Not ready yet: wait for the delay, then show.
        assert_eq!(plan(e, DELAY_MS - 1, None, None, false), Plan::Hidden);
        assert_eq!(plan(e, DELAY_MS, None, None, false), Plan::Show);
        // Ready, but late: shown.
        assert_eq!(plan(e, 340, Some(340), None, false), Plan::Show);
    }

    #[test]
    fn once_shown_it_stays_a_minimum_and_goes_by_the_maximum() {
        let e = by_hand();
        let at = 340;
        // Ready: not closed before the minimum, closed after it.
        assert_eq!(
            plan(e, at + MIN_ON_MS - 1, Some(at), Some(at), false),
            Plan::Show
        );
        assert_eq!(
            plan(e, at + MIN_ON_MS, Some(at), Some(at), false),
            Plan::Close
        );
        // Not ready: stays until the maximum, then goes anyway.
        assert_eq!(
            plan(e, at + MAX_ON_MS - 1, None, Some(at), false),
            Plan::Show
        );
        assert_eq!(plan(e, at + MAX_ON_MS, None, Some(at), false), Plan::Close);
        const { assert!(MIN_ON_MS < MAX_ON_MS && DELAY_MS < MAX_ON_MS) };
    }

    /// A click or Esc closes it at once, even inside the minimum time.
    #[test]
    fn a_click_or_escape_closes_it_at_once() {
        let e = by_hand();
        assert_eq!(plan(e, 350, Some(340), Some(340), true), Plan::Close);
        assert_eq!(plan(e, 350, None, Some(340), true), Plan::Close);
    }

    #[test]
    fn the_fade_follows_the_spec_and_reduce_motion_has_none() {
        // In: from nothing to full over FADE_IN_MS, never going back down.
        assert_eq!(opacity(0, None, false), 0.0);
        assert_eq!(opacity(FADE_IN_MS, None, false), 1.0);
        assert_eq!(opacity(10_000, None, false), 1.0);
        let mut last = 0.0;
        for t in (0..=FADE_IN_MS).step_by(10) {
            let a = opacity(t, None, false);
            assert!(a >= last);
            last = a;
        }
        // Out: from where it was down to nothing over FADE_OUT_MS.
        assert_eq!(opacity(0, Some((0, 0.6)), false), 0.6);
        assert_eq!(opacity(0, Some((FADE_OUT_MS, 0.6)), false), 0.0);
        assert!(opacity(0, Some((FADE_OUT_MS / 2, 1.0)), false) < 1.0);
        // Reduce motion: shown at full opacity at once, gone at once.
        assert_eq!(opacity(0, None, true), 1.0);
        assert_eq!(opacity(0, Some((0, 1.0)), true), 0.0);
        // The two fades are the design tokens' durations.
        assert_eq!(FADE_IN_MS as f32 / 1000.0, tok::MOTION_BASE);
        assert_eq!(FADE_OUT_MS as f32 / 1000.0, tok::MOTION_FAST);
    }

    /// While nothing moves it asks for no repaint until the time something changes.
    #[test]
    fn it_wakes_only_for_fades_and_its_timers() {
        assert_eq!(wake_in(0, false, true), 16);
        assert_eq!(wake_in(50, true, true), 16);
        assert_eq!(wake_in(FADE_IN_MS, false, true), MIN_ON_MS - FADE_IN_MS);
        assert_eq!(wake_in(FADE_IN_MS, false, false), MAX_ON_MS - FADE_IN_MS);
        assert_eq!(wake_in(MAX_ON_MS + 5, false, false), 1);
    }

    #[test]
    fn the_card_sits_inside_its_window() {
        let (size, card) = layout(true);
        assert!(card.max.x < size.x && card.max.y < size.y);
        let (size, card) = layout(false);
        assert_eq!(card.size(), size);
    }

    /// What the splash's window reads from its input: Esc and a click close it, other keys and a
    /// quiet frame do not.
    #[test]
    fn escape_and_a_click_ask_to_close_and_nothing_else_does() {
        let ctx = crate::theme::a11y_check::context();
        let asked = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut asked = false;
            let mut out = ctx.run_ui(input, |ui| asked = ui.ctx().input(asked_to_close));
            out.textures_delta.clear();
            asked
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(!asked(vec![]));
        assert!(!asked(vec![key(egui::Key::A)]));
        assert!(asked(vec![key(egui::Key::Escape)]));
        assert!(asked(vec![egui::Event::PointerButton {
            pos: egui::pos2(50.0, 50.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]));
    }

    /// Both forms paint, in every theme, with one accessible node that says it politely.
    #[test]
    fn it_paints_in_every_colour_theme_and_in_both_forms() {
        use crate::theme::a11y_check::{frame, input, named};
        use th::ColorTheme as C;
        for theme in [
            C::Default,
            C::Midnight,
            C::Sepia,
            C::Forest,
            C::HighContrast,
        ] {
            for transparent in [true, false] {
                let ctx = crate::theme::a11y_check::context();
                th::set_prefs(
                    &ctx,
                    th::Prefs {
                        color: theme,
                        ..th::Prefs::default()
                    },
                );
                let (nodes, _) = frame(&ctx, input(vec![]), |ui| paint(ui, transparent, 1.0));
                let said = crate::i18n::t("ClipCraft is starting");
                // One node says it, so it is read once; the icon and texts add none.
                assert_eq!(named(&nodes, said).role, egui::accesskit::Role::Label);
                let n = nodes.iter().filter(|n| n.label.as_deref() == Some(said));
                assert_eq!(n.count(), 1);
            }
        }
    }

    #[test]
    fn the_default_state_is_never_shown() {
        let s = Splash::default();
        assert!(!s.is_open());
        assert!(!Splash::new(Eligibility::default()).is_open());
    }
}
