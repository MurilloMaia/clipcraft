//! `--screenshot` runs (check pictures): the sample data, the review-only `CLIPCRAFT_*` hooks
//! that choose the screen, the dialog or the state to draw, and taking the picture.
//!
//! Every hook is read through `crate::hooks::var` / `is_set`, which give nothing outside a
//! `--screenshot` run (#129); docs/testing.md lists them.

use crate::app::{ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::platform;
use crate::shortcuts::RecKey;
use crate::store::Store;
use crate::sync::LockExt;
use eframe::egui;
use std::sync::{Arc, Mutex};

/// A `--screenshot` run's progress, and the hooks it keeps applying.
pub(crate) struct CheckRun {
    /// Frames drawn so far (the picture is taken at frame 120).
    pub(crate) frames: u32,
    /// The picture was asked of egui.
    pub(crate) requested: bool,
    /// Check pictures only: CLIPCRAFT_GALLERY=1 draws the components gallery instead of the app.
    pub(crate) gallery: bool,
    /// Check pictures only: CLIPCRAFT_TOAST=success|info|error|undo keeps that toast showing.
    pub(crate) demo_toast: Option<String>,
}

/// The error the CLIPCRAFT_BANNER check pictures show.
const SAMPLE_ERROR: &str = "sample error";

/// The store a check picture draws: sample data, never the person's own, with the hooks that
/// change it applied.
pub(crate) fn check_store() -> Store {
    // Pictures for checks use sample data, never the person's real clipboard
    // (CLIPCRAFT_EMPTY=1: no data at all, for the empty states).
    let mut s = if crate::hooks::is_set("CLIPCRAFT_EMPTY") {
        crate::views::empty_demo_store()
    } else {
        crate::views::demo_store()
    };
    // Review-only hooks for check pictures: theme, accent, effects, density and
    // interface size.
    crate::settings_ui::apply_look_hooks(&mut s.settings, crate::hooks::var);
    if let Some(v) = crate::hooks::var("CLIPCRAFT_SCALE").and_then(|v| v.parse::<f32>().ok()) {
        s.settings.ui_scale = v;
    }
    // History as if history.db couldn't be read, or was saved by a newer ClipCraft: the
    // banner, the toast, Settings → Advanced and "Set the old history aside…" (#137).
    match crate::hooks::var("CLIPCRAFT_HISTORY").as_deref() {
        Some("unreadable") => s
            .unreadable
            .push(("history.db", "file is not a database".into())),
        Some("newer") => {
            s.newer_history = Some(format!(
                "history.db has schema version {}; this build knows up to {}",
                crate::db::MIGRATIONS.len() + 1,
                crate::db::MIGRATIONS.len()
            ));
        }
        _ => {}
    }
    // Saving paused, as the sidebar's Saving row (or ⌥⌘P) would leave it.
    if crate::hooks::is_set("CLIPCRAFT_PAUSED") {
        s.paused = true;
    }
    // A long history, to check that History stays quick (#65).
    if let Some(n) = crate::hooks::var("CLIPCRAFT_DEMO_ITEMS").and_then(|v| v.parse::<usize>().ok())
    {
        crate::views::add_demo_items(&mut s, n.min(100_000));
    }
    s
}

impl ShelfApp {
    /// The hooks that choose the screen and History's filter.
    pub(crate) fn screen_hooks(&mut self) {
        // Lets a check picture open on a given screen.
        self.tab = match crate::hooks::var("CLIPCRAFT_START_TAB").as_deref() {
            Some("snippets") => Tab::Snippets,
            Some("secrets") => Tab::Secrets,
            Some(t) if t.starts_with("settings") => Tab::Settings,
            _ => Tab::History,
        };
        // Check pictures only: the Snippets and Secrets hooks open their screen (spec §8.2).
        if let Some(tab) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::snippets_ui::hook_tab(crate::hooks::var))
        {
            self.tab = tab;
        }
        // Check pictures only: CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets opens
        // History on that filter.
        if let Some(f) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_FILTER"))
            .as_deref()
            .and_then(Filter::from_name)
        {
            self.history.filter = f;
        }
    }

    /// The hooks that set a state: recording a shortcut, the pop-up, the app picker, a search,
    /// a banner, pasting blocked, and the Settings section.
    pub(crate) fn state_hooks(&mut self, ctx: &egui::Context) {
        if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
            self.recorder.key = Some(RecKey::Action(HotAction::Secrets));
            self.recorder.alive = true;
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_POPUP") {
            self.open_popup(ctx, crate::popup::PopupTab::History);
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_PICKER") {
            self.settings.open_app_picker();
        }
        // Check pictures only: CLIPCRAFT_SEARCH=text types it into History's search field (for
        // `01-08`); CLIPCRAFT_BANNER=shortcuts|tray shows the "global shortcuts unavailable" or
        // "tray icon couldn't be created" banner.
        if self.screenshot.is_some() {
            if let Some(q) = crate::hooks::var("CLIPCRAFT_SEARCH") {
                self.history.search = q;
            }
            match crate::hooks::var("CLIPCRAFT_BANNER").as_deref() {
                Some("shortcuts") => {
                    self.hotkeys.error = Some(crate::i18n::tf(
                        "Global shortcuts are unavailable here: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                Some("tray") => {
                    self.window.tray_error = Some(crate::i18n::tf(
                        "The tray icon couldn't be created: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                _ => {}
            }
        }
        // Check pictures only: pasting blocked by macOS, as after choosing an item without the
        // Accessibility permission (the History banner, Settings → General and About).
        if self.screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_PASTE_BLOCKED") {
            platform::force_paste_blocked();
            self.clipboard.paste_blocked = true;
        }
        self.settings.section = crate::settings_ui::Section::from_name(
            crate::hooks::var("CLIPCRAFT_START_TAB")
                .as_deref()
                .and_then(|t| t.strip_prefix("settings:"))
                .unwrap_or(""),
        );
    }

    /// The hooks that choose the selected item (`s` is the store, locked by the caller).
    pub(crate) fn select_hooks(&mut self, s: &Store) {
        // For check pictures: start on the first item shown as code.
        if self.screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_SELECT_CODE") {
            if let Some(c) = s.clips.iter().find(|c| c.lang.is_some()) {
                self.history.selected = Some(c.id);
            }
            if let Some(sn) = s
                .folders
                .iter()
                .flat_map(|f| f.snippets.iter())
                .find(|sn| sn.lang.is_some())
            {
                self.snippets.sel_snippet = Some(sn.id);
            }
        }
        // Or on the first item of a kind: CLIPCRAFT_SELECT=text, image, temp, secret, color or link
        // (check pictures only: read with --self.screenshot alone).
        let kind = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_SELECT"))
            .unwrap_or_default();
        let found = s.clips.iter().find(|c| match kind.as_str() {
            "text" => c.text().is_some() && c.sensitive.is_none() && c.lang.is_none(),
            "image" => c.is_image(),
            "temp" => c.expires_at.is_some(),
            "secret" => c.secret_id().is_some(),
            "color" => {
                c.sensitive.is_none()
                    && c.text()
                        .is_some_and(|t| crate::detail::color_code(t).is_some())
            }
            "link" => c.sensitive.is_none() && c.text().is_some_and(crate::detail::is_link),
            _ => false,
        });
        if let Some(c) = found {
            self.history.selected = Some(c.id);
        }
    }

    /// The hooks that open a dialog, a welcome page, a pop-over or an update-check state.
    pub(crate) fn dialog_hooks(&mut self, ctx: &egui::Context) {
        // Check pictures only: CLIPCRAFT_OPEN_DIALOG=clear|reset|secret opens "Clear history",
        // "Restore factory settings" or "Save to Secrets" (for the selected item when it is text).
        if self.screenshot.is_some() {
            match crate::hooks::var("CLIPCRAFT_OPEN_DIALOG").as_deref() {
                Some("clear") => {
                    self.tab = Tab::History;
                    self.dialogs.confirm_clear = true;
                }
                Some("reset") => {
                    self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Settings,
                        confirm: String::new(),
                    });
                }
                // Slate P6: the settings and welcome dialogs.
                Some(d @ ("lower" | "old-items")) => {
                    self.tab = Tab::Settings;
                    self.open_lowering_demo(ctx, d == "old-items");
                }
                Some("still-running") => self.dialogs.close_hint = true,
                // With CLIPCRAFT_HISTORY=unreadable|newer, which offers it.
                Some("set-aside") => self.ask_set_history_aside(),
                Some("reset-everything") => {
                    self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Everything,
                        confirm: String::new(),
                    });
                }
                Some("secret") => match self.history.selected {
                    Some(id)
                        if self
                            .store
                            .lock_or_recover()
                            .clips
                            .iter()
                            .any(|c| c.id == id && c.text().is_some()) =>
                    {
                        self.save_clip_to_secrets(id);
                    }
                    _ => self.secrets.open_dialog(None, "", ""),
                },
                _ => {}
            }
            // Slate P6: CLIPCRAFT_WELCOME_PAGE=1|2|3 and CLIPCRAFT_OPEN_POPOVER=type-shortcut.
            crate::onboarding::apply_welcome_hooks(self, ctx, crate::hooks::var);
            // Check pictures only: CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking shows
            // that update-check state, with no network (#74).
            if let Some(st) = crate::hooks::var("CLIPCRAFT_UPDATE")
                .as_deref()
                .and_then(crate::update::demo_state)
            {
                self.updates = Arc::new(Mutex::new(st));
            }
        }
    }

    /// Check pictures only (CLIPCRAFT_TOAST): keep a success, info or error toast, or the
    /// "Deleted · Undo" toast of a real deletion of a sample item, on screen until the picture.
    pub(crate) fn demo_toasts(&mut self, ctx: &egui::Context) {
        let Some(which) = self.shot.demo_toast.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        for kind in which.split(',') {
            match kind {
                "undo" if self.toasts.undo.is_none() && self.shot.frames > 2 => {
                    let id = self
                        .store
                        .lock_or_recover()
                        .clips
                        .iter()
                        .find(|c| !c.pinned)
                        .map(|c| c.id);
                    if let Some(id) = id {
                        self.delete_clip(ctx, id);
                    }
                    self.shot.demo_toast = Some(which.replace("undo", "undone"));
                }
                "undone" => {
                    if let Some(u) = &mut self.toasts.undo {
                        u.until = now + 3600.0;
                    }
                }
                "success" | "info" | "error" if self.toasts.current.is_none() => {
                    match kind {
                        "success" => self.toasts.success(ctx, crate::i18n::t("Copied")),
                        "info" => {
                            self.toasts
                                .info(ctx, crate::i18n::t("Paused: new copies aren't saved"));
                        }
                        _ => self.toasts.error(
                            ctx,
                            crate::i18n::t("Couldn't reach the clipboard"),
                            Some("The operation couldn't be completed (os error 35)".into()),
                        ),
                    }
                    if let Some(t) = &mut self.toasts.current {
                        t.until = now + 3600.0;
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn tab_hook(&mut self, ctx: &egui::Context) {
        // Check pictures only: CLIPCRAFT_TAB=n presses Tab n times (from frame 60, every other
        // frame), to show the keyboard focus ring (#41); CLIPCRAFT_TAB=-n presses Shift+Tab n
        // times (from the search field that has the focus at start, back into the sidebar).
        if self.screenshot.is_some() && self.shot.frames >= 60 && self.shot.frames.is_multiple_of(2)
        {
            let presses = crate::hooks::var("CLIPCRAFT_TAB")
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if (self.shot.frames - 60) / 2 < presses.unsigned_abs() {
                let dir = if presses < 0 {
                    egui::FocusDirection::Previous
                } else {
                    egui::FocusDirection::Next
                };
                ctx.memory_mut(|m| m.move_focus(dir));
            }
        }
    }

    /// Count frames, and take the picture once the window has settled (frame 120); the process
    /// exits once it is written.
    pub(crate) fn take_picture(&mut self, ctx: &egui::Context) {
        if let Some(path) = self.screenshot.clone() {
            self.shot.frames += 1;
            ctx.request_repaint();
            if self.shot.frames >= 120 && !self.shot.requested {
                self.shot.requested = true;
                ctx.request_screenshot(move |img: Arc<egui::ColorImage>| {
                    let [w, h] = img.size;
                    let mut bytes = Vec::with_capacity(w * h * 4);
                    for p in &img.pixels {
                        bytes.extend_from_slice(&p.to_srgba_unmultiplied());
                    }
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                        Some(buf) => match buf.save(&path) {
                            Ok(()) => {
                                println!("saved screenshot to {}", path.display());
                                std::process::exit(0);
                            }
                            Err(e) => {
                                eprintln!("could not save screenshot: {e}");
                                std::process::exit(1);
                            }
                        },
                        None => std::process::exit(1),
                    }
                });
            }
        }
    }
}
