//! First-launch welcome (a three-page sheet: language and shortcut, the paste permission on a
//! Mac, privacy and bringing settings / snippets over from Clipy), "ClipCraft is still running",
//! and "Restore factory settings" with three levels and an optional backup first.

use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{self, Language, t, tf};
use crate::importer::{self, ClipyPrefs};
use crate::shortcuts::RecKey;
use crate::store::{self, SensitiveAction, Settings};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::views::Dialogs;
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, RichText};

/// The pages of the welcome sheet (spec §6.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WelcomePage {
    /// Language and the shortcut.
    Start,
    /// The paste permission (macOS only).
    Paste,
    /// Privacy, the update check, and Clipy.
    Privacy,
}

impl WelcomePage {
    /// The pages shown on this system: macOS asks for the paste permission, Windows and Linux
    /// need none, so their welcome has two pages.
    pub fn all(mac: bool) -> Vec<WelcomePage> {
        if mac {
            vec![WelcomePage::Start, WelcomePage::Paste, WelcomePage::Privacy]
        } else {
            vec![WelcomePage::Start, WelcomePage::Privacy]
        }
    }
}

/// What Enter does on a page: go to the next one, or (on the last) start ClipCraft. It never
/// brings Clipy's settings over by itself: only the tick box does (#9).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WelcomeStep {
    Next,
    Finish,
}

pub struct Welcome {
    /// Clipy's settings, when its settings file was found (macOS only).
    clipy: Option<ClipyPrefs>,
    /// The shortcut box is showing (after "Change", or when there is no shortcut yet).
    changing_shortcut: bool,
    /// Off until the person ticks it: Enter starts ClipCraft, and must not quietly bring
    /// over Clipy's settings (such as a 20-character title length).
    import_settings: bool,
    /// The result of the last snippets import: Ok(summary) or Err(what went wrong).
    message: Option<Result<String, importer::ImportError>>,
    /// Which page shows (UI state only, never stored). "Show the welcome again" opens page 1.
    page: usize,
    /// The last page offers the welcome tour ("Show me around", tours spec §3.2), whose last
    /// step points at the Help hub's button. On; the tests turn it off to check the sheet
    /// without it.
    pub(crate) offer_tour: bool,
}

impl Welcome {
    fn new(clipy: Option<ClipyPrefs>) -> Self {
        Welcome {
            clipy,
            changing_shortcut: false,
            import_settings: false,
            message: None,
            page: 0,
            offer_tour: true,
        }
    }

    /// Clipy's settings to offer: only on a Mac, and only when its settings file was found.
    fn clipy_to_offer(&self, mac: bool) -> Option<&ClipyPrefs> {
        self.clipy.as_ref().filter(|_| mac)
    }

    /// Apply Clipy's settings if the person asked for them. Returns whether it did.
    fn apply_choice(&self, st: &mut Settings) -> bool {
        match &self.clipy {
            Some(c) if self.import_settings => {
                c.apply(st);
                true
            }
            _ => false,
        }
    }

    /// The page showing.
    pub fn page(&self, mac: bool) -> WelcomePage {
        let pages = WelcomePage::all(mac);
        pages[self.page.min(pages.len() - 1)]
    }

    /// What Next / Enter does here.
    pub fn step(&self, mac: bool) -> WelcomeStep {
        if self.page + 1 >= WelcomePage::all(mac).len() {
            WelcomeStep::Finish
        } else {
            WelcomeStep::Next
        }
    }

    fn next(&mut self, mac: bool) {
        self.page = (self.page + 1).min(WelcomePage::all(mac).len() - 1);
    }

    fn back(&mut self) {
        self.page = self.page.saturating_sub(1);
    }

    /// Open on a page by its number as the check pictures name it (1, 2, 3; on Windows and Linux,
    /// 2 is the last page).
    pub(crate) fn go_to(&mut self, n: usize, mac: bool) {
        self.page = n.saturating_sub(1).min(WelcomePage::all(mac).len() - 1);
    }
}

