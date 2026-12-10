//! The window and the tray: its smallest size, hiding it (so focus goes back to the app you were
//! using), keeping ClipCraft running when it is closed, the title bar following the theme, and
//! the tray icon and its menu.

use crate::app::{How, Pick, ShelfApp, Tab};
use crate::platform;
use crate::store;
use crate::sync::LockExt;
use eframe::egui::{self, ViewportCommand};
use std::sync::{Arc, Mutex};

/// The window and the tray: what was last sent to the system, and the tray icon.
pub(crate) struct WindowState {
    /// The tray (menu-bar) icon, while shown.
    pub(crate) tray: Option<crate::tray::Tray>,
    /// The tray icon couldn't be created: the sentence the banner shows.
    pub(crate) tray_error: Option<String>,
    /// Ids of tray menu items chosen since the last frame, pushed by the tray's callback.
    pub(crate) pending_tray: Arc<Mutex<Vec<String>>>,
    /// Quitting was asked for (⌘Q): the close button's "keep running" doesn't apply.
    pub(crate) quitting: bool,
    /// The minimum window size last sent (points), see `min_inner_size`.
    pub(crate) min_size_sent: Option<egui::Vec2>,
    /// The theme fields last handed to egui and the title bar (spec §3.2), with the base egui
    /// resolved where the title bar needs it (`settings_ui::title_bar_key`).
    pub(crate) applied_theme: Option<crate::settings_ui::TitleBarKey>,
    /// The (colour theme, accent) egui's style was last built for (`theme::apply_style`).
    pub(crate) applied_look: Option<(crate::theme::ColorTheme, crate::theme::Accent)>,
    /// The icon blink and the sound for a saved copy (#232).
    pub(crate) feedback: crate::feedback::Reactor,
    /// The notice of a copy that became temporary, and the tray clock (#364).
    pub(crate) temp: crate::temp_notice::State,
    /// Whether the windows were last kept out of screen sharing (`Some(true)`) or shown to it
    /// (`Some(false)`), once the system took it; None until then (#230).
    pub(crate) capture_hidden: Option<bool>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            tray: None,
            tray_error: None,
            pending_tray: Arc::new(Mutex::new(Vec::new())),
            quitting: false,
            min_size_sent: None,
            applied_theme: None,
            applied_look: None,
            feedback: crate::feedback::Reactor::default(),
            temp: crate::temp_notice::State::default(),
            capture_hidden: None,
        }
    }
}

/// The window is being closed while "keep running" is on: is this the first time? Marks it as
/// told, so "ClipCraft is still running" is shown once only.
pub fn first_close(st: &mut store::Settings) -> bool {
    !std::mem::replace(&mut st.close_hint_shown, true)
}

/// Smallest window, in points at "Normal" interface size. Below about 760 points the rail, the
/// list and the detail panel no longer fit (#17); a larger Interface size raises it in step.
pub const MIN_SIZE: [f32; 2] = [760.0, 480.0];

/// Room left around the smallest window, in screen points: the title bar, the menu bar or
/// taskbar, the Dock. winit gives the monitor's whole size, not the part windows may use.
const SCREEN_MARGIN: [f32; 2] = [40.0, 120.0];

/// The smallest window, in egui points, at interface zoom `zoom` on a monitor of
/// `monitor` points (egui points, so already divided by the zoom; `None` while unknown).
/// It grows with the zoom (MIN_SIZE points) but never past the monitor less a margin (#64),
/// and never below the base MIN_SIZE in screen points (the size at "Normal").
pub fn min_inner_size(zoom: f32, monitor: Option<egui::Vec2>) -> egui::Vec2 {
    let want = egui::vec2(MIN_SIZE[0], MIN_SIZE[1]);
    // MIN_SIZE screen points; below "Normal" the plain MIN_SIZE points are already smaller.
    let base = want / zoom.max(1.0);
    let Some(m) = monitor.filter(|m| m.x > 0.0 && m.y > 0.0) else {
        return want;
    };
    let usable = m - egui::vec2(SCREEN_MARGIN[0], SCREEN_MARGIN[1]) / zoom.max(0.1);
    want.min(usable).max(base)
}

/// Reads "WxH" (as in CLIPCRAFT_SIZE=760x480) into a window size.
pub fn parse_size(v: &str) -> Option<[f32; 2]> {
    let (w, h) = v.trim().split_once(['x', 'X'])?;
    let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w >= 200.0 && h >= 200.0 && w <= 8000.0 && h <= 8000.0).then_some([w, h])
}