/// Check pictures only: `CLIPCRAFT_WELCOME_PAGE=1|2|3` (with `CLIPCRAFT_OPEN_WELCOME`) opens the
/// welcome on that page, and `CLIPCRAFT_OPEN_POPOVER=type-shortcut` opens "Type the shortcut" on
/// the "Open ClipCraft" recorder.
pub(crate) fn apply_welcome_hooks(
    app: &mut ShelfApp,
    ctx: &egui::Context,
    var: impl Fn(&str) -> Option<String>,
) {
    if let (Some(w), Some(n)) = (
        app.dialogs.welcome.as_mut(),
        var("CLIPCRAFT_WELCOME_PAGE").and_then(|v| v.trim().parse::<usize>().ok()),
    ) {
        w.go_to(n, cfg!(target_os = "macos"));
    }
    let popover = var("CLIPCRAFT_OPEN_POPOVER");
    if popover.as_deref().map(str::trim) == Some("type-shortcut") {
        ctx.data_mut(|d| d.insert_temp(crate::shortcuts::type_shortcut_hook_id(), true));
    }
    // `language` opens the language drop-down's menu; `language:ger` also types "ger" in it.
    if let Some(rest) = popover
        .as_deref()
        .and_then(|v| v.trim().strip_prefix("language"))
    {
        let query = rest.strip_prefix(':').unwrap_or("").to_string();
        ctx.data_mut(|d| d.insert_temp(crate::settings_ui::language_hook_id(), query));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResetLevel {
    /// Only the settings; history, snippets and secrets stay.
    Settings,
    /// Settings and the history.
    SettingsAndHistory,
    /// Everything, like a fresh install.
    Everything,
}

pub struct ResetDialog {
    pub level: ResetLevel,
    pub confirm: String,
}

/// Typing the word is asked only for the level that deletes your own things.
fn reset_allowed(level: ResetLevel, typed: &str) -> bool {
    level != ResetLevel::Everything || typed.trim().eq_ignore_ascii_case(t("RESET"))
}

fn body(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

fn small(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// The height of the page dots' row.
const DOTS_H: f32 = w::DOTS_H;

/// The page dots, read as "Page 2 of 3".
fn page_dots(ui: &mut egui::Ui, n: usize, current: usize) -> egui::Response {
    w::page_dots(ui, n, current, &tf("Page {} of {}", &[&(current + 1), &n]))
}

/// What the welcome's footer drew.
struct WelcomeFooter {
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the tests check it never touches a button")
    )]
    dots: egui::Response,
    skip: egui::Response,
    back: Option<egui::Response>,
    /// Next, or "Start using ClipCraft" on the last page.
    next: egui::Response,
    /// "Show me around" on the last page when the tour is offered: the primary (⏎) there, and
    /// "Start using ClipCraft" becomes secondary (tours spec §3.2).
    tour: Option<egui::Response>,
}

/// The last page's buttons with the tour offered.
const TOUR_FOOTER: [&str; 4] = ["Skip", "Back", "Start using ClipCraft", "Show me around"];

/// Do the last page's four buttons (with the tour offered) not fit across `width`? Then Back
/// moves to the left beside Skip, and the other two get a row of their own (tours spec §5.5).
fn footer_needs_two_rows(ui: &egui::Ui, width: f32) -> bool {
    let buttons: f32 = TOUR_FOOTER.iter().map(|b| w::button_width(ui, b)).sum();
    buttons + 8.0 * (TOUR_FOOTER.len() - 1) as f32 > width
}

/// The welcome's footer: the page dots on a row of their own, centred, so no button (however
/// long its words: "Começar a usar o ClipCraft" + "Voltar") can cover them; then Skip at the
/// left and Back + Next / "Start using ClipCraft" at the right. With the tour offered, the last
/// page adds "Show me around" as its primary ([`tour_footer`]).
fn welcome_footer(
    ui: &mut egui::Ui,
    pages: usize,
    current: usize,
    step: WelcomeStep,
    tour: bool,
) -> WelcomeFooter {
    ui.add_space(4.0);
    let dots = ui
        .vertical_centered(|ui| page_dots(ui, pages, current))
        .inner;
    ui.add_space(4.0);
    if step == WelcomeStep::Finish && tour {
        return tour_footer(ui, dots, current);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let skip = th::Hint::hint_action(w::button(ui, Kind::Ghost, "Skip"), "dialog.cancel");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if step == WelcomeStep::Finish {
                "Start using ClipCraft"
            } else {
                "Next"
            };
            let next = th::Hint::hint_action(w::button(ui, Kind::Primary, label), "dialog.press");
            let back = (current > 0).then(|| w::button(ui, Kind::Secondary, "Back"));
            WelcomeFooter {
                dots,
                skip,
                back,
                next,
                tour: None,
            }
        })
        .inner
    })
    .inner
}

/// The last page with the tour offered (§3.2, §5.5): `[Skip] … [Back] [Start using ClipCraft]
/// [Show me around]` on one row when they fit; otherwise `[Skip] [Back]`, then the other two on
/// a row of their own at the right.
fn tour_footer(ui: &mut egui::Ui, dots: egui::Response, current: usize) -> WelcomeFooter {
    let two_rows = footer_needs_two_rows(ui, ui.available_width());
    // Right to left: the primary at the right edge, then "Start using ClipCraft".
    let pair = |ui: &mut egui::Ui| {
        let tour = th::Hint::hint_action(
            w::button(ui, Kind::Primary, "Show me around"),
            "dialog.press",
        );
        let next = w::button(ui, Kind::Secondary, "Start using ClipCraft");
        (next, tour)
    };
    let back_of = |ui: &mut egui::Ui| (current > 0).then(|| w::button(ui, Kind::Secondary, "Back"));
    let rtl = egui::Layout::right_to_left(egui::Align::Center);
    if two_rows {
        let (skip, back) = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let skip =
                    th::Hint::hint_action(w::button(ui, Kind::Ghost, "Skip"), "dialog.cancel");
                (skip, back_of(ui))
            })
            .inner;
        let (next, tour) = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.with_layout(rtl, pair).inner
            })
            .inner;
        return WelcomeFooter {
            dots,
            skip,
            back,
            next,
            tour: Some(tour),
        };
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let skip = th::Hint::hint_action(w::button(ui, Kind::Ghost, "Skip"), "dialog.cancel");
        ui.with_layout(rtl, |ui| {
            let (next, tour) = pair(ui);
            WelcomeFooter {
                dots,
                skip,
                back: back_of(ui),
                next,
                tour: Some(tour),
            }
        })
        .inner
    })
    .inner
}

impl ShelfApp {
    pub(crate) fn welcome_ui(&mut self, ctx: &egui::Context) {
        let Some(mut wl) = self.dialogs.welcome.take() else {
            return;
        };
        let mut done = false;
        let mut tour = false;
        let mac = cfg!(target_os = "macos");
        let pages = WelcomePage::all(mac);
        let modal_id = egui::Id::unique("welcome");
        // Enter and Esc belong to the shortcut box while it is recording.
        let keys_free = self.recorder.key.is_none();
        th::dialog(ctx, modal_id).show(ctx, |ui| {
            // A 480 × 400 sheet (padding 20): the page, then the footer.
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            let offer_tour = wl.offer_tour && wl.step(mac) == WelcomeStep::Finish;
            // A second row of buttons comes out of the page, so the sheet keeps its height.
            let extra_row = if offer_tour && footer_needs_two_rows(ui, tok::DIALOG_W_FORM - 40.0) {
                tok::CONTROL_H + ui.spacing().item_spacing.y
            } else {
                0.0
            };
            let page_h = (400.0 - 40.0 - tok::CONTROL_H - DOTS_H - 32.0 - extra_row).min(ctx.content_rect().height() - 160.0 - extra_row).max(160.0);
            egui::ScrollArea::vertical().id_salt("welcome-page").max_height(page_h).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_min_height(page_h);
                ui.spacing_mut().item_spacing.y = 12.0;
                match wl.page(mac) {
                    WelcomePage::Start => self.welcome_start(ui, &mut wl),
                    WelcomePage::Paste => {
                        th::dialog_title(ui, t("Let ClipCraft paste for you"));
                        body(ui, t("macOS asks for this once. Without it, choosing an item only copies it, and you press ⌘V yourself."));
                        crate::views::paste_permission_row(ui);
                    }
                    WelcomePage::Privacy => self.welcome_privacy(ui, &mut wl, mac),
                }
            });
            let step = wl.step(mac);
            let f = welcome_footer(ui, pages.len(), wl.page.min(pages.len() - 1), step, wl.offer_tour);
            if f.skip.clicked() || (keys_free && ui.input(|i| crate::keymap::pressed_in(i, "dialog.cancel"))) {
                wl.import_settings = false;
                done = true;
            }
            // Enter goes on (or, on the last page, does what its primary says: "Show me around"
            // when the tour is offered, else "Start using ClipCraft"); it never ticks Clipy.
            // A footer button the keyboard focus is on takes Enter itself (it is "clicked").
            let tour_clicked = f.tour.as_ref().is_some_and(egui::Response::clicked);
            let clicked = tour_clicked || f.next.clicked() || f.skip.clicked() || f.back.as_ref().is_some_and(egui::Response::clicked);
            // ast-grep-ignore: no-raw-key (Enter on the welcome sheet's own primary button, not an action)
            let enter = !clicked && keys_free && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any());
            if tour_clicked || (enter && offer_tour) {
                done = true;
                tour = true;
            } else if f.next.clicked() || enter {
                match step {
                    WelcomeStep::Next => wl.next(mac),
                    WelcomeStep::Finish => done = true,
                }
            }
            if f.back.is_some_and(|b| b.clicked()) {
                wl.back();
            }
        });
        if done {
            self.recorder.key = None;
            let imported = {
                let mut s = self.store.lock_or_recover();
                let imported = wl.apply_choice(&mut s.settings);
                if imported {
                    s.trim();
                    s.touch();
                }
                imported
            };
            if imported {
                self.toasts
                    .success(ctx, t("Settings brought over from Clipy"));
            }
            {
                let mut s = self.store.lock_or_recover();
                s.first_run = false;
                s.touch();
            }
            // "Show me around": the sheet closed as it always does, then the tour starts (in
            // practice mode). "Start using ClipCraft" and Skip start none (Q1).
            if tour {
                self.start_tour(ctx, &crate::tour_catalogue::WELCOME, None);
            }
        } else {
            self.dialogs.welcome = Some(wl);
        }
    }

    /// Page 1: the language and the shortcut, with a way to change it.
    fn welcome_start(&mut self, ui: &mut egui::Ui, wl: &mut Welcome) {
        let pal = th::pal(ui.ctx());
        let (lang, hotkey) = {
            let s = self.store.lock_or_recover();
            (s.settings.language, s.settings.hotkey_history.clone())
        };
        th::dialog_title(ui, t("Welcome to ClipCraft"));
        body(
            ui,
            t("Your clipboard history, snippets and secrets — on Mac, Windows and Linux."),
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            small(ui, t("Language"));
            let mut l = lang;
            if crate::settings_ui::language_select(ui, Some(t("Language")), &mut l, 240.0) {
                let mut s = self.store.lock_or_recover();
                s.settings.language = l;
                s.touch();
                i18n::set_language(l);
            }
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(t("Copy as you always do")).font(th::font_at(ui.ctx(), Step::Body, Weight::Medium)).color(pal.text_primary));
            if hotkey.is_empty() {
                body(ui, t("Then open ClipCraft to get it back. Set a shortcut to open it from any app:"));
                wl.changing_shortcut = true;
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(t("Then press")).font(th::font_at(ui.ctx(), Step::Body, Weight::Regular)).color(pal.text_secondary));
                    w::chord(ui, &crate::views::hotkey_keys(&hotkey).iter().map(String::as_str).collect::<Vec<_>>());
                    ui.label(RichText::new(t("in any app to get it back.")).font(th::font_at(ui.ctx(), Step::Body, Weight::Regular)).color(pal.text_secondary));
                });
                if !wl.changing_shortcut && w::text_button(ui, "Change", None).clicked() {
                    wl.changing_shortcut = true;
                }
            }
            if wl.changing_shortcut {
                let mut value = hotkey.clone();
                if self.recorder.record_field(ui, RecKey::Action(HotAction::History), &mut value, 220.0) {
                    {
                        let mut s = self.store.lock_or_recover();
                        s.settings.hotkey_history = value;
                        s.touch();
                    }
                    self.apply_hotkeys();
                }
            }
            // Same as Settings → Shortcuts: a shortcut that is taken or that the system refused
            // is said here, not only later in Settings.
            if let Some(e) = &self.hotkeys.error {
                w::status(ui, StatusKind::Danger, e);
            }
            if crate::keymap::takes_terminal_paste(&hotkey) {
                w::status(
                    ui,
                    StatusKind::Info,
                    t("Ctrl+Shift+V also pastes in most Linux terminals. If that bothers you, give Open history other keys."),
                );
            }
        });
    }

    /// The last page: privacy and the update check, true to the settings, then Clipy (only on a
    /// Mac, and only when Clipy's settings file was found; closed and unticked by default).
    fn welcome_privacy(&mut self, ui: &mut egui::Ui, wl: &mut Welcome, mac: bool) {
        let (privacy, updates) = {
            let s = self.store.lock_or_recover();
            (privacy_line(&s.settings), updates_line(&s.settings))
        };
        th::dialog_title(ui, t("Private by default"));
        body(ui, &format!("{privacy} {updates}"));
        if let Some(c) = wl.clipy_to_offer(mac).cloned() {
            let pal = th::pal(ui.ctx());
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(
                rect.x_range(),
                rect.center().y,
                egui::Stroke::new(1.0 / ui.ctx().pixels_per_point(), pal.border_subtle),
            );
            w::disclosure(
                ui,
                "welcome-clipy",
                t("Bring my Clipy settings over"),
                false,
                |ui| self.clipy_block(ui, wl, &c),
            );
        }
    }

    /// Inside "Bring my Clipy settings over": its settings (unticked until the person ticks
    /// them), importing its exported snippets, and why its history can't come along.
    fn clipy_block(&mut self, ui: &mut egui::Ui, wl: &mut Welcome, c: &ClipyPrefs) {
        ui.spacing_mut().item_spacing.y = 8.0;
        clipy_settings_picker(ui, c, &mut wl.import_settings);
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(crate::icons::Icon::Import),
            "Import snippets file…",
        )
        .clicked()
            && !self.practising()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Snippets", &["xml", "json"])
                .pick_file()
        {
            match self.import_from(&path, None, crate::snippets_ui::ask_turn_on_shortcuts) {
                Ok(r) => wl.message = Some(Ok(importer::imported_message(&r, None))),
                Err(e) => wl.message = Some(Err(e)),
            }
        }
        match &wl.message {
            Some(Ok(m)) => {
                w::status(ui, StatusKind::Success, m);
            }
            Some(Err(e)) => {
                // A plain sentence first, then the reason as it was given.
                w::status(ui, StatusKind::Danger, t("Couldn't import that file."));
                small(ui, &e.to_string());
            }
            None => {}
        }
        small(
            ui,
            t("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here."),
        );
        small(
            ui,
            t("Clipy's history can't be brought over: it keeps it in its own database."),
        );
    }

    /// "ClipCraft is still running": shown once, the first time the window is closed while
    /// "keep running" is on. "Got it" hides the window.
    pub(crate) fn close_hint_ui(&mut self, ctx: &egui::Context) {
        if !self.dialogs.close_hint {
            return;
        }
        let hotkey = self.store.lock_or_recover().settings.hotkey_history.clone();
        let text = close_hint_text(
            cfg!(target_os = "macos"),
            self.window.tray.is_some(),
            &hotkey,
        );
        let modal_id = egui::Id::unique("close-hint");
        let mut hide = false;
        let mut quit = false;
        // The tour of closing and the tray, while it may be offered (docs/specs/tours.md §3.6).
        let tour = self.first_close_offer();
        let mut show_me = false;
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_CONFIRM - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(ui, t("ClipCraft is still running"));
            body(ui, &text);
            small(ui, t("It keeps saving what you copy. To change this, see Settings → General → Window."));
            if tour.is_some() {
                // The third, quiet button.
                show_me = w::text_button(ui, "Show me how it works", None).clicked();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::button(ui, Kind::Secondary, "Quit ClipCraft").clicked() {
                    quit = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = th::Hint::hint_action(w::button(ui, Kind::Primary, "Got it"), "dialog.press");
                    crate::views::focus_once(ui, modal_id, &ok);
                    if ok.clicked() {
                        hide = true;
                    }
                });
            });
        });
        if resp.should_close() && !show_me {
            hide = true;
        }
        if let Some(tour) = tour.filter(|_| show_me) {
            // The window stays: the tour starts by showing how closing it works.
            self.dialogs.close_hint = false;
            crate::views::forget_focus(ctx, modal_id);
            self.start_tour(ctx, tour, None);
            return;
        }
        if quit {
            self.dialogs.close_hint = false;
            self.window.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if hide {
            self.dialogs.close_hint = false;
            self.hide_window(ctx);
        }
        if !self.dialogs.close_hint {
            crate::views::forget_focus(ctx, modal_id);
        }
    }

    pub(crate) fn reset_ui(&mut self, ctx: &egui::Context) {
        // Never open in practice mode (docs/specs/tours.md §4.3).
        if self.practising() {
            self.dialogs.reset = None;
        }
        let Some(mut d) = self.dialogs.reset.take() else {
            return;
        };
        let mut close = false;
        let mut go = false;
        let modal_id = egui::Id::unique("factory-reset");
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(ui, t("Restore factory settings"));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (level, text) in [
                    (ResetLevel::Settings, "Only the settings (keep history, snippets and secrets)"),
                    (ResetLevel::SettingsAndHistory, "Settings and the history"),
                    (ResetLevel::Everything, "Everything, like a fresh install"),
                ] {
                    if w::radio(ui, d.level == level, text, None).clicked() {
                        d.level = level;
                    }
                }
            });
            if d.level == ResetLevel::Everything {
                w::status(ui, StatusKind::Danger, t("Also deletes your snippets, saved pictures, and every secret in the system vault. This can't be undone."));
                let word = t("RESET");
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    small(ui, &tf("Type {} to confirm:", &[&word]));
                    let pal = th::pal(ui.ctx());
                    let inner = w::field_frame(&pal, false).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut d.confirm)
                                .frame(egui::Frame::NONE)
                                .min_size(egui::vec2(0.0, tok::CONTROL_H))
                                .align(egui::Align2::LEFT_CENTER)
                                .desired_width(180.0)
                                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular)),
                        )
                    });
                    if th::shows_focus(&inner.inner) {
                        th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
                    }
                });
            } else {
                w::status(ui, StatusKind::Danger, t("This can't be undone."));
            }
            let ok = reset_allowed(d.level, &d.confirm);
            // [Save a backup first…] at the far left, then Cancel and Restore in this system's
            // order. Cancel is the safe default (it has the focus: Enter or Space presses it).
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::button_icon(ui, Kind::Secondary, Some(crate::icons::Icon::Export), "Save a backup first…").clicked()
                    && let Some(path) = rfd::FileDialog::new().set_file_name("clipcraft-backup.json").save_file() {
                        let json = importer::backup_json(&self.store.lock_or_recover());
                        match crate::private::write(&path, json) {
                            Ok(()) => self.toasts.success(ctx, t("Backup saved")),
                            Err(e) => self.toasts.error(ctx, t("Couldn't save the backup. Try another folder."), Some(e.to_string())),
                        }
                    }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let restore = |ui: &mut egui::Ui| ui.add_enabled_ui(ok, |ui| w::button(ui, Kind::DangerFill, "Reset")).inner;
                    let (cancel, confirm) = if w::cancel_first(th::os()) {
                        let r = restore(ui);
                        (w::button(ui, Kind::Secondary, "Cancel"), r)
                    } else {
                        let c = w::button(ui, Kind::Secondary, "Cancel");
                        (c, restore(ui))
                    };
                    crate::views::focus_once(ui, modal_id, &cancel);
                    if th::Hint::hint_action(cancel, "dialog.cancel").clicked() {
                        close = true;
                    }
                    if confirm.clicked() && ok {
                        go = true;
                    }
                });
            });
        });
        if resp.should_close() {
            close = true;
        }
        if go {
            self.factory_reset(ctx, d.level);
        } else if !close {
            self.dialogs.reset = Some(d);
            return;
        }
        crate::views::forget_focus(ctx, modal_id);
    }

    /// Put things back as they were on first install, at the chosen level.
    pub(crate) fn factory_reset(&mut self, ctx: &egui::Context, level: ResetLevel) {
        // Never in practice mode (docs/specs/tours.md §4.3): Settings is read-only then. Never
        // by a tour itself either (`reset` only points at the button).
        if self.practising() || self.tours.acting {
            return;
        }
        // Nothing deleted before the reset comes back after it.
        self.toasts.undo = None;
        let was_login;
        let mut vault_error = None;
        // Asks the system (Reduce motion), so it is done before taking the store's lock.
        let fresh = crate::store::first_install_settings();
        {
            let mut s = self.store.lock_or_recover();
            was_login = s.settings.launch_at_login;
            // Tour progress is help, not a preference: only "Everything" resets it (tours §8.1).
            let tours = std::mem::take(&mut s.settings.tours);
            s.settings = fresh;
            s.settings.tours = tours.after_reset(level == ResetLevel::Everything);
            if level != ResetLevel::Settings {
                s.clear(false);
            }
            if level == ResetLevel::Everything {
                s.folders = store::starter_folders(&mut s.next_id);
                s.recent_apps.clear();
                s.first_run = true;
                // What AI tools asked for goes with everything else (#314).
                if let Err(e) = s.ai_activity.clear() {
                    eprintln!("ai_activity.jsonl couldn't be deleted ({e})");
                }
            }
            // The settings are back to the defaults: AI tools are off and nobody is paired.
            s.ai_pairing.clear();
            s.paused = false;
            s.touch();
        }
        if level == ResetLevel::Everything {
            // The vault is asked with the store unlocked (#126). A secret the vault won't
            // delete stays in the list, and is said below.
            let ids: Vec<u64> = self
                .store
                .lock_or_recover()
                .secrets
                .iter()
                .map(|x| x.id)
                .collect();
            for id in ids {
                if let Err(e) = store::delete_secret_in(&self.store, id) {
                    vault_error.get_or_insert(e);
                }
            }
            let mut s = self.store.lock_or_recover();
            // A save taken before the reset must not write the old key's fingerprints, nor
            // anything else from before, after the new key (this waits for one being written).
            s.drop_pending_saves();
            if let Some(dir) = s.data_dir.clone() {
                let _ = std::fs::remove_file(dir.join("fingerprint.key"));
            }
            s.fp_key = None;
            s.init_fingerprints();
        }
        // A failure is kept in `save_error` and shown like any other failed save.
        let _ = crate::save::save_now(&self.store);
        if let Some(e) = vault_error {
            self.toasts.error(
                ctx,
                t("Couldn't delete the secret from the system vault."),
                Some(e.to_string()),
            );
        }
        if was_login && let Err(e) = crate::platform::set_launch_at_login(false) {
            self.toasts.error(
                ctx,
                t("Couldn't turn off “Start ClipCraft when I log in”."),
                Some(e.to_string()),
            );
        }
        i18n::set_language(Language::System);
        self.window.applied_theme = None;
        self.window.applied_look = None;
        self.apply_hotkeys();
        self.settings.section = crate::settings_ui::Section::General;
        self.toasts.success(ctx, t("Factory settings restored"));
        if level == ResetLevel::Everything {
            self.dialogs.open_welcome();
        }
    }
}