impl ShelfApp {
    pub(crate) fn hide_window(&mut self, ctx: &egui::Context) {
        // A pop-up that came from a field of this window and is still open when something asks
        // to hide the window (a close request, a hotkey, a copy that hides): the pop-up is
        // dismissed, nothing goes into the field later, and the window hides as it always does.
        // A pick into the field does not get here: it never asks to hide (#382).
        if self.own_field_active() {
            self.forget_own_field();
        }
        // The window itself going away (closed, or Esc), not the pop-up stepping aside.
        if self.popup.open.is_none() {
            self.tours.observe(crate::tours::TourEvent::WindowHidden);
        }
        if self.screenshot.is_some() {
            return;
        }
        // Nothing stays shown for the next time the window opens.
        self.mask_all();
        // A hidden window runs no frames: wake up once it has been hidden long enough to let go
        // of its pictures (#348).
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
            crate::views::EVICT_AFTER_HIDDEN_SECS + 1.0,
        ));
        let hide_dock = self
            .real_store()
            .lock_or_recover()
            .settings
            .hide_dock_in_tray;
        platform::hide(
            ctx,
            self.window.tray.is_some(),
            self.window.tray.is_some() && hide_dock,
        );
    }

    /// Keep the window and the pop-up out of screen sharing and recordings while the setting is
    /// on (#230), and put them back when it goes off. Never in `--screenshot` runs: those render
    /// offscreen and must not depend on it. When the system has no window yet, it asks again on
    /// a later frame.
    pub(crate) fn apply_capture_hiding(&mut self) {
        if self.screenshot.is_some() || !platform::capture_hiding_available() {
            return;
        }
        let want = self
            .real_store()
            .lock_or_recover()
            .settings
            .hide_from_capture;
        if self.window.capture_hidden == Some(want) {
            return;
        }
        // Nothing was ever changed: off needs no call.
        if !want && self.window.capture_hidden.is_none() {
            self.window.capture_hidden = Some(false);
            return;
        }
        if platform::set_hidden_from_capture(want) {
            self.window.capture_hidden = Some(want);
        }
    }

    pub(crate) fn ensure_tray(&mut self) {
        if self.window.tray.is_none() {
            let style = self
                .real_store()
                .lock_or_recover()
                .settings
                .effective_tray_icon_mark(crate::tray::default_mark());
            match crate::tray::Tray::new(style) {
                Ok(t) => {
                    self.window.tray = Some(t);
                    self.window.tray_error = None;
                }
                Err(e) => {
                    eprintln!("tray icon error: {e}");
                    self.window.tray_error = Some(crate::i18n::tf(
                        "The tray icon couldn't be created: {}",
                        &[&e.to_string()],
                    ));
                }
            }
        }
    }

    /// The quiet sign of a copy (#232): the icon blinks (or, with Reduce motion, changes once and
    /// holds) and a short sound plays, each only when its setting is on. A left-out copy gets the
    /// calmer dim and no sound.
    fn copy_feedback(&mut self, ctx: &egui::Context) {
        let (last, blink, sound, reduce) = {
            let s = self.real_store().lock_or_recover();
            (
                s.copy_feedback,
                s.settings.blink_on_copy,
                s.settings.sound_on_copy,
                s.settings.reduce_motion,
            )
        };
        let step = self
            .window
            .feedback
            .step(last, blink, sound, reduce, std::time::Instant::now());
        if step.sound {
            platform::play_copy_sound();
        }
        if let Some(t) = &mut self.window.tray {
            t.set_look(step.look);
        }
        if let Some(after) = step.again_in {
            ctx.request_repaint_after(after);
        }
    }

    /// Create or remove the tray icon to match settings, refresh its menu and act on its clicks.
    /// The menu always lists the real store, also in practice mode, and a click on it leaves
    /// practice mode first (docs/specs/tours.md §4.2, §4.6).
    pub(crate) fn handle_tray(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        let want = self.real_store().lock_or_recover().settings.show_tray;
        if want {
            self.ensure_tray();
        } else if self.window.tray.is_some() {
            self.window.tray = None;
            platform::show(ctx);
        }
        let newer = self.update_available().map(|r| r.version);
        let real = Arc::clone(self.real_store());
        if let Some(t) = &mut self.window.tray {
            t.refresh(&mut real.lock_or_recover(), newer.as_deref());
        }
        self.copy_feedback(ctx);
        self.temporary_signals(ctx);

        let ids: Vec<String> = std::mem::take(&mut *self.window.pending_tray.lock_or_recover());
        if self.practising() && ids.iter().any(|id| crate::tray::parse(id).is_some()) {
            self.leave_practice_keeping_place();
        }
        for id in ids {
            let Some(action) = crate::tray::parse(&id) else {
                continue;
            };
            use crate::tray::Action;
            match action {
                Action::Show | Action::Snippets | Action::Settings | Action::SecretsTab => {
                    self.tab = match action {
                        Action::Snippets => Tab::Snippets,
                        Action::SecretsTab => Tab::Secrets,
                        Action::Settings => Tab::Settings,
                        _ => Tab::History,
                    };
                    self.history.focus_search = true;
                    self.show_full_from(ctx, crate::tours::ShownFrom::Tray);
                }
                // Both open Settings → About, where the answer shows (never a pop-up).
                Action::ShowUpdate | Action::CheckUpdates => {
                    if matches!(action, Action::CheckUpdates) {
                        self.check_for_updates(ctx);
                    }
                    self.tab = Tab::Settings;
                    self.settings.section = crate::settings_ui::Section::About;
                    self.show_full_from(ctx, crate::tours::ShownFrom::Tray);
                }
                Action::IgnoreNext => {
                    let mut s = self.real_store().lock_or_recover();
                    s.ignore_next = !s.ignore_next;
                }
                Action::TogglePause => {
                    let paused = {
                        let mut s = self.real_store().lock_or_recover();
                        s.paused = !s.paused;
                        s.paused
                    };
                    self.tours
                        .observe(crate::tours::TourEvent::SavingToggled(paused));
                }
                Action::Clear => self.request_clear(ctx),
                Action::Quit => {
                    self.before_quit();
                    std::process::exit(0);
                }
                Action::Clip(cid) => self.pick(ctx, Pick::Clip(cid), How::Use),
                Action::Secret(id) => self.pick(ctx, Pick::Secret(id), How::Use),
                Action::Snippet(sid) => self.pick(ctx, Pick::Snippet(sid), How::Use),
            }
        }
    }

    /// Hand the theme to egui and the native title bar when it changes (spec §3.2, §5.2).
    pub(crate) fn follow_theme(&mut self, ctx: &egui::Context) {
        let look = {
            let s = self.real_store().lock_or_recover();
            (s.settings.theme, s.settings.color_theme)
        };
        let x11 = crate::platform::x11_session();
        let (theme, color) = look;
        if self.window.applied_theme.map(|k| (k.theme, k.color)) != Some(look) {
            ctx.set_theme(crate::settings_ui::egui_theme(theme, color));
        }
        // On X11 the System card pins the base egui resolved, so a later change of the system's
        // theme (once egui hears of it) changes the key and the title bar follows (spec §5.2).
        let key =
            crate::settings_ui::title_bar_key(theme, color, x11, ctx.theme() == egui::Theme::Dark);
        if self.window.applied_theme != Some(key) {
            // The native title bar follows the card: System hands it back to the system (so
            // macOS keeps following the system's appearance), the others pin their base.
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(
                crate::settings_ui::title_bar_theme(
                    theme,
                    color,
                    x11,
                    ctx.theme() == egui::Theme::Dark,
                ),
            ));
            self.window.applied_theme = Some(key);
        }
    }

    /// The window's close button while "keep running" is on: stay in the background, like a
    /// menu-bar helper, and say so the first time.
    pub(crate) fn keep_running_when_closed(&mut self, ctx: &egui::Context) {
        // Keep watching in the background when the window is closed, like a menu-bar helper.
        if ctx.input(|i| i.viewport().close_requested())
            && self.real_store().lock_or_recover().settings.close_to_tray
            && !self.window.quitting
            && self.screenshot.is_none()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            let first = self.popup.open.is_none() && {
                let mut s = self.real_store().lock_or_recover();
                let first = first_close(&mut s.settings);
                if first {
                    s.touch();
                }
                first
            };
            if first {
                // Say where ClipCraft went before it goes; "Got it" hides the window.
                self.dialogs.close_hint = true;
            } else if !self.dialogs.close_hint {
                self.hide_window(ctx);
            }
        }
    }
}