/// Clipy's settings as a picker: the tick box (off until the person ticks it) and the list of
/// what would come over. The welcome's Clipy block and Settings → Backup & data share it.
pub(crate) fn clipy_settings_picker(ui: &mut egui::Ui, c: &ClipyPrefs, tick: &mut bool) {
    let found = c.describe();
    if found.is_empty() {
        w::status(
            ui,
            StatusKind::Info,
            t("Clipy's settings file was found, but none of its settings matched ours."),
        );
        return;
    }
    w::checkbox(
        ui,
        tick,
        &tf("Use these {} settings from Clipy", &[&found.len()]),
        None,
    );
    egui::ScrollArea::vertical()
        .id_salt("clipy-found-scroll")
        .max_height(120.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (what, value) in &found {
                w::status(ui, StatusKind::Success, &format!("{}: {value}", t(what)));
            }
        });
}

/// Bring Clipy's settings over to `st` and tidy up (what "Use these settings" does).
pub(crate) fn apply_clipy_settings(c: &ClipyPrefs, st: &mut store::Store) {
    c.apply(&mut st.settings);
    st.trim();
    st.touch();
}

impl Dialogs {
    pub(crate) fn open_welcome(&mut self) {
        let clipy = importer::clipy_prefs_path().and_then(|p| importer::read_clipy_prefs(&p));
        self.welcome = Some(Welcome::new(clipy));
    }
}

/// The welcome's line on privacy, true to the current settings.
pub(crate) fn privacy_line(st: &Settings) -> String {
    if !st.detect_sensitive {
        return t("Spotting passwords and card numbers is off. Switch it on in Settings → Privacy & secrets.").to_string();
    }
    match st.sensitive_action {
        SensitiveAction::Expire => tf(
            "Passwords and card numbers you copy are spotted, hidden, and removed after {} s.",
            &[&st.sensitive_ttl_secs],
        ),
        SensitiveAction::Ignore => {
            t("Passwords and card numbers you copy are spotted and never saved.").to_string()
        }
        SensitiveAction::Keep => {
            t("Passwords and card numbers you copy are spotted, hidden, and never written to disk.")
                .to_string()
        }
    }
}

/// The welcome's line on the update check (#74), true to the setting.
fn updates_line(st: &Settings) -> &'static str {
    if st.check_updates {
        t(
            "ClipCraft checks for updates once a day, sending only its version and your system's name. You can turn this off in Settings → About.",
        )
    } else {
        t("Automatic update checks are off. You can turn them on in Settings → About.")
    }
}

/// Where ClipCraft went when its window closed: the menu bar (macOS) or the tray, and the
/// shortcut that opens it from any app.
fn close_hint_text(mac: bool, tray: bool, hotkey: &str) -> String {
    let keys = crate::platform::pretty_hotkey(hotkey);
    match (tray, hotkey.is_empty()) {
        (true, false) if mac => tf("Find it in the menu bar, or press {} in any app.", &[&keys]),
        (true, false) => tf("Find it in the tray, or press {} in any app.", &[&keys]),
        (true, true) if mac => t("Find it in the menu bar.").to_string(),
        (true, true) => t("Find it in the tray.").to_string(),
        (false, false) => tf("Press {} in any app to open it again.", &[&keys]),
        (false, true) => t("Open ClipCraft again to bring the window back.").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9: Clipy's settings were pre-ticked, so Enter ("Start using ClipCraft") applied them.
    #[test]
    fn clipy_settings_are_not_applied_unless_ticked() {
        let clipy = ClipyPrefs {
            title_length: Some(20),
            max_history: Some(3000),
            ..Default::default()
        };
        assert!(!clipy.describe().is_empty());
        let mut w = Welcome::new(Some(clipy));
        assert!(!w.import_settings, "the box starts unticked");
        let mut st = Settings::default();
        assert!(!w.apply_choice(&mut st));
        assert_eq!(
            (st.title_length, st.max_history),
            (
                Settings::default().title_length,
                Settings::default().max_history
            )
        );
        // Ticked on purpose: applied.
        w.import_settings = true;
        assert!(w.apply_choice(&mut st));
        assert_eq!((st.title_length, st.max_history), (20, 3000));
        // No Clipy found: nothing to apply.
        assert!(!Welcome::new(None).apply_choice(&mut st));
    }

    /// #13: the Clipy block shows only on a Mac, and only when Clipy's settings were found.
    #[test]
    fn clipy_is_offered_only_on_a_mac_where_it_was_found() {
        let w = Welcome::new(Some(ClipyPrefs {
            max_history: Some(3000),
            ..Default::default()
        }));
        assert!(w.clipy_to_offer(true).is_some());
        assert!(
            w.clipy_to_offer(false).is_none(),
            "never on Windows or Linux"
        );
        assert!(
            Welcome::new(None).clipy_to_offer(true).is_none(),
            "not when Clipy wasn't found"
        );
        if !cfg!(target_os = "macos") {
            assert!(importer::clipy_prefs_path().is_none());
        }
    }

    /// #14: the first-close message names the menu bar or the tray, and the real shortcut.
    #[test]
    fn close_message_says_where_clipcraft_is() {
        let hk = "CmdOrCtrl+Shift+V";
        let keys = crate::platform::pretty_hotkey(hk);
        let mac = close_hint_text(true, true, hk);
        let other = close_hint_text(false, true, hk);
        assert!(mac.contains(&keys) && other.contains(&keys));
        assert_ne!(mac, other, "menu bar on macOS, tray elsewhere");
        assert!(close_hint_text(false, false, hk).contains(&keys));
        assert!(!close_hint_text(false, true, "").contains('{'));
        assert_ne!(
            close_hint_text(false, false, ""),
            close_hint_text(false, true, "")
        );
    }

    /// #13: the privacy line follows the settings (the removal time, or that spotting is off).
    #[test]
    fn privacy_line_follows_the_settings() {
        let mut st = Settings {
            sensitive_ttl_secs: 45,
            ..Default::default()
        };
        st.sensitive_action = SensitiveAction::Expire;
        assert!(privacy_line(&st).contains("45"));
        st.sensitive_action = SensitiveAction::Ignore;
        assert!(!privacy_line(&st).contains("45"));
        st.detect_sensitive = false;
        let off = privacy_line(&st);
        st.sensitive_action = SensitiveAction::Expire;
        assert_eq!(
            privacy_line(&st),
            off,
            "spotting off says so, whatever the action"
        );
    }

    /// Spec §6.6: three pages on a Mac (the paste permission is page 2), two on Windows and
    /// Linux, which need no permission.
    #[test]
    fn welcome_has_three_pages_on_a_mac_and_two_elsewhere() {
        assert_eq!(
            WelcomePage::all(true),
            vec![WelcomePage::Start, WelcomePage::Paste, WelcomePage::Privacy]
        );
        assert_eq!(
            WelcomePage::all(false),
            vec![WelcomePage::Start, WelcomePage::Privacy]
        );
        // The page-number hook: 1, 2, 3 (2 is already the last page elsewhere).
        let mut w = Welcome::new(None);
        for (n, mac, want) in [
            (1, true, WelcomePage::Start),
            (2, true, WelcomePage::Paste),
            (3, true, WelcomePage::Privacy),
            (9, true, WelcomePage::Privacy),
            (0, true, WelcomePage::Start),
            (2, false, WelcomePage::Privacy),
            (3, false, WelcomePage::Privacy),
        ] {
            w.go_to(n, mac);
            assert_eq!(w.page(mac), want, "page {n}, mac {mac}");
        }
        // "Show the welcome again" opens page 1.
        assert_eq!(Welcome::new(None).page(true), WelcomePage::Start);
    }

    /// #9 with pages: Enter goes Next, Next, then "Start using ClipCraft" on the last page, and
    /// none of that brings Clipy's settings over unless the box was ticked.
    #[test]
    fn enter_walks_the_pages_and_never_applies_clipy() {
        for mac in [true, false] {
            let clipy = ClipyPrefs {
                title_length: Some(20),
                max_history: Some(3000),
                ..Default::default()
            };
            let mut w = Welcome::new(Some(clipy));
            let mut steps = Vec::new();
            loop {
                let s = w.step(mac);
                steps.push((w.page(mac), s));
                if s == WelcomeStep::Finish {
                    break;
                }
                w.next(mac);
            }
            let pages: Vec<_> = steps.iter().map(|(p, _)| *p).collect();
            assert_eq!(pages, WelcomePage::all(mac));
            assert!(
                steps[..steps.len() - 1]
                    .iter()
                    .all(|(_, s)| *s == WelcomeStep::Next)
            );
            let mut st = Settings::default();
            assert!(!w.apply_choice(&mut st), "finishing alone applies nothing");
            assert_eq!(st.title_length, Settings::default().title_length);
            // Next on the last page stays there; Back goes back one page at a time.
            w.next(mac);
            assert_eq!(w.page(mac), WelcomePage::Privacy);
            w.back();
            assert_eq!(
                w.page(mac),
                if mac {
                    WelcomePage::Paste
                } else {
                    WelcomePage::Start
                }
            );
            w.back();
            w.back();
            assert_eq!(w.page(mac), WelcomePage::Start);
        }
    }

    /// The Clipy block's outcomes (06-02, 06-06): settings found and listed (unticked), found
    /// but none matched ours, and not found (no block at all, 06-05's case is never shown on
    /// purpose: #13). A snippets file that can't be read gives its reason.
    #[test]
    fn clipy_outcomes() {
        let found = ClipyPrefs {
            max_history: Some(30),
            paste: Some(true),
            show_icon: Some(true),
            ..Default::default()
        };
        let w = Welcome::new(Some(found.clone()));
        assert_eq!(
            w.clipy_to_offer(true).map(|c| c.describe().len()),
            Some(3),
            "three settings to bring over"
        );
        assert!(!w.import_settings);
        let none_matched = Welcome::new(Some(ClipyPrefs::default()));
        assert!(
            none_matched
                .clipy_to_offer(true)
                .is_some_and(|c| c.describe().is_empty()),
            "found, nothing matched: says so"
        );
        assert!(
            Welcome::new(None).clipy_to_offer(true).is_none(),
            "not found: nothing offered"
        );
        let dir =
            std::env::temp_dir().join(format!("clipcraft-no-such-snippets-{}", std::process::id()));
        assert!(importer::read_snippets_file(&dir.join("missing.xml")).is_err());
        // The strings each outcome shows have their Portuguese.
        for en in [
            "Clipy's settings file was found, but none of its settings matched ours.",
            "Use these {} settings from Clipy",
            "Couldn't import that file.",
            "Bring my Clipy settings over",
        ] {
            assert!(crate::i18n::translated_in_every_language(en), "{en}");
        }
    }

    /// Restore factory settings: RESET is typed only for "Everything".
    #[test]
    fn reset_word_is_asked_only_for_everything() {
        assert!(reset_allowed(ResetLevel::Settings, ""));
        assert!(reset_allowed(ResetLevel::SettingsAndHistory, ""));
        assert!(!reset_allowed(ResetLevel::Everything, ""));
        assert!(!reset_allowed(ResetLevel::Everything, "RESE"));
        assert!(reset_allowed(ResetLevel::Everything, " reset "));
    }

    /// The review's finding on #116: on the last page the dots sat on "Back" ("Voltar" in pt).
    /// Every page, in both languages, at the sheet's width: the dots touch no button.
    #[test]
    fn welcome_dots_never_touch_a_button() {
        use crate::i18n::{Language, set_language};
        let ctx = crate::theme::a11y_check::context();
        for lang in Language::CONCRETE.iter().copied() {
            for mac in [true, false] {
                // With and without "Show me around" on the last page (tours spec §3.2).
                for tour in [false, true] {
                    let n = WelcomePage::all(mac).len();
                    for current in 0..n {
                        let step = if current + 1 == n {
                            WelcomeStep::Finish
                        } else {
                            WelcomeStep::Next
                        };
                        let mut rects = None;
                        for _ in 0..2 {
                            set_language(lang);
                            let mut out =
                                ctx.run_ui(crate::theme::a11y_check::input(vec![]), |ui| {
                                    ui.set_width(tok::DIALOG_W_FORM - 40.0);
                                    let f = welcome_footer(ui, n, current, step, tour);
                                    rects = Some((
                                        f.dots.rect,
                                        vec![f.skip.rect, f.next.rect]
                                            .into_iter()
                                            .chain(f.back.map(|b| b.rect))
                                            .chain(f.tour.map(|b| b.rect))
                                            .collect::<Vec<_>>(),
                                    ));
                                });
                            out.textures_delta.clear();
                        }
                        let (dots, buttons) = rects.unwrap();
                        let tag = format!("{lang:?}, mac {mac}, tour {tour}, page {}", current + 1);
                        for (i, b) in buttons.iter().enumerate() {
                            assert!(
                                !dots.intersects(*b),
                                "{tag}: dots {dots:?} touch a button {b:?}"
                            );
                            for o in &buttons[i + 1..] {
                                assert!(!b.intersects(*o), "{tag}: {b:?} overlaps {o:?}");
                            }
                        }
                        let tour_button = tour && step == WelcomeStep::Finish;
                        assert_eq!(
                            buttons.len(),
                            usize::from(current > 0) + 2 + usize::from(tour_button),
                            "{tag}: Back from page 2 on, Show me around on the last page"
                        );
                        assert!(
                            buttons.iter().all(|b| b.left() >= -1.0
                                && b.right() <= tok::DIALOG_W_FORM - 40.0 + 1.0),
                            "{tag}: the buttons fit the sheet"
                        );
                    }
                }
            }
        }
        set_language(Language::English);
    }
}