impl WindowState {
    /// Send the smallest window size for interface zoom `scale` when it changes (#64).
    pub(crate) fn send_min_size(&mut self, ctx: &egui::Context, scale: f32) {
        // The minimum is given in points, which the zoom makes bigger: "Larger" keeps the
        // same room for the layout instead of squeezing it (sent once the zoom applies),
        // as far as the screen allows (#64). Sent again when the window changes monitor,
        // and when the pop-up (whose own minimum is smaller) hands the window back.
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let min = min_inner_size(scale, monitor);
        if self.min_size_sent != Some(min) {
            self.min_size_sent = Some(min);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Screen points (what the person's display shows) of a minimum given in egui points.
    fn on_screen(zoom: f32, pts: egui::Vec2) -> egui::Vec2 {
        pts * zoom
    }

    #[test]
    fn min_window_grows_with_interface_size_on_a_big_screen() {
        // 1920x1080 at 100%: the monitor is 1920x1080 screen points, divided by the zoom.
        for zoom in [0.8, 1.0, 1.15, 1.3, 1.4] {
            let m = egui::vec2(1920.0, 1080.0) / zoom;
            assert_eq!(
                min_inner_size(zoom, Some(m)),
                egui::vec2(760.0, 480.0),
                "zoom {zoom}"
            );
        }
        // Unknown monitor (first frame): as before #64.
        assert_eq!(min_inner_size(1.3, None), egui::vec2(760.0, 480.0));
        assert_eq!(
            min_inner_size(1.3, Some(egui::Vec2::ZERO)),
            egui::vec2(760.0, 480.0)
        );
    }

    #[test]
    fn min_window_fits_a_small_laptop_at_larger() {
        // 1366x768 at 125% is 1093x614 screen points; "Larger" is zoom 1.3.
        let zoom = 1.3;
        let screen = egui::vec2(1366.0, 768.0) / 1.25;
        let min = on_screen(zoom, min_inner_size(zoom, Some(screen / zoom)));
        // Before: 988x624, taller than the screen.
        assert!(
            min.x <= screen.x - 40.0 + 0.01 && min.y <= screen.y - 120.0 + 0.01,
            "{min:?} on {screen:?}"
        );
        assert!(
            (min.x - 988.0).abs() < 0.01,
            "the width still fits, so it still grows: {min:?}"
        );
        assert!(min.y >= 480.0, "never below the base size: {min:?}");
    }

    #[test]
    fn min_window_never_goes_below_the_base_size() {
        // A tiny 800x500 screen at "Larger": the base 760x480 stays, even if it is tight.
        let zoom = 1.3;
        let min = on_screen(
            zoom,
            min_inner_size(zoom, Some(egui::vec2(800.0, 500.0) / zoom)),
        );
        assert!(
            (min.x - 760.0).abs() < 0.01 && (min.y - 480.0).abs() < 0.01,
            "{min:?}"
        );
        // At "Normal" nothing changes on any screen.
        let min = min_inner_size(1.0, Some(egui::vec2(800.0, 500.0)));
        assert_eq!(min, egui::vec2(760.0, 480.0));
    }

    #[test]
    fn window_size_hook_reads_width_by_height() {
        assert_eq!(parse_size("760x480"), Some([760.0, 480.0]));
        assert_eq!(parse_size(" 900X600 "), Some([900.0, 600.0]));
        assert_eq!(parse_size("760"), None);
        assert_eq!(parse_size("ax480"), None);
        assert_eq!(parse_size("10x10"), None);
    }

    /// #14: closing the window with "keep running" on said nothing. The first close now says
    /// where ClipCraft went, once, and remembers that in the settings.
    #[test]
    fn closing_the_window_explains_once() {
        let mut st = store::Settings::default();
        assert!(st.close_to_tray, "keep running is the default");
        assert!(!st.close_hint_shown);
        assert!(first_close(&mut st), "the first close explains");
        assert!(st.close_hint_shown);
        assert!(!first_close(&mut st), "later closes just hide the window");
        // Remembered across restarts: it is part of the saved settings.
        let back: store::Settings =
            serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert!(back.close_hint_shown);
        // Settings files from before this change read as "not told yet".
        let old: store::Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.close_hint_shown);
    }
}
