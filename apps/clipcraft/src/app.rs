//! The application: [`ShelfApp`], the `eframe::App` that owns the window, and the glue every
//! screen shares.
//!
//! [`ShelfApp`] owns the [`Store`] behind an `Arc<Mutex<_>>` (shared with the clipboard
//! watcher, `monitor`, and the update check, `update`) and one state struct per screen or
//! concern, each defined next to the code that draws it: [`HistoryState`] in `history_ui`,
//! `SnippetsState`, `SecretsState`, `SettingsState`, `PopupState`, `HotkeysState`,
//! `RecorderState`, `ToastState`, `Dialogs`, `WindowState`, `ShellState`, `Media`, `Queries`,
//! `CheckRun` and [`ClipboardState`]. ARCHITECTURE.md ("State and screens") explains the
//! pattern.
//!
//! This file has [`ShelfApp::new`], the frame loop ([`eframe::App::logic`] and
//! [`eframe::App::ui`]), and what several screens do the same way: using an item ([`Pick`],
//! [`How`]), deleting with "Undo", clearing the history, masking shown values, the keys that
//! work on every screen, and saving on quit.
//!
//! [`HistoryState`]: crate::history_ui::HistoryState

use crate::history_ui::history_search_id;
use crate::keys::{ListKeys, list_may_take_edit_keys};
use crate::platform;
use crate::store::{self, ClipData, Store, hash_image, hash_text, now_secs};
use crate::sync::LockExt;
use eframe::egui::{self, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The system clipboard, and whether ClipCraft may paste into other apps.
#[derive(Default)]
pub(crate) struct ClipboardState {
    /// The system clipboard (None in a `--screenshot` run, or if the system gave none).
    pub(crate) system: Option<arboard::Clipboard>,
    /// The system was asked once for the permission to paste (macOS Accessibility).
    pub(crate) asked_permission: bool,
    /// Pasting into another app was blocked by the system: the banners say how to allow it.
    pub(crate) paste_blocked: bool,
    /// How many times ClipCraft wrote or cleared the system clipboard this session (text,
    /// picture or clear, counted past the practice-mode guards): practice mode keeps it at 0,
    /// which its tests check (docs/specs/tours.md §9.3).
    pub(crate) writes: u32,
    /// `{selection}` being read, if it is (#375).
    pub(crate) selection: crate::selection::Pending,
    /// What ClipCraft put on the clipboard last, for a pick that goes into one of its own
    /// fields (#382).
    pub(crate) placed: Option<crate::own_paste::Placed>,
    /// The last text written to the clipboard (tests only: there is no clipboard to read).
    #[cfg(test)]
    pub(crate) last_text: Option<String>,
    /// What another app left on the clipboard, for `{clipboard}` (tests only).
    #[cfg(test)]
    pub(crate) holds: Option<String>,
    /// The formatting written with it, if any (tests only).
    #[cfg(test)]
    pub(crate) last_rich: Option<clipcraft_model::Rich>,
    /// The last file list written to the clipboard (tests only, like `last_text`).
    #[cfg(test)]
    pub(crate) last_files: Option<Vec<String>>,
}

/// The screens of the full window, in the sidebar's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tab {
    History,
    Snippets,
    Secrets,
    Settings,
}

/// A shown secret, or the text of a hidden item, is masked again after this many seconds.
pub const REVEAL_SECS: f64 = 10.0;

/// Has a value shown at `shown_at` been on screen for long enough?
pub fn reveal_over(shown_at: f64, now: f64) -> bool {
    now - shown_at >= REVEAL_SECS
}

/// Something that can be used: a history item, a snippet or a secret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Clip(u64),
    Snippet(u64),
    Secret(u64),
}

/// A choice in the "Show as code" menu of a History item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangChoice {
    /// This language, or plain text (None).
    Set(Option<crate::code::Lang>),
    /// Guess the language.
    Detect,
}

/// How it was chosen. The same three rules apply on every screen, in the pop-up, in the
/// menu-bar menu and for an item's own shortcut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Enter, double-click, the main button, a click in the pop-up or menu, ⌘1–9, the item's
    /// own shortcut: copies, and also pastes when "Paste automatically" is on.
    Use,
    /// ⌘Enter, "Copy only": copies only.
    CopyOnly,
    /// "Paste" in a right-click menu (and the second button when pasting isn't automatic):
    /// always pastes.
    Paste,
}

/// Which form of a text item goes on the clipboard (#220).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Format {
    /// What Settings says (Settings → Pasting → "Paste with the formatting"): Enter, a click, the
    /// number keys, the pop-up.
    #[default]
    Default,
    /// "Paste as plain text": the text only, whatever the setting.
    Plain,
    /// "Paste with formatting": the text with its formatting, whatever the setting.
    Formatted,
}

impl Format {
    /// The formatting to put back with `clip`'s text, if any: only a text item that kept some,
    /// is not hidden, and when `self` asks for it (`paste_formatting` is the setting).
    pub fn rich_for(
        self,
        clip: &store::Clip,
        paste_formatting: bool,
    ) -> Option<&clipcraft_model::Rich> {
        let wanted = match self {
            Format::Default => paste_formatting,
            Format::Plain => false,
            Format::Formatted => true,
        };
        if !wanted || clip.sensitive.is_some() || clip.text().is_none() {
            return None;
        }
        clip.rich.as_ref()
    }
}

/// What can be done with an item that is one web address (#222). None of them is the default
/// action: Enter and a double-click still copy or paste the address as it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkAction {
    /// Open it in the browser: the one action that reaches the network, only on this request.
    Open,
    /// Copy it without its tracking parameters.
    CopyClean,
    /// Copy it as a Markdown link, `[host](address)`.
    CopyMarkdown,
}

/// What Enter (and the main button) is called (#27): "Paste" when pasting is automatic,
/// "Copy" when it isn't. The app never says "Use".
pub fn enter_label(auto_paste: bool) -> &'static str {
    if auto_paste { "Paste" } else { "Copy" }
}

/// The two buttons that use an item, the same on every screen (#27): the main one does what
/// Enter does ("Paste" ⏎, or "Copy" ⏎ when pasting isn't automatic, Primary); the other is
/// "Copy only" (⌘⏎), or "Paste" when Enter only copies (Secondary).
pub fn use_buttons(ui: &mut egui::Ui, auto_paste: bool) -> Option<How> {
    use crate::theme::Hint;
    use crate::tour_ui::TourAnchor;
    use crate::widgets::{Kind, button};
    let mut how = None;
    if button(ui, Kind::Primary, enter_label(auto_paste))
        .hint_action("list.use")
        .tour_anchor(crate::tour_ui::Anchor::DetailPaste)
        .clicked()
    {
        how = Some(How::Use);
    }
    let (label, second) = second_use(auto_paste);
    let r = button(ui, Kind::Secondary, label);
    let r = if auto_paste {
        r.hint_action("list.copy_only")
            .on_hover_text(crate::i18n::t("Copy it without pasting"))
    } else {
        r.on_hover_text(crate::i18n::t(
            "Copy, step aside and paste into the app you were using",
        ))
    };
    if r.clicked() {
        how = Some(second);
    }
    how
}

/// The second use button: "Copy only" when Enter pastes, "Paste" when it only copies.
pub(crate) fn second_use(auto_paste: bool) -> (&'static str, How) {
    if auto_paste {
        ("Copy only", How::CopyOnly)
    } else {
        ("Paste", How::Paste)
    }
}

/// "Paste" and "Copy only" for a right-click menu, each doing just that (#27).
pub fn use_menu(ui: &mut egui::Ui) -> Option<How> {
    use crate::widgets::{MenuFlags, menu_item};
    let mut how = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    if menu_item(
        ui,
        Some(crate::icons::Icon::Paste),
        "Paste",
        None,
        MenuFlags::default(),
    )
    .clicked()
    {
        how = Some(How::Paste);
        ui.close();
    }
    if menu_item(
        ui,
        Some(crate::icons::Icon::Copy),
        "Copy only",
        None,
        MenuFlags::default(),
    )
    .clicked()
    {
        how = Some(How::CopyOnly);
        ui.close();
    }
    how
}

/// The whole app: the store, and the state of each screen and concern. The fields are the
/// state structs, each defined (with its fields' meaning) in the module that draws it.
pub struct ShelfApp {
    /// The data, shared with the clipboard watcher, the save thread and the update check.
    pub(crate) store: Arc<Mutex<Store>>,
    /// The screen shown in the full window.
    pub(crate) tab: Tab,
    /// `--screenshot <file.png>`: this is a check-picture run, and the picture goes there.
    pub(crate) screenshot: Option<PathBuf>,
    /// When the last save was asked for (egui seconds).
    pub(crate) last_save: f64,
    /// Where the update check stands (#74), shared with its background thread.
    pub(crate) updates: crate::update::Shared,
    /// Where "Download and install" stands (#75), shared with its background thread.
    pub(crate) install: crate::update_install::Shared,

    // One state per screen.
    pub(crate) history: crate::history_ui::HistoryState,
    pub(crate) snippets: crate::snippets_ui::SnippetsState,
    pub(crate) secrets: crate::secrets_ui::SecretsState,
    pub(crate) settings: crate::settings_ui::SettingsState,
    pub(crate) popup: crate::popup::PopupState,

    // What the screens share.
    pub(crate) toasts: crate::toast::ToastState,
    pub(crate) dialogs: crate::views::Dialogs,
    pub(crate) shell: crate::shell::ShellState,
    pub(crate) media: crate::views::Media,
    pub(crate) queries: crate::search::Queries,
    pub(crate) clipboard: ClipboardState,
    /// "Paste one by one" (#257): the running queue.
    pub(crate) queue: crate::queue::QueueState,

    // The system around the window.
    pub(crate) hotkeys: crate::hotkeys::HotkeysState,
    pub(crate) recorder: crate::shortcuts::RecorderState,
    /// What the keymap was last built from, and the Shortcuts page's own state (#366).
    pub(crate) keys: crate::keymap::KeysState,
    pub(crate) window: crate::window::WindowState,
    pub(crate) shot: crate::screenshot::CheckRun,
    /// The tour being taken, and its card (`tour_ui`).
    pub(crate) tours: crate::tour_ui::ToursUi,

    /// The splash screen of a slow start by hand (#294).
    pub(crate) splash: crate::splash::Splash,

    /// What scripts asked for through the control channel (#233), waiting for this thread.
    pub(crate) control: crate::control::Link,

    /// Practice mode (docs/specs/tours.md §4.2): while a practice tour runs, `store` is a
    /// memory-only copy with sample items, and this holds the real one.
    pub(crate) practice: Option<crate::practice::Sandbox>,
}

/// The error toast for data files that couldn't be read at start, and for a history saved by a
/// newer ClipCraft (`newer_history`): the sentences, and the system's words for the first
/// problem.
pub(crate) fn unreadable_note(
    unreadable: &[(&'static str, String)],
    newer_history: Option<&str>,
) -> Option<(String, String)> {
    let mut msg = Vec::new();
    let mut detail = None;
    if let Some(why) = newer_history {
        msg.push(
            crate::i18n::t(
                "This history was saved by a newer ClipCraft. It is left as it is, and this session's history isn't saved. Update ClipCraft to use it, or use “Start fresh…” in History.",
            )
            .to_string(),
        );
        detail = Some(why.to_string());
    }
    // history.db stays unreadable after a restart too (a damaged file): the way out is
    // "Start fresh…", which sets it aside. The other files are only ever unreadable for
    // permissions or the disk, which a restart can find fixed.
    if let Some((_, why)) = unreadable.iter().find(|(f, _)| *f == "history.db") {
        msg.push(
            crate::i18n::t(
                "Couldn't read history.db. It is left as it is, and new copies aren't saved. To keep them, use “Start fresh…” in History.",
            )
            .to_string(),
        );
        detail.get_or_insert_with(|| why.clone());
    }
    let others: Vec<&(&'static str, String)> = unreadable
        .iter()
        .filter(|(f, _)| *f != "history.db")
        .collect();
    if let Some((_, first)) = others.first() {
        let files: Vec<&str> = others.iter().map(|(f, _)| *f).collect();
        msg.push(crate::i18n::tf(
            "Couldn't read {}. It is left as it is, and changes to it aren't saved until ClipCraft restarts.",
            &[&files.join(", ")],
        ));
        detail.get_or_insert_with(|| first.clone());
    }
    Some((msg.join(" "), detail?))
}

/// The start-up note for snippet files that couldn't be read (#273): which ones, and that the
/// other folders loaded. None when all were read.
pub(crate) fn snippet_files_note(aside: &[(String, String)]) -> Option<(String, String)> {
    let (_, first) = aside.first()?;
    let files: Vec<&str> = aside.iter().map(|(f, _)| f.as_str()).collect();
    Some((
        crate::i18n::tf(
            "Couldn't read these snippet files: {}. Each is kept as it is, next to the others, and its folder isn't shown. The other folders are fine.",
            &[&files.join(", ")],
        ),
        first.clone(),
    ))
}

impl ShelfApp {
    /// Starts the thread that fails a real `--screenshot` run instead of letting it hang if no
    /// frame is left to notice the deadline (#150). Only `main` calls it, so the apps unit
    /// tests build never get a thread that ends the test process after 35 s (#166).
    pub(crate) fn arm_watchdog(&mut self) {
        if self.screenshot.is_some() && !self.shot.watchdog_armed {
            self.shot.watchdog_armed = true;
            crate::screenshot::start_watchdog(std::sync::Arc::clone(&self.shot.finish));
        }
    }

    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        start_hidden: bool,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Inter on every system; symbols like ⌘ ↑ ✕ come with the app on Linux and Windows (#25).
        crate::theme::install_fonts(&ctx);
        crate::theme::apply_style(&ctx);
        crate::theme::set_force_focus_ring(crate::theme::forces_focus_ring(
            screenshot.is_some(),
            crate::hooks::var("CLIPCRAFT_TAB")
                .as_deref()
                .map(std::ffi::OsStr::new),
        ));

        let store = if screenshot.is_some() {
            crate::screenshot::check_store()
        } else {
            Store::load()
        };
        crate::startup::mark("store loaded");
        let settings = store.settings.clone();
        let store = Arc::new(Mutex::new(store));

        let mut app = Self {
            store: store.clone(),
            tab: Tab::History,
            screenshot: screenshot.clone(),
            last_save: 0.0,
            updates: Default::default(),
            install: Default::default(),
            history: Default::default(),
            snippets: Default::default(),
            secrets: Default::default(),
            settings: Default::default(),
            popup: Default::default(),
            hotkeys: Default::default(),
            recorder: Default::default(),
            keys: Default::default(),
            toasts: Default::default(),
            dialogs: Default::default(),
            window: Default::default(),
            shell: Default::default(),
            media: Default::default(),
            queries: Default::default(),
            shot: crate::screenshot::CheckRun::new(
                screenshot.is_some()
                    && crate::hooks::var("CLIPCRAFT_GALLERY").as_deref() == Some("1"),
                screenshot
                    .as_ref()
                    .and_then(|_| crate::hooks::var("CLIPCRAFT_TOAST")),
            ),
            clipboard: Default::default(),
            queue: Default::default(),
            tours: Default::default(),
            splash: Default::default(),
            control: Default::default(),
            practice: None,
        };
        app.start_offers();
        app.screen_hooks();
        crate::i18n::set_language(store.lock_or_recover().settings.language);
        if let Some(lang) = crate::hooks::var("CLIPCRAFT_LANG")
            .and_then(|code| crate::i18n::Language::from_code(&code))
        {
            crate::i18n::set_language(lang);
        }
        if (screenshot.is_none() && store.lock_or_recover().first_run)
            || crate::hooks::is_set("CLIPCRAFT_OPEN_WELCOME")
        {
            app.dialogs.open_welcome();
        }
        app.state_hooks(&ctx);
        {
            let s = store.lock_or_recover();
            app.history.selected = s.clips.first().map(|c| c.id);
            app.snippets.sel_folder = s.default_folder_id();
            app.snippets.sel_snippet = s
                .default_folder_id()
                .and_then(|id| s.folders.iter().find(|f| f.id == id))
                .and_then(|f| f.snippets.first())
                .map(|s| s.id);
            app.select_hooks(&s);
        }
        app.dialog_hooks(&ctx);
        // Check pictures of practice mode on its own: the banner, the title and the badges.
        if crate::hooks::is_set("CLIPCRAFT_PRACTICE") {
            app.enter_practice(&ctx, None);
        }

        if screenshot.is_none() {
            crate::update::spawn_scheduler(app.updates.clone(), store.clone(), ctx.clone());
            app.clipboard.system = arboard::Clipboard::new().ok();
            // Saves are written on their own thread, with the store unlocked (#126).
            crate::save::Saver::spawn(store.clone(), Some(ctx.clone()));
            // Pictures are read for the search only when Settings asks for it (#227).
            if let Some(engine) = crate::ocr::system()
                && let Err(e) = crate::ocr::spawn_indexer(store.clone(), engine, ctx.clone())
            {
                eprintln!("the picture reader could not start: {e}");
            }
            // Scripts reach the running app through the control channel (#233); not in a check
            // picture, whose data is sample data.
            let (link, failed) = crate::control::start(&store, &ctx);
            app.control = link;
            if let Some(e) = failed {
                app.toasts.error(
                    &ctx,
                    crate::i18n::t(
                        "Couldn't open the channel for clipcraft-cli. Scripts can't reach ClipCraft until you restart it.",
                    ),
                    Some(e.to_string()),
                );
            }
            if let Err(e) = crate::monitor::spawn(store, ctx.clone()) {
                app.clipboard_watcher_failed(&ctx, &e);
            }
            app.install_hotkeys(&ctx);
            crate::shortcuts::install(&ctx);
            crate::tray::install_handlers(app.window.pending_tray.clone(), ctx.clone());
            if settings.show_tray {
                app.ensure_tray();
            }
            let hidden = start_hidden || (settings.start_in_tray && app.window.tray.is_some());
            if hidden {
                app.hide_window(&ctx);
            }
            app.splash = crate::splash::Splash::new(crate::splash::Eligibility {
                hidden_start: hidden,
                screenshot: false,
                after_update: crate::startup::after_update(),
                setting_on: settings.show_splash,
            });
        }
        app
    }

    /// The clipboard watcher thread would not start (#280): nothing new gets saved, so say it in
    /// an error toast with the system's words, and in the log, instead of looking as if all is
    /// well.
    pub(crate) fn clipboard_watcher_failed(&mut self, ctx: &egui::Context, err: &std::io::Error) {
        eprintln!("the clipboard watcher could not start: {err}");
        self.toasts.show(
            ctx,
            crate::toast::ToastKind::Error,
            crate::i18n::t(
                "Couldn't start watching the clipboard. New copies won't be saved until you restart ClipCraft.",
            ),
            Some(err.to_string()),
        );
    }

    /// Clear the history now, or ask first when Settings says so.
    pub(crate) fn request_clear(&mut self, ctx: &egui::Context) {
        if self.store.lock_or_recover().settings.confirm_clear {
            self.dialogs.confirm_clear = true;
            self.tab = Tab::History;
            self.show_full(ctx);
        } else {
            self.clear_history(true);
            self.toasts
                .success(ctx, crate::i18n::t("History cleared (pinned items kept)"));
        }
    }

    /// Clear the history (and the system clipboard too, if Settings says so). In practice mode
    /// it clears the practice store, and never the system clipboard (docs/specs/tours.md §4.3).
    pub(crate) fn clear_history(&mut self, keep_pinned: bool) {
        // "This can't be undone": a deletion from just before can't come back either.
        self.toasts.undo = None;
        let wipe = {
            let mut s = self.store.lock_or_recover();
            s.clear(keep_pinned);
            s.settings.clear_system_clipboard
        };
        self.tours
            .observe(crate::tours::TourEvent::Cleared { keep_pinned });
        if wipe && !self.practising() {
            self.clipboard.writes += 1;
            if let Some(cb) = &mut self.clipboard.system {
                let _ = cb.clear();
            }
            self.store.lock_or_recover().last_seen = 0;
        }
    }

    /// Save (and clear first if "Clear history when ClipCraft quits" is on). Practice mode is
    /// left first, keeping the tour's place, so what is cleared and saved is the real store.
    pub(crate) fn before_quit(&mut self) {
        if self.practising() {
            self.leave_practice_keeping_place();
        }
        // A Real tour (settings, the tray) keeps its place too, and whatever settings the person
        // changed in it are kept and saved as any change is (docs/specs/tours.md §4.5, §4.6).
        self.keep_real_tours_place();
        if self.screenshot.is_some() {
            return;
        }
        // A staged update nobody restarted into goes (a restart's helper still needs its own).
        crate::update_install::forget_unused(&self.install, &crate::update_install::System);
        // The channel's file goes with the app (a crash leaves it; the next start finds out).
        crate::control::cleanup();
        // Before a clear on quit takes the temporary items with it.
        self.wipe_clipboard_on_quit();
        // Their notifications go with them (#364).
        self.withdraw_temporary_notices();
        {
            let mut s = self.store.lock_or_recover();
            if s.settings.clear_on_quit {
                s.clear(true);
            }
            // Old copies of changed or deleted rows don't stay behind in history.db's log.
            s.request_scrub(crate::db::Scrub::Checkpoint);
        }
        // Written here, before returning (so before the app exits), with the store unlocked: a
        // save the save thread is writing finishes first, and one still waiting is skipped.
        // Nothing can be shown any more; the save has logged what failed.
        if let Err(e) = crate::save::save_now(&self.store) {
            eprintln!("quitting with unsaved changes: {e}");
        }
    }

    /// On quit (and "Restart to update"): a secret or temporary item still on the clipboard
    /// would never be wiped once ClipCraft is gone, so it is wiped now (when "Also wipe them
    /// from the clipboard" is on; see `Store::quit_wipes`).
    fn wipe_clipboard_on_quit(&mut self) {
        if self.practising() {
            return;
        }
        // A paste queue's item does not stay on the clipboard after ClipCraft quits.
        self.clear_queue_clipboard();
        let hashes = self.store.lock_or_recover().quit_wipes();
        if hashes.is_empty() {
            return;
        }
        if let Some(cb) = &mut self.clipboard.system
            && let Ok(t) = cb.get_text()
            && hashes.contains(&hash_text(&t))
        {
            self.clipboard.writes += 1;
            let _ = cb.clear();
        }
    }

    /// Delete a history item, whichever way it was asked for, and offer "Undo" for a few seconds.
    pub(crate) fn delete_clip(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock_or_recover().take_clip(id);
        self.history.reveal.remove(&id);
        if let Some(d) = taken {
            self.offer_undo(ctx, crate::undo::Deleted::Clip(d));
            self.tours.observe(crate::tours::TourEvent::Deleted(
                crate::tours::ItemKind::Clip,
            ));
        }
    }

    /// Delete several history items at once and offer one "Undo" for all of them (#223). One
    /// item is deleted as before. A screen reader hears how many went.
    pub(crate) fn delete_clips(&mut self, ctx: &egui::Context, ids: &[u64]) {
        if let [one] = ids {
            self.delete_clip(ctx, *one);
            return;
        }
        let mut taken = self.store.lock_or_recover().take_clips(ids);
        for id in ids {
            self.history.reveal.remove(id);
        }
        self.history.picks.clear();
        // The delete says its own words; the picks going away need not be told as well.
        self.history.announced.clear();
        let n = taken.len();
        let deleted = match taken.pop() {
            None => return,
            Some(one) if n == 1 => crate::undo::Deleted::Clip(one),
            Some(last) => {
                taken.push(last);
                crate::undo::Deleted::Clips(taken)
            }
        };
        self.offer_undo(ctx, deleted);
        self.tours.observe(crate::tours::TourEvent::Deleted(
            crate::tours::ItemKind::Clip,
        ));
        crate::widgets::announce(ctx, crate::i18n::tf("{} items deleted", &[&n]));
    }

    /// Delete a snippet (after it was confirmed) and offer "Undo" for a few seconds.
    pub(crate) fn delete_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock_or_recover().take_snippet(id);
        self.snippets.confirm_delete_snippet = None;
        if let Some(d) = taken {
            let hotkey = d.has_hotkey();
            self.offer_undo(ctx, crate::undo::Deleted::Snippet(d));
            self.tours.observe(crate::tours::TourEvent::Deleted(
                crate::tours::ItemKind::Snippet,
            ));
            if hotkey {
                self.apply_hotkeys();
            }
        }
    }

    /// Delete several snippets at once (after one confirmation) and offer one "Undo" for all
    /// of them (#248).
    pub(crate) fn delete_snippets(&mut self, ctx: &egui::Context, ids: &[u64]) {
        let mut taken = self.store.lock_or_recover().take_snippets(ids);
        self.snippets.confirm_delete_snippet = None;
        self.snippets.confirm_delete_multi = false;
        self.snippets.picks.clear();
        let n = taken.len();
        let deleted = match taken.pop() {
            None => return,
            Some(one) if n == 1 => crate::undo::Deleted::Snippet(one),
            Some(last) => {
                taken.push(last);
                crate::undo::Deleted::Snippets(taken)
            }
        };
        let hotkey = match &deleted {
            crate::undo::Deleted::Snippets(all) => {
                all.iter().any(crate::undo::DeletedSnippet::has_hotkey)
            }
            crate::undo::Deleted::Snippet(d) => d.has_hotkey(),
            crate::undo::Deleted::Clip(_)
            | crate::undo::Deleted::Clips(_)
            | crate::undo::Deleted::MovedPins(_)
            | crate::undo::Deleted::Edited(_)
            | crate::undo::Deleted::Ai(_)
            | crate::undo::Deleted::Duplicated(_)
            | crate::undo::Deleted::Moved(_) => false,
        };
        self.offer_undo(ctx, deleted);
        self.tours.observe(crate::tours::TourEvent::Deleted(
            crate::tours::ItemKind::Snippet,
        ));
        crate::widgets::announce(ctx, crate::i18n::tf("{} snippets deleted", &[&n]));
        if hotkey {
            self.apply_hotkeys();
        }
    }

    /// Duplicate a snippet (#402): the copy goes right after it, in the same folder, is selected
    /// and in view, and one Undo takes it away.
    pub(crate) fn duplicate_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let made = self.store.lock_or_recover().duplicate_snippet(id);
        let Some(d) = made else {
            self.toasts
                .error(ctx, crate::i18n::t("Couldn't duplicate the snippet."), None);
            return;
        };
        self.snippets.sel_snippet = Some(d.id());
        self.snippets.picks.clear();
        self.shell.scroll_to_sel = true;
        crate::widgets::announce(ctx, crate::i18n::tf("Duplicated “{}”", &[&d.title]));
        self.offer_undo(ctx, crate::undo::Deleted::Duplicated(d));
    }

    /// Move snippets inside their folder (a drag, ⌥↑ ⌥↓, or the right-click menu), one Undo for
    /// the move (#249). Says "Moved to position 3 of 12" to a screen reader. Returns whether
    /// anything moved.
    pub(crate) fn reorder_snippets(
        &mut self,
        ctx: &egui::Context,
        folder: u64,
        ids: &[u64],
        to: crate::reorder::MoveTo,
    ) -> bool {
        let moved = self
            .store
            .lock_or_recover()
            .reorder_snippets(folder, ids, to);
        let Some(m) = moved else {
            return false;
        };
        let place = {
            let s = self.store.lock_or_recover();
            s.folders.iter().find(|f| f.id == folder).and_then(|f| {
                let at = f.snippets.iter().position(|x| ids.contains(&x.id))?;
                Some((at + 1, f.snippets.len()))
            })
        };
        self.offer_undo(ctx, crate::undo::Deleted::Moved(m));
        if let Some((at, of)) = place {
            crate::widgets::announce(
                ctx,
                crate::i18n::tf("Moved to position {} of {}", &[&at, &of]),
            );
        }
        true
    }

    /// Move snippets to the end of another folder, with one Undo (#249).
    pub(crate) fn move_snippets_to_folder(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        to: u64,
    ) -> bool {
        let (moved, name) = {
            let mut s = self.store.lock_or_recover();
            let name = crate::folder_tree::pick_label(&s.folders, to);
            (s.move_snippets_to_folder(ids, to), name)
        };
        let Some(m) = moved else {
            return false;
        };
        self.offer_undo(ctx, crate::undo::Deleted::Moved(m));
        crate::widgets::announce(ctx, crate::i18n::tf("Moved to folder {}", &[&name]));
        true
    }

    pub(crate) fn offer_undo(&mut self, ctx: &egui::Context, deleted: crate::undo::Deleted) {
        // Only the last deletion can be undone; an older one is final now.
        let undo = crate::undo::Undo::new(
            deleted,
            ctx.input(|i| i.time),
            &self.store.lock_or_recover(),
        );
        self.toasts.undo = Some(undo);
        // The undo toast takes the place of whatever toast was showing.
        self.toasts.current = None;
    }

    /// Is "Undo" still offered? Not after its 5 s, and never once the history was cleared.
    pub(crate) fn undo_open(&self, ctx: &egui::Context) -> bool {
        self.toasts
            .undo
            .as_ref()
            .is_some_and(|u| self.undo_open_for(u, ctx))
    }

    fn undo_open_for(&self, u: &crate::undo::Undo, ctx: &egui::Context) -> bool {
        u.open(ctx.input(|i| i.time), &self.store.lock_or_recover())
    }

    /// Bring the last deleted item or snippet back, as it was.
    pub(crate) fn undo_delete(&mut self, ctx: &egui::Context) {
        let Some(u) = self.toasts.undo.take() else {
            return;
        };
        if !self.undo_open_for(&u, ctx) {
            return;
        }
        let back = match u.deleted {
            crate::undo::Deleted::Duplicated(d) => {
                let ok = self.store.lock_or_recover().undo_duplicate(&d);
                if self.snippets.sel_snippet == Some(d.id()) {
                    self.snippets.sel_snippet = None;
                }
                if ok {
                    // Not "Restored": the copy was taken away.
                    self.toasts.success(ctx, crate::i18n::t("Copy removed"));
                } else {
                    self.toasts
                        .error(ctx, crate::i18n::t("Couldn't bring it back."), None);
                }
                return;
            }
            crate::undo::Deleted::Moved(m) => {
                let first = m.first_id();
                let ok = self.store.lock_or_recover().undo_move(m);
                if ok {
                    if let Some(id) = first {
                        self.snippets.sel_snippet = Some(id);
                    }
                    self.snippets.picks.clear();
                    self.shell.scroll_to_sel = true;
                }
                ok
            }
            crate::undo::Deleted::Snippets(all) => {
                let first = all.first().map(|d| (d.id(), d.folder_id()));
                let hotkey = all.iter().any(crate::undo::DeletedSnippet::has_hotkey);
                let n = self.store.lock_or_recover().restore_snippets(all);
                if let Some((id, folder)) = first
                    && n > 0
                {
                    self.snippets.sel_snippet = Some(id);
                    self.snippets.picks.clear();
                    if !self.snippets.all {
                        self.snippets.sel_folder = Some(folder);
                    }
                    self.shell.scroll_to_sel = true;
                    if hotkey {
                        self.apply_hotkeys();
                    }
                    crate::widgets::announce(ctx, crate::i18n::tf("{} snippets restored", &[&n]));
                }
                n > 0
            }
            crate::undo::Deleted::MovedPins(m) => {
                let first = m.first_id();
                let ok = self.store.lock_or_recover().undo_move_pins(m);
                if ok {
                    self.history.selected = Some(first);
                    self.history.picks.clear();
                    self.shell.scroll_to_sel = true;
                }
                ok
            }
            crate::undo::Deleted::Ai(change) => {
                // A deletion that took a snippet with a global shortcut gives it back.
                let hotkey = change.has_hotkey();
                let ok = self.store.lock_or_recover().undo_ai_change(change);
                if ok && hotkey {
                    self.apply_hotkeys();
                }
                ok
            }
            crate::undo::Deleted::Edited(e) => {
                let id = e.id();
                let ok = self.store.lock_or_recover().undo_edit(e);
                if ok {
                    self.history.selected = Some(id);
                }
                ok
            }
            crate::undo::Deleted::Clips(all) => {
                let first = all.first().map(crate::undo::DeletedClip::id);
                let n = self.store.lock_or_recover().restore_clips(all);
                if let Some(id) = first
                    && n > 0
                {
                    self.history.selected = Some(id);
                    self.history.picks.clear();
                    self.shell.scroll_to_sel = true;
                    crate::widgets::announce(ctx, crate::i18n::tf("{} items restored", &[&n]));
                }
                n > 0
            }
            crate::undo::Deleted::Clip(d) => {
                let id = d.id();
                let ok = self.store.lock_or_recover().restore_clip(d);
                if ok {
                    self.history.selected = Some(id);
                    self.shell.scroll_to_sel = true;
                }
                ok
            }
            crate::undo::Deleted::Snippet(d) => {
                let (id, folder, hotkey) = (d.id(), d.folder_id(), d.has_hotkey());
                let ok = self.store.lock_or_recover().restore_snippet(d);
                if ok {
                    self.snippets.sel_snippet = Some(id);
                    if !self.snippets.all {
                        self.snippets.sel_folder = Some(folder);
                    }
                    self.shell.scroll_to_sel = true;
                    if hotkey {
                        self.apply_hotkeys();
                    }
                }
                ok
            }
        };
        if back {
            self.tours.observe(crate::tours::TourEvent::Undone);
            self.toasts.success(ctx, crate::i18n::t("Restored"));
        } else {
            self.toasts
                .error(ctx, crate::i18n::t("Couldn't bring it back."), None);
        }
    }

    /// ⌘Z (Ctrl+Z) while "Undo" is offered, unless the person is editing text.
    pub(crate) fn undo_keys(&mut self, ctx: &egui::Context) {
        if !self.undo_open(ctx) || self.recorder.key.is_some() || self.dialog_open() {
            return;
        }
        // On the Shortcuts page, ⌘Z takes back the page's own last change first.
        if self.tab == Tab::Settings
            && self.settings.section == crate::settings_ui::Section::Shortcuts
            && !self.keys.editor.undo.is_empty()
        {
            return;
        }
        let (search_focused, search) = match (&self.popup.open, self.tab) {
            (Some(pp), _) => (
                ctx.memory(|m| m.has_focus(crate::popup::popup_search_id())),
                pp.search.as_str(),
            ),
            (None, Tab::Snippets) => (
                ctx.memory(|m| m.has_focus(crate::snippets_ui::snippet_search_id())),
                self.snippets.search.as_str(),
            ),
            (None, _) => (
                ctx.memory(|m| m.has_focus(history_search_id())),
                self.history.search.as_str(),
            ),
        };
        if !list_may_take_edit_keys(ctx.text_edit_focused(), search_focused, search) {
            return;
        }
        if ctx.input_mut(|i| crate::keymap::take_in(i, "window.undo_delete", false)) {
            self.undo_delete(ctx);
        }
    }

    /// Show a saved secret's value (it is masked again after `REVEAL_SECS`), or hide it.
    pub(crate) fn toggle_secret_shown(&mut self, ctx: &egui::Context, id: u64) {
        if self
            .secrets
            .revealed
            .as_ref()
            .is_some_and(|(x, _)| *x == id)
        {
            self.secrets.revealed = None;
            return;
        }
        let v = crate::store::read_secret_in(&self.store, id);
        match v {
            Ok(v) => {
                self.secrets.revealed = Some((id, v));
                self.secrets.shown_at = ctx.input(|i| i.time);
                self.tours.observe(crate::tours::TourEvent::Revealed(id));
            }
            Err(e) => self.toasts.error(
                ctx,
                crate::i18n::t("Couldn't read this secret from the system vault."),
                Some(e.to_string()),
            ),
        }
    }

    /// Mask every shown secret and hidden item again.
    pub(crate) fn mask_all(&mut self) {
        self.secrets.revealed = None;
        self.history.reveal.clear();
    }

    /// While the window stays hidden, free the pictures and app icons it held, in egui and on the
    /// GPU (#348). eframe keeps calling `logic` for a hidden window but paints nothing, so the
    /// GPU textures are freed here, straight through the renderer, instead of waiting for a
    /// frame that does not come.
    fn evict_media_while_hidden(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if self.screenshot.is_some() {
            return;
        }
        let ids = self.media.evict_if_hidden(std::time::Instant::now());
        if self.media.eviction_pending() {
            // Look again shortly: a window that is only idle draws that frame and stays as it is.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                crate::views::EVICT_CONFIRM_SECS,
            ));
        }
        if ids.is_empty() {
            return;
        }
        if let Some(state) = frame.wgpu_render_state() {
            let mut renderer = state.renderer.write();
            for id in &ids {
                renderer.free_texture(id);
            }
        }
    }

    /// Mask what was shown once its time is up, or when the window loses the focus to another app.
    fn expire_reveals(&mut self, ctx: &egui::Context) {
        if self.secrets.revealed.is_none() && self.history.reveal.is_empty() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.screenshot.is_none() && ctx.input(|i| i.viewport().focused) == Some(false) {
            self.mask_all();
            return;
        }
        if self.secrets.revealed.is_some() && reveal_over(self.secrets.shown_at, now) {
            self.secrets.revealed = None;
        }
        self.history
            .reveal
            .retain(|_, shown_at| !reveal_over(*shown_at, now));
        if self.secrets.revealed.is_some() || !self.history.reveal.is_empty() {
            // Keep the countdown ring moving, and wake up to mask in time.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Put `text` on the system clipboard. Never in practice mode (docs/specs/tours.md §4.3):
    /// `pick` doesn't get here then, and this says no, quietly, in case something else does.
    /// `conceal` (secrets and sensitive items) marks the copy so other clipboard managers, the
    /// system's clipboard history and clipboard sync leave it alone.
    pub(crate) fn set_clipboard_text(&mut self, text: &str, conceal: bool) -> bool {
        self.set_clipboard_text_rich(text, conceal, None)
    }

    /// `set_clipboard_text`, with the formatting that goes with the text (#220). If the system
    /// won't take the formatting, the text alone is put there.
    pub(crate) fn set_clipboard_text_rich(
        &mut self,
        text: &str,
        conceal: bool,
        rich: Option<&clipcraft_model::Rich>,
    ) -> bool {
        if self.practising() {
            return false;
        }
        self.clipboard.writes += 1;
        // A secret's text is not kept here: only that it was put there, and concealed.
        self.clipboard.placed = Some(if conceal {
            crate::own_paste::Placed::Concealed
        } else {
            crate::own_paste::Placed::Text(text.to_string())
        });
        #[cfg(test)]
        {
            self.clipboard.last_text = Some(text.to_string());
            self.clipboard.last_rich = rich.cloned();
        }
        let Some(cb) = &mut self.clipboard.system else {
            return self.screenshot.is_some();
        };
        // Seen before it lands, so the watcher never takes our own copy for a new one.
        let h = hash_text(text);
        let before = std::mem::replace(&mut self.store.lock_or_recover().last_seen, h);
        let ok = if conceal {
            crate::platform::set_concealed_text(cb, text)
        } else if let Some(r) = rich {
            crate::clip_rich::write(cb, text, r) || cb.set_text(text.to_string()).is_ok()
        } else {
            cb.set_text(text.to_string()).is_ok()
        };
        let mut s = self.store.lock_or_recover();
        if ok {
            // Again after it lands: the watcher may have read the old clipboard in between and
            // remembered that instead, and would then take our copy for a new one.
            s.last_seen = h;
        } else if s.last_seen == h {
            // Nothing landed: put back what was seen, unless the watcher has moved on since.
            s.last_seen = before;
        }
        ok
    }

    /// Put a picture on the system clipboard, and remember it as seen so it isn't recorded as
    /// a new copy. Never in practice mode, like `set_clipboard_text`.
    pub(crate) fn set_clipboard_image(&mut self, img: &(usize, usize, Vec<u8>)) -> bool {
        if self.practising() {
            return false;
        }
        self.clipboard.writes += 1;
        self.clipboard.placed = Some(crate::own_paste::Placed::Picture);
        let Some(cb) = &mut self.clipboard.system else {
            return self.screenshot.is_some();
        };
        let data = arboard::ImageData {
            width: img.0,
            height: img.1,
            bytes: std::borrow::Cow::Owned(img.2.clone()),
        };
        let ok = cb.set_image(data).is_ok();
        if let Ok(back) = cb.get_image() {
            self.store.lock_or_recover().last_seen =
                hash_image(back.width, back.height, &back.bytes);
        }
        ok
    }

    /// Put the files of a Files item on the system clipboard as a file list, so pasting into a
    /// file manager copies them (#221). The files are looked at now, because the person used the
    /// item: those still there go as the list; when none is, or the system won't take a list
    /// (a Wayland session without the protocol), their paths go as text and a toast says so.
    /// Seen before it lands, like every write, so the watcher never takes it for a new copy.
    /// Never in practice mode.
    pub(crate) fn set_clipboard_files(&mut self, ctx: &egui::Context, paths: &[String]) -> bool {
        use clipcraft_model::files::{Paste, paste_payload};
        if self.practising() {
            return false;
        }
        let t = crate::i18n::t;
        let payload = paste_payload(paths, |p| std::path::Path::new(p).exists());
        let (found, missing) = match payload {
            Paste::Text(text) => {
                self.toasts.info(
                    ctx,
                    t("Those files are no longer there: their paths were copied as text"),
                );
                return self.set_clipboard_text(&text, false);
            }
            Paste::Files { found, missing } => (found, missing),
        };
        self.clipboard.writes += 1;
        #[cfg(test)]
        {
            self.clipboard.last_files = Some(found.clone());
        }
        let Some(cb) = &mut self.clipboard.system else {
            return self.screenshot.is_some();
        };
        let ok = cb.set().file_list(&found).is_ok();
        if ok {
            // What the clipboard now holds, as the watcher will read it back.
            let seen = match cb.get().file_list() {
                Ok(back) => crate::monitor::files_hash(&back),
                Err(_) => crate::store::hash_files(&found),
            };
            self.store.lock_or_recover().last_seen = seen;
            if missing > 0 {
                self.toasts.info(
                    ctx,
                    crate::i18n::tf(
                        "{} of the files are no longer there and were left out",
                        &[&missing],
                    ),
                );
            }
            return true;
        }
        self.toasts.info(
            ctx,
            t("Your system took no file list: their paths were copied as text"),
        );
        self.set_clipboard_text(&clipcraft_model::files::as_text(&found), false)
    }

    /// Put a history item back on the clipboard, and optionally paste it.
    /// In a chosen form (#220): with its formatting or as plain text (`Format::Default`: as
    /// Settings says).
    pub(crate) fn use_clip_as(&mut self, ctx: &egui::Context, id: u64, paste: bool, fmt: Format) {
        self.history.flash = Some((id, ctx.input(|i| i.time)));
        if self.put_clip_as(ctx, id, fmt) {
            self.after_use(ctx, paste, 0);
        }
    }

    /// Put a history item on the clipboard, without pasting it or saying anything: the part of
    /// `use_clip` the paste queue (#257) shares. A saved secret goes the way `put_secret` says.
    /// False when the item is gone or the clipboard refused it (a toast says so, if the
    /// clipboard did).
    pub(crate) fn put_clip(&mut self, ctx: &egui::Context, id: u64) -> bool {
        self.put_clip_as(ctx, id, Format::Default)
    }

    /// `put_clip` in a chosen form (#220). The formatting is cloned out of the store with the
    /// item (it is shared, not copied) and written with the store unlocked.
    pub(crate) fn put_clip_as(&mut self, ctx: &egui::Context, id: u64, fmt: Format) -> bool {
        let (data, img, sensitive, rich) = {
            let mut s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id).cloned() else {
                return false;
            };
            let img = if c.is_image() { s.image(id) } else { None };
            let rich = fmt.rich_for(&c, s.settings.paste_formatting).cloned();
            (c.data, img, c.sensitive.is_some(), rich)
        };
        let ok = match &data {
            ClipData::Secret { secret_id } => return self.put_secret(ctx, *secret_id),
            ClipData::Files { paths } => {
                // Used first: it marks the item's own hash as seen, and the write below marks
                // what the clipboard really holds (a link in a path changes it), which wins.
                self.store.lock_or_recover().mark_used(id);
                let ok = self.set_clipboard_files(ctx, paths);
                // Also when only the paths could go as text: files are never put into a field.
                self.clipboard.placed = Some(crate::own_paste::Placed::Files);
                ok
            }
            ClipData::Text(t) => {
                let ok = self.set_clipboard_text_rich(t, sensitive, rich.as_ref());
                self.store.lock_or_recover().mark_used(id);
                ok
            }
            ClipData::Image { .. } => match img {
                Some(img) => {
                    let ok = self.set_clipboard_image(&img);
                    self.store.lock_or_recover().mark_used(id);
                    ok
                }
                None => self.screenshot.is_some(),
            },
        };
        if !ok {
            self.toasts.clipboard_error(ctx);
        }
        ok
    }

    /// Copy a saved secret (and paste it if asked). The clipboard is wiped again after the
    /// temporary time, and the copy never enters the history.
    pub(crate) fn use_secret(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        if self.put_secret(ctx, id) {
            self.after_use(ctx, paste, 0);
        }
    }

    /// Put a saved secret on the clipboard, marked private, and schedule the wipe. The copy
    /// never enters the history. False (with a toast) when the vault or the clipboard failed.
    pub(crate) fn put_secret(&mut self, ctx: &egui::Context, id: u64) -> bool {
        let value = crate::store::use_secret_in(&self.store, id);
        match value {
            Ok(v) => {
                if self.set_clipboard_text(&v, true) {
                    let mut s = self.store.lock_or_recover();
                    if s.settings.clear_clipboard_on_expire {
                        let at = now_secs() + s.settings.sensitive_ttl_secs as u64;
                        s.clipboard_wipes.push((hash_text(&v), at));
                    }
                    true
                } else {
                    self.toasts.clipboard_error(ctx);
                    false
                }
            }
            Err(e) => {
                self.toasts.error(
                    ctx,
                    crate::i18n::t("Couldn't read this secret from the system vault."),
                    Some(e.to_string()),
                );
                false
            }
        }
    }

    /// The one way every screen uses an item (see `How`).
    pub(crate) fn pick(&mut self, ctx: &egui::Context, item: Pick, how: How) {
        self.pick_as(ctx, item, how, Format::Default);
    }

    /// `pick` with a chosen form of the text (#220); only a History item has one.
    pub(crate) fn pick_as(&mut self, ctx: &egui::Context, item: Pick, how: How, fmt: Format) {
        // Taken first, so it never outlives this pick (practice mode returns early).
        let then_delete = std::mem::take(&mut self.history.then_delete);
        // Practice mode only pretends: no clipboard, no key press (docs/specs/tours.md §4.3).
        if self.practising() {
            return self.practice_pick(ctx, item, how);
        }
        let paste = match how {
            How::Use => self.store.lock_or_recover().settings.auto_paste,
            How::CopyOnly => false,
            How::Paste => true,
        };
        match item {
            Pick::Clip(id) => match self.snippet_to_use(id, fmt) {
                // An item pasted from a snippet acts as the snippet as it is now (#373).
                Some(sid) => {
                    self.history.flash = Some((id, ctx.input(|i| i.time)));
                    self.use_snippet_id_keeping(ctx, sid, paste, !then_delete);
                }
                None => self.use_clip_as(ctx, id, paste, fmt),
            },
            Pick::Snippet(id) => self.use_snippet_id(ctx, id, paste),
            Pick::Secret(id) => self.use_secret(ctx, id, paste),
        }
        // A snippet that asks for something (`{ask:...}`) waits for its answers: the pop-up
        // stays as it is under the sheet, and the sheet finishes the job (`ask_ui`).
        if self.dialogs.ask.is_some() {
            return;
        }
        // From the pop-up (a row, a key or its detail panel): make sure it is out of the way
        // (pasting already stepped aside, so it lands in the app you were using), then put the
        // full window back behind the scenes.
        if self.popup.open.is_some() {
            // A snippet whose `{selection}` is still being read (#375) pastes when it is known:
            // until then nothing has stepped aside, and the pop-up would turn into the full
            // window on screen for as long as the other app takes to answer.
            if !paste || self.clipboard.selection.busy() {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        }
    }

    /// The snippet that history item `id` stands for, when using the item should use the
    /// snippet instead (#373): the item points to a snippet that still exists, and the person
    /// asked for the item's own form (not "as plain text" and the like, which are about the
    /// stored text).
    fn snippet_to_use(&self, id: u64, fmt: Format) -> Option<u64> {
        if fmt != Format::Default {
            return None;
        }
        let s = self.store.lock_or_recover();
        let c = s.clips.iter().find(|c| c.id == id)?;
        s.linked_snippet(c).map(|sn| sn.id)
    }

    /// Use a snippet by id: text (with placeholders filled) or a picture.
    pub(crate) fn use_snippet_id(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        self.use_snippet_id_keeping(ctx, id, paste, true);
    }

    /// [`ShelfApp::use_snippet_id`]; `keep`: the paste may be kept in the history (#373), which
    /// "Paste and delete" on the snippet's own item does not want.
    fn use_snippet_id_keeping(&mut self, ctx: &egui::Context, id: u64, paste: bool, keep: bool) {
        let (content, image) = {
            let mut s = self.store.lock_or_recover();
            let found = s
                .snippet(id)
                .map(|(_, sn)| (sn.content.clone(), sn.image.is_some()));
            let Some((content, is_image)) = found else {
                return;
            };
            for f in &mut s.folders {
                if let Some(sn) = f.snippets.iter_mut().find(|x| x.id == id) {
                    sn.uses += 1;
                }
            }
            s.dirty = true;
            let img = if is_image { s.image(id) } else { None };
            (
                content,
                img.map(|i| (is_image, i)).or(if is_image {
                    None
                } else {
                    Some((false, std::sync::Arc::new((0, 0, Vec::new()))))
                }),
            )
        };
        match image {
            Some((true, img)) => {
                if self.set_clipboard_image(&img) {
                    if keep {
                        self.store.lock_or_recover().record_snippet_image(id, &img);
                    }
                    self.after_use(ctx, paste, 0);
                } else {
                    self.toasts.clipboard_error(ctx);
                }
            }
            Some((false, _)) => self.use_snippet(ctx, id, &content, paste, None, keep),
            None => self.toasts.error(
                ctx,
                crate::i18n::t("That picture is missing from ClipCraft's files."),
                None,
            ),
        }
    }

    /// The link actions on a History item (#222). Nothing for an item that is not a link, is
    /// hidden, or has a user name or password in its address. Never in practice mode, which
    /// opens nothing and copies nothing. From the pop-up it steps aside afterwards, as a pick does.
    pub(crate) fn use_link(&mut self, ctx: &egui::Context, id: u64, act: LinkAction) {
        if self.practising() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Practice: nothing was opened or copied"),
            );
            return;
        }
        let (text, hide) = {
            let s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id) else {
                return;
            };
            let Some(t) = c.text() else {
                return;
            };
            if !clipcraft_text::link::offers_actions(t, c.sensitive.is_some()) {
                return;
            }
            (t.trim().to_string(), s.settings.hide_after_use)
        };
        let t = crate::i18n::t;
        match act {
            LinkAction::Open => {
                if !platform::open_link(&text) {
                    self.toasts.error(ctx, t("Couldn't open the link"), None);
                    return;
                }
            }
            LinkAction::CopyClean | LinkAction::CopyMarkdown => {
                let (copy, said) = if act == LinkAction::CopyClean {
                    let clean = clipcraft_text::link::clean(&text);
                    let said = if clean == text {
                        t("Nothing to remove: copied as it is")
                    } else {
                        t("Copied without tracking")
                    };
                    (clean, said)
                } else {
                    let md = clipcraft_text::link::markdown(&text).unwrap_or_else(|| text.clone());
                    (md, t("Copied as a Markdown link"))
                };
                if !self.set_clipboard_text(&copy, false) {
                    self.toasts.clipboard_error(ctx);
                    return;
                }
                self.toasts.success(ctx, said);
            }
        }
        // Out of the way, as after a pick: the pop-up always, the window when it hides on use
        // (opening the link brings the browser forward by itself).
        if self.popup.open.is_some() {
            self.hide_window(ctx);
            self.restore_full_layout(ctx);
        } else if hide && act != LinkAction::Open && self.screenshot.is_none() {
            self.hide_window(ctx);
        }
    }

    /// Copy or paste a colour item written as HEX, RGB or HSL (#219). Nothing for an item that
    /// is not one colour (as Settings → Content types reads it) or is hidden. `paste` writes it to the
    /// app in front, like Paste does; otherwise it only goes to the clipboard. The item itself
    /// is never changed. Never in practice mode.
    pub(crate) fn use_color(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        fmt: clipcraft_color::Format,
        paste: bool,
    ) {
        if self.practising() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Practice: nothing was opened or copied"),
            );
            return;
        }
        let (out, hide) = {
            let s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id) else {
                return;
            };
            if c.sensitive.is_some() {
                return;
            }
            let Some(col) = c
                .text()
                .and_then(|t| clipcraft_color::parse(t, s.settings.color_options()))
            else {
                return;
            };
            (fmt.write(col), s.settings.hide_after_use)
        };
        if !self.set_clipboard_text(&out, false) {
            self.toasts.clipboard_error(ctx);
            return;
        }
        if paste {
            self.after_use(ctx, true, 0);
        } else {
            self.toasts
                .success(ctx, crate::i18n::tf("Copied as {}", &[&fmt.label()]));
        }
        // Out of the way, as after a pick: the pop-up always, the window when it hides on use.
        if self.popup.open.is_some() {
            if !paste {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        } else if hide && !paste && self.screenshot.is_none() {
            self.hide_window(ctx);
        }
    }

    /// Copy one part of a smart detail (#226): an ISO time, a plain number, an address, a file
    /// name. Never the default action. Nothing in practice mode, which copies nothing.
    pub(crate) fn copy_smart(&mut self, ctx: &egui::Context, text: &str) {
        if self.practising() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Practice: nothing was opened or copied"),
            );
            return;
        }
        if !self.set_clipboard_text(text, false) {
            self.toasts.clipboard_error(ctx);
            return;
        }
        self.toasts.success(ctx, crate::i18n::t("Copied"));
        if self.store.lock_or_recover().settings.hide_after_use && self.screenshot.is_none() {
            self.hide_window(ctx);
        }
    }

    /// "Reveal" on a file path (#226): the one moment a copied path is looked at, because the
    /// person asked. The path is read again from the item, so only what the item says is shown.
    pub(crate) fn reveal_path(&mut self, ctx: &egui::Context, id: u64) {
        if self.practising() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Practice: nothing was opened or copied"),
            );
            return;
        }
        let full = {
            let s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id) else {
                return;
            };
            if c.sensitive.is_some() || !s.settings.smart_path {
                return;
            }
            let Some(p) = c.text().and_then(clipcraft_text::smart::path::parse) else {
                return;
            };
            p.full
        };
        let t = crate::i18n::t;
        let Some(path) =
            crate::smart_ui::expand_home(&full, crate::smart_ui::home_dir().as_deref())
        else {
            self.toasts
                .error(ctx, t("Couldn't find your home folder"), None);
            return;
        };
        match platform::reveal(&path) {
            platform::Reveal::Shown => {}
            platform::Reveal::Missing => {
                self.toasts
                    .info(ctx, t("There is no file or folder at that path"));
            }
            platform::Reveal::Failed => {
                self.toasts
                    .error(ctx, t("Couldn't show it in the file manager"), None);
            }
        }
    }

    /// "Copy minified" on a JSON item (#226): the same text without the blanks between its
    /// tokens. Nothing for a hidden item or a text that is not valid JSON.
    pub(crate) fn copy_minified(&mut self, ctx: &egui::Context, id: u64) {
        let min = {
            let s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id) else {
                return;
            };
            if c.sensitive.is_some() {
                return;
            }
            c.text().and_then(clipcraft_text::smart::json::minify)
        };
        if let Some(min) = min {
            self.copy_smart(ctx, &min);
        }
    }

    /// Use several snippets at once, joined in the order given with Settings' separator (#248).
    /// Each snippet fills its own placeholders (date, clipboard) like a single paste does.
    /// Pictures are left out and the toast says so. The joined text goes to the clipboard
    /// marked as seen, so the watcher never saves it; each snippet is kept as its own History
    /// item instead, as for one snippet (#373).
    pub(crate) fn use_snippets_joined(&mut self, ctx: &egui::Context, ids: &[u64], how: How) {
        self.use_snippets_joined_as(ctx, ids, how, None, None);
    }

    /// `use_snippets_joined`, with the joined text changed by a "Paste as" transform (#224)
    /// and with what was typed for the snippets' `{ask:...}` fields (#225). The snippets stay as
    /// they are; the placeholders are filled first. Without answers, snippets that ask open the
    /// sheet first (once for the whole paste, a label asked once).
    pub(crate) fn use_snippets_joined_as(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<&[(String, String)]>,
    ) {
        if self.practising() {
            if let Some(first) = ids.first() {
                self.practice_pick(ctx, Pick::Snippet(*first), how);
            }
            return;
        }
        let paste = match how {
            How::Use => self.store.lock_or_recover().settings.auto_paste,
            How::CopyOnly => false,
            How::Paste => true,
        };
        if answers.is_some() || !self.joined_asks(ids) {
            let uses_selection = {
                let s = self.store.lock_or_recover();
                ids.iter().any(|id| {
                    s.snippet(*id).is_some_and(|(_, sn)| {
                        sn.image.is_none() && crate::placeholders::uses_selection(&sn.content)
                    })
                })
            };
            if uses_selection
                && self.start_selection(
                    ctx,
                    crate::selection::Then::Joined {
                        ids: ids.to_vec(),
                        how,
                        transform,
                        answers: answers.map(<[_]>::to_vec),
                    },
                    paste,
                )
            {
                return;
            }
        }
        self.use_snippets_joined_filled(ctx, ids, how, transform, answers, None);
    }

    /// Whether any of these snippets has an `{ask:...}` field.
    fn joined_asks(&self, ids: &[u64]) -> bool {
        let s = self.store.lock_or_recover();
        ids.iter().any(|id| {
            s.snippet(*id).is_some_and(|(_, sn)| {
                sn.image.is_none() && !crate::placeholders::asks(&sn.content).is_empty()
            })
        })
    }

    /// `use_snippets_joined_as`, once `{selection}` is known (`None`: not read, or empty).
    pub(crate) fn use_snippets_joined_filled(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<&[(String, String)]>,
        selection: Option<&str>,
    ) {
        if self.practising() {
            return;
        }
        let paste = match how {
            How::Use => self.store.lock_or_recover().settings.auto_paste,
            How::CopyOnly => false,
            How::Paste => true,
        };
        let current = self.clipboard_text_now();
        let now = store::local_datetime(store::now_secs());
        let (parts, skipped, sep, cursor_on, used) = {
            let mut s = self.store.lock_or_recover();
            let sep = s.settings.join_separator;
            let cursor_on = s.settings.snippet_cursor;
            if answers.is_none() {
                let mut labels: Vec<String> = Vec::new();
                for id in ids {
                    let Some((_, sn)) = s.snippet(*id).filter(|(_, sn)| sn.image.is_none()) else {
                        continue;
                    };
                    for l in crate::placeholders::asks(&sn.content) {
                        if !labels.contains(&l) {
                            labels.push(l);
                        }
                    }
                }
                if !labels.is_empty() {
                    drop(s);
                    self.dialogs.ask = Some(crate::ask_ui::AskSheet::new(
                        labels,
                        crate::ask_ui::AskJob::Joined {
                            ids: ids.to_vec(),
                            how,
                            transform,
                        },
                        paste,
                    ));
                    return;
                }
            }
            let env = |clipboard| crate::placeholders::Env {
                clipboard,
                selection,
                now,
                answers: answers.unwrap_or(&[]),
            };
            let (mut parts, mut skipped) = (Vec::new(), 0usize);
            let mut used: Vec<u64> = Vec::new();
            for id in ids {
                let Some((_, sn)) = s.snippet(*id) else {
                    continue;
                };
                if sn.image.is_some() {
                    skipped += 1;
                    continue;
                }
                parts.push(crate::placeholders::expand(
                    &sn.content,
                    &env(current.as_deref()),
                ));
                used.push(*id);
                for f in &mut s.folders {
                    if let Some(sn) = f.snippets.iter_mut().find(|x| x.id == *id) {
                        sn.uses += 1;
                    }
                }
            }
            s.dirty = true;
            (parts, skipped, sep, cursor_on, used)
        };
        if parts.is_empty() {
            self.toasts.info(
                ctx,
                crate::i18n::t("Pictures can't be pasted together with text."),
            );
            return;
        }
        let texts: Vec<String> = parts.iter().map(|p| p.text.clone()).collect();
        let mut text = clipcraft_selection::join(&texts, sep);
        // The caret goes back to the first `{cursor}`, over what follows it in the joined text.
        let back = match parts.iter().position(|p| p.back.is_some()) {
            Some(i) if paste && cursor_on && transform.is_none() => {
                crate::placeholders::usable_back(
                    parts[i]
                        .back
                        .map(|b| crate::placeholders::back_in_joined(&texts, sep.text(), i, b)),
                )
            }
            _ => 0,
        };
        if let Some(t) = transform {
            text = t.apply(&text);
            let mut s = self.store.lock_or_recover();
            s.settings.last_transform = Some(t);
            s.touch();
        }
        if self.set_clipboard_text(&text, false) {
            // One history item per snippet, each with its own filled-in text and its link, so
            // that using it later acts as that snippet (a joined item could not point to one).
            // Last first, so the list reads in the order they were pasted. (#373)
            {
                let mut s = self.store.lock_or_recover();
                for (id, t) in used.iter().zip(&texts).rev() {
                    // Not one whose `{clipboard}` took in a text ClipCraft does not keep itself.
                    let may = s.snippet(*id).is_some_and(|(_, sn)| {
                        s.paste_may_be_kept(&sn.content, current.as_deref())
                    });
                    if may {
                        s.record_snippet_paste(*id, t.clone());
                    }
                }
            }
            self.after_use(ctx, paste, back);
            if skipped > 0 {
                self.toasts.info(
                    ctx,
                    crate::i18n::tf(
                        "{} picture left out: pictures can't be joined with text.",
                        &[&skipped],
                    ),
                );
            }
        } else {
            self.toasts.clipboard_error(ctx);
        }
        if self.popup.open.is_some() {
            if !paste {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        }
    }

    /// Paste or copy a snippet's text. A snippet with `{ask:...}` fields first opens the sheet
    /// that asks for them (`answers` is `None`); the sheet calls this again with the answers.
    pub(crate) fn use_snippet(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        paste: bool,
        answers: Option<&[(String, String)]>,
        keep: bool,
    ) {
        if answers.is_none() {
            let labels = crate::placeholders::asks(content);
            if !labels.is_empty() {
                self.dialogs.ask = Some(crate::ask_ui::AskSheet::new(
                    labels,
                    crate::ask_ui::AskJob::One {
                        id,
                        content: content.to_string(),
                        keep,
                    },
                    paste,
                ));
                return;
            }
        }
        // `{selection}` is read from the app in front, off this thread; the snippet goes on
        // when it is known (`selection::poll_selection`).
        if crate::placeholders::uses_selection(content) && self.own_field_active() {
            // From a field of ClipCraft's own window the other app is not the one to read:
            // `{selection}` is empty there, and the paste says so (#382).
            self.popup.own_selection_note = true;
        } else if crate::placeholders::uses_selection(content)
            && self.start_selection(
                ctx,
                crate::selection::Then::One {
                    id,
                    content: content.to_string(),
                    paste,
                    answers: answers.map(<[_]>::to_vec),
                    keep,
                },
                paste,
            )
        {
            return;
        }
        self.use_snippet_filled(ctx, id, content, paste, answers, keep, None);
    }

    /// The text on the system clipboard now, for `{clipboard}`.
    pub(crate) fn clipboard_text_now(&mut self) -> Option<String> {
        #[cfg(test)]
        if let Some(text) = &self.clipboard.holds {
            return Some(text.clone());
        }
        self.clipboard
            .system
            .as_mut()
            .and_then(|c| c.get_text().ok())
    }

    /// `use_snippet`, once `{selection}` is known (`None`: not read, or empty).
    #[allow(
        clippy::too_many_arguments,
        reason = "`use_snippet`'s arguments, and the selection read for it"
    )]
    pub(crate) fn use_snippet_filled(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        paste: bool,
        answers: Option<&[(String, String)]>,
        keep: bool,
        selection: Option<&str>,
    ) {
        let current = self.clipboard_text_now();
        let cursor_on = self.store.lock_or_recover().settings.snippet_cursor;
        let out = crate::turn::expand(
            content,
            current.as_deref(),
            selection,
            answers.unwrap_or(&[]),
        );
        // The caret moves only when the paste is made for you, and the setting allows it.
        let back = if paste && cursor_on {
            crate::placeholders::usable_back(out.back)
        } else {
            0
        };
        if self.set_clipboard_text(&out.text, false) {
            // On purpose, after the clipboard is set (which marks its text as seen, so the
            // watcher never saves ClipCraft's own copy, #374): the history keeps the paste as
            // an item that points to the snippet (#373).
            if keep {
                let mut s = self.store.lock_or_recover();
                // Not when its `{clipboard}` took in a text ClipCraft does not keep itself.
                if s.paste_may_be_kept(content, current.as_deref()) {
                    s.record_snippet_paste(id, out.text);
                }
            }
            self.after_use(ctx, paste, back);
        } else {
            self.toasts.clipboard_error(ctx);
        }
    }

    pub(crate) fn after_use(&mut self, ctx: &egui::Context, paste: bool, back: usize) {
        // Never a key press into another app in practice mode (`pick` doesn't get here then).
        if self.practising() {
            return;
        }
        // The pop-up came from a text field of ClipCraft's own window: the pick goes into that
        // field when the window is back (`own_paste`), no key press and no other app (#382).
        if paste && self.own_field_active() {
            self.queue_own_insert(ctx, back);
            return;
        }
        let hide = self.store.lock_or_recover().settings.hide_after_use;
        if paste && self.screenshot.is_none() && !platform::can_paste() {
            // Without the system permission the key press would silently do nothing.
            if !self.clipboard.asked_permission {
                self.clipboard.asked_permission = true;
                platform::ask_paste_permission();
            }
            self.clipboard.paste_blocked = true;
            self.toasts.error(
                ctx,
                crate::i18n::tf(
                    "Copied. To paste for you, allow “{}” under Accessibility",
                    &[&platform::permission_app_name()],
                ),
                None,
            );
            platform::show(ctx);
        } else if paste && self.screenshot.is_none() {
            self.clipboard.paste_blocked = false;
            self.hide_window(ctx);
            crate::monitor::paste_into_front_app(back);
            self.toasts.success(ctx, crate::i18n::t("Pasted"));
        } else if hide && self.screenshot.is_none() {
            self.toasts.success(ctx, crate::i18n::t("Copied"));
            self.hide_window(ctx);
        } else {
            self.toasts
                .success(ctx, crate::i18n::t("Copied to clipboard"));
        }
    }

    /// The newer version to point at (this session's check, or the one remembered in settings).
    pub(crate) fn update_available(&self) -> Option<crate::update::Release> {
        let known = self
            .real_store()
            .lock_or_recover()
            .settings
            .update_known
            .clone();
        self.updates
            .lock_or_recover()
            .available(known.as_ref())
            .cloned()
    }

    /// "Check for updates" (About, tray menu): in the background; About shows the answer.
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context) {
        // Never asked by a tour itself (the `updates` tour only points at the check).
        if self.tours.acting {
            return;
        }
        #[cfg(test)]
        UPDATE_CHECKS.with(|n| n.set(n.get() + 1));
        if self.screenshot.is_some() {
            return;
        }
        crate::update::check_now(self.updates.clone(), self.real_store().clone(), ctx.clone());
    }

    /// "Download and install" (About): download, verify and prepare the newer version in the
    /// background (#75). Never from practice mode or a tour's own code.
    pub(crate) fn download_update(&mut self, ctx: &egui::Context) {
        if self.practising() || self.tours.acting {
            return;
        }
        #[cfg(test)]
        UPDATE_DOWNLOADS.with(|n| n.set(n.get() + 1));
        if self.screenshot.is_some() {
            return;
        }
        let (Some(release), Some(target)) =
            (self.update_available(), crate::update_install::detect())
        else {
            return;
        };
        crate::update_install::start(self.install.clone(), release, target, ctx.clone());
    }

    /// "Restart to update": hand over to the helper or the installer, then quit. When that
    /// can't start, About says why and ClipCraft keeps running as it is.
    pub(crate) fn restart_to_update(&mut self) {
        if self.practising() || self.tours.acting {
            return;
        }
        #[cfg(test)]
        UPDATE_DOWNLOADS.with(|n| n.set(n.get() + 1));
        if self.screenshot.is_some() {
            return;
        }
        if crate::update_install::hand_off(&self.install, &crate::update_install::System).is_ok() {
            self.before_quit();
            std::process::exit(0);
        }
    }

    /// "Open the package" / "Open the disk image": the verified file, for the person to install.
    pub(crate) fn open_update_file(&mut self, ctx: &egui::Context, file: &std::path::Path) {
        use crate::update_install::Installer;
        if self.practising() || self.tours.acting {
            return;
        }
        #[cfg(test)]
        UPDATE_DOWNLOADS.with(|n| n.set(n.get() + 1));
        if self.screenshot.is_some() {
            return;
        }
        if !crate::update_install::System.open_file(file) {
            self.toasts.error(
                ctx,
                crate::i18n::t("Couldn't open the downloaded file."),
                None,
            );
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Update checks asked for (tests only: a test app never reaches the network, since it is a
    /// `--screenshot` app, but the count shows whether a check was asked at all).
    pub(crate) static UPDATE_CHECKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// "Download and install", "Restart to update" and "Open …" presses that got past the
    /// practice-mode and tour guards (tests only; a test app never downloads, as above).
    pub(crate) static UPDATE_DOWNLOADS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl eframe::App for ShelfApp {
    /// What a window is cleared to: eframe's own default, except while the splash is open, whose
    /// window is transparent and must not get that dark veil in its corners (the main window is
    /// opaque, and a panel covers all of it).
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.splash.is_open() {
            [0.0; 4]
        } else {
            egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
        }
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        crate::startup::first_frame();
        self.evict_media_while_hidden(ctx, frame);
        self.handle_global_hotkeys(ctx);
        // A pick that goes into a field of our own window, once the window is back (#382).
        self.own_paste_step(ctx);
        // Before the tray menu is rebuilt, so its Settings… accelerator is the key just set.
        self.sync_keymap();
        self.handle_tray(ctx);
        self.handle_control(ctx);
        self.poll_selection(ctx);
        self.apply_capture_hiding();
        // Practice mode: the real store's flags and copies, and the samples' own expiry.
        self.practice_logic();

        if self.popup.show_in > 0 {
            self.popup.show_in -= 1;
            if self.popup.show_in == 0 {
                platform::show(ctx);
            } else {
                ctx.request_repaint();
            }
        }
        // Like a menu, the pop-up goes away when you click into another app.
        if self.screenshot.is_none() {
            let focused = ctx.input(|i| i.viewport().focused);
            let mut dismiss = false;
            if let Some(pp) = &mut self.popup.open {
                if focused == Some(true) {
                    pp.focus_seen = true;
                } else if focused == Some(false) && pp.focus_seen {
                    dismiss = true;
                }
            }
            if dismiss {
                self.dismiss_popup(ctx);
            }
        }

        self.follow_theme(ctx);
        self.keep_running_when_closed(ctx);

        let now = ctx.input(|i| i.time);
        if self.screenshot.is_none() && now - self.last_save > 2.0 {
            self.last_save = now;
            // Written by the save thread; a failure is kept in `save_error` and shown below
            // (the thread wakes the window when it is done). Always the real store: a practice
            // one has nothing to save.
            self.real_store()
                .lock_or_recover()
                .save_in_background(now_secs());
        }
        if self.screenshot.is_none() {
            self.note_save_error(ctx);
            self.note_auto_backup_error(ctx);
        }

        self.expire_reveals(ctx);

        // Countdown labels for private items need a tick every second.
        let has_expiring = self
            .store
            .lock_or_recover()
            .clips
            .iter()
            .any(|c| c.expires_at.is_some());
        if has_expiring {
            ctx.request_repaint_after(std::time::Duration::from_millis(1000));
        }

        self.take_picture(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.media.note_drawn(std::time::Instant::now());
        // Once, when the window is first drawn (not while it starts hidden in the tray).
        if std::mem::take(&mut self.toasts.unreadable_note) {
            let note = {
                let s = self.real_store().lock_or_recover();
                unreadable_note(&s.unreadable, s.newer_history.as_deref())
            };
            if let Some((msg, detail)) = note {
                self.toasts.error(&ctx, msg, Some(detail));
            }
            // Folder files of the snippets that weren't read (#273).
            let aside = self.real_store().lock_or_recover().snippet_aside.clone();
            if let Some((msg, detail)) = snippet_files_note(&aside) {
                self.toasts.error(&ctx, msg, Some(detail));
            }
        }
        self.tab_hook(&ctx);
        let (reduce, mode, prefs, emoji, scale) = {
            let s = self.store.lock_or_recover();
            let st = &s.settings;
            let prefs = crate::theme::Prefs {
                color: st.color_theme,
                accent: st.accent,
                glow: st.glow,
                glass: st.glass,
                backdrop: st.backdrop,
                density: st.density,
            };
            (
                st.reduce_motion || self.screenshot.is_some(),
                st.search_mode,
                prefs,
                st.emoji_icons,
                st.ui_scale,
            )
        };
        self.queries.mode = mode;
        if !crate::hooks::is_set("CLIPCRAFT_LANG") {
            crate::i18n::set_language(self.store.lock_or_recover().settings.language);
        }
        // Appearance: hand the choices to the drawing code; restyle egui when the colour theme or
        // the accent changes.
        crate::theme::set_prefs(&ctx, prefs);
        {
            let s = self.store.lock_or_recover();
            crate::theme::set_hint_prefs(
                &ctx,
                s.settings.shortcut_badges,
                s.settings.shortcut_card,
            );
        }
        crate::icons::set_use_emoji(&ctx, emoji);
        if self.window.applied_look != Some((prefs.color, prefs.accent)) {
            self.window.applied_look = Some((prefs.color, prefs.accent));
            crate::theme::apply_style(&ctx);
        }
        let scale = scale.clamp(0.8, 1.4);
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
        } else if self.popup.open.is_none() {
            self.window.send_min_size(&ctx, scale);
        }
        crate::theme::set_reduce_motion(&ctx, reduce);
        self.splash.frame(&ctx);
        crate::splash::hook(&ctx);
        self.media.icon_budget = 6;
        crate::theme::set_dialog_open(&ctx, self.dialog_open() || self.ask_open());
        crate::theme::track_hold(&ctx);
        // The badges show while ⌘ (Ctrl) is held on its own: the `shortcuts` tour waits for it.
        let held = crate::theme::hold(&ctx).active();
        if held && !self.tours.held {
            self.tours.observe(crate::tours::TourEvent::HintsShown);
        }
        self.tours.held = held;
        self.sync_keymap();
        self.capture_recording(&ctx);
        // The window's own keys come first; every key matches exactly, so a key given to one of
        // them is not also another's (⌘Z is not ⇧⌘Z).
        if self.popup.open.is_none() && !self.shot.gallery {
            self.global_keys(&ctx);
        }
        self.undo_keys(&ctx);
        self.transform_keys(&ctx);
        self.queue_frame(&ctx);
        self.note_tab_change();
        self.tour_logic(&ctx);
        self.offer_logic(&ctx);
        self.ask_keys(&ctx);
        if self.popup.open.is_some() {
            self.shell.content_left = 0.0;
            self.shell.toast_column = None;
            self.popup_ui(ui, &ctx);
            self.draw_toast(&ctx);
            self.draw_undo(&ctx);
            self.ask_ui(&ctx);
            self.transform_chooser(&ctx);
            self.tour_overlay(&ctx);
            return;
        }
        crate::theme::background(ui, ui.max_rect());
        if self.shot.gallery {
            crate::widgets::gallery(ui);
            return;
        }
        self.demo_toasts(&ctx);
        // The shell (spec §5): the status bar under everything, the sidebar (or its rail) on the
        // left, the screen in what is left, then the status bar's button (last in Tab order)
        // and the shortcut strip over the content.
        let mode = self.sidebar_mode(&ctx);
        self.shell.rail = mode == crate::shell::SidebarMode::Rail;
        let status_buttons = self.status_bar(ui);
        self.sidebar(ui, mode);
        self.practice_banner(ui);
        let content = ui.available_rect_before_wrap();
        self.shell.content = Some(content);
        self.shell.toast_column = None;
        match self.tab {
            Tab::History => self.history_tab(ui, &ctx),
            Tab::Snippets => self.snippets_tab(ui, &ctx),
            Tab::Secrets => self.secrets_tab(ui, &ctx),
            Tab::Settings => self.settings_tab(ui, &ctx),
        }
        self.status_buttons(ui, status_buttons);
        self.shortcut_strip(&ctx, content);
        self.draw_toast(&ctx);
        self.draw_undo(&ctx);
        self.clear_dialog(&ctx);
        self.set_aside_dialog(&ctx);
        self.secret_dialog_ui(&ctx);
        self.edit_text_dialog(&ctx);
        self.transform_chooser(&ctx);
        self.app_picker_ui(&ctx);
        self.welcome_ui(&ctx);
        self.reset_ui(&ctx);
        self.data_dialog(&ctx);
        self.storage_dialog(&ctx);
        self.close_hint_ui(&ctx);
        self.ask_ui(&ctx);
        self.ai_confirm_dialog(&ctx);
        self.ai_apps_dialog(&ctx);
        self.tour_overlay(&ctx);
        self.offer_card(&ctx);
    }

    fn on_exit(&mut self) {
        self.before_quit();
    }
}

impl ShelfApp {
    /// Keys for the lists outside History: none while a dialog is open or another text field is
    /// being edited; from the screen's search box the arrows and Enter still work (#34).
    pub(crate) fn list_keys(&mut self, ctx: &egui::Context) -> ListKeys {
        if self.recorder.key.is_some()
            || self.ask_open()
            || self.dialogs.confirm_clear
            || self.secrets.dialog.is_some()
            || self.settings.app_picker.is_some()
        {
            return ListKeys::default();
        }
        let (id, search) = match self.tab {
            Tab::Snippets => (
                Some(crate::snippets_ui::snippet_search_id()),
                self.snippets.search.as_str(),
            ),
            Tab::Secrets => (
                Some(crate::secrets_ui::secret_search_id()),
                self.secrets.search.as_str(),
            ),
            _ => (None, ""),
        };
        let nav = crate::keys::Nav {
            vim: self.store.lock_or_recover().settings.vim_keys,
            field_hidden: false,
        };
        let screen = match self.tab {
            Tab::Snippets => crate::keys::KeyScreen::Snippets,
            Tab::Secrets => crate::keys::KeyScreen::Secrets,
            Tab::History => crate::keys::KeyScreen::History,
            Tab::Settings => crate::keys::KeyScreen::Settings,
        };
        crate::keys::take_list_keys(ctx, screen, id, search, nav)
    }

    /// Shortcuts that work on every screen of the window.
    fn global_keys(&mut self, ctx: &egui::Context) {
        if self.recorder.key.is_some() || self.dialog_open() || self.ask_open() {
            return;
        }
        // Exact modifiers, from the keymap (#366): a changed key works, the old one does not, and
        // `⌘P` is no longer also `⇧⌘P`.
        use crate::keymap::take;
        let left = take(ctx, "window.tab_prev");
        let right = take(ctx, "window.tab_next");
        let pause = take(ctx, "window.pause");
        let clear = take(ctx, "window.clear");
        let settings = take(ctx, "window.settings");
        // The sections' keys belong to Settings: elsewhere they are not taken (⌘↑ ↓ are the
        // lists' own there).
        let (up, down) = if self.tab == Tab::Settings {
            (
                take(ctx, "settings.section_prev"),
                take(ctx, "settings.section_next"),
            )
        } else {
            (false, false)
        };
        if take(ctx, "window.quit") && self.screenshot.is_none() {
            self.window.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let mut jump = None;
        for (n, id) in [
            "window.tab_1",
            "window.tab_2",
            "window.tab_3",
            "window.tab_4",
        ]
        .iter()
        .enumerate()
        {
            if take(ctx, id) {
                jump = Some(n);
            }
        }
        if let Some(tab) = crate::shell::tab_after_keys(self.tab, jump, left, right, settings) {
            self.tab = tab;
            self.history.focus_search = true;
        }
        if up || down {
            self.settings.section = self.settings.section.step(if up { -1 } else { 1 });
        }
        if pause {
            self.toggle_saving(ctx, true);
        }
        if clear {
            self.request_clear(ctx);
        }
        if crate::keys::take_help_key(ctx) {
            self.open_help();
        }
    }

    /// Is a dialog open on top of the window? (The shortcuts card never shows over one.)
    /// A screen was opened since the last frame, however it was (the sidebar, a key, the tray,
    /// a button): the tours hear of it (`TabOpened`, docs/specs/tours.md §3.5). A tour step's own
    /// setup moving the screen doesn't count (`tour_ui` notes the screen after each setup).
    fn note_tab_change(&mut self) {
        if self.tours.seen_tab != Some(self.tab) {
            if self.tours.seen_tab.is_some() {
                self.tours
                    .observe(crate::tours::TourEvent::TabOpened(self.tab));
            }
            self.tours.seen_tab = Some(self.tab);
        }
    }

    pub(crate) fn dialog_open(&self) -> bool {
        self.dialogs.confirm_clear
            || self.secrets.dialog.is_some()
            || self.settings.app_picker.is_some()
            || self.dialogs.welcome.is_some()
            || self.dialogs.reset.is_some()
            || self.dialogs.data.is_some()
            || self.dialogs.close_hint
            || self.history.edit.is_some()
            || self.dialogs.transform.is_some()
            || self.ai_confirm_open()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::egui::{Key, Modifiers, pos2, vec2};

    /// #27: the main button is named after what Enter does.
    #[test]
    fn main_button_is_what_enter_does() {
        assert_eq!(enter_label(true), "Paste");
        assert_eq!(enter_label(false), "Copy");
        assert_eq!(second_use(true), ("Copy only", How::CopyOnly));
        assert_eq!(second_use(false), ("Paste", How::Paste));
    }

    #[test]
    fn shown_values_are_masked_after_ten_seconds() {
        assert!(!reveal_over(100.0, 100.0));
        assert!(!reveal_over(100.0, 109.9));
        assert!(reveal_over(100.0, 110.0));
    }

    /// The whole window on the sample data, as a check picture draws it (never the person's own
    /// data: `--screenshot` mode keeps everything in memory and starts no watcher).
    pub(crate) fn test_app(ctx: &egui::Context) -> ShelfApp {
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        ShelfApp::new(
            &cc,
            Some(std::env::temp_dir().join("clipcraft-test-never-written.png")),
            false,
        )
    }

    /// #166: the app the tests build never arms the --screenshot watchdog, which would end the
    /// whole test process 35 s later.
    #[test]
    fn test_app_does_not_arm_the_watchdog() {
        let ctx = egui::Context::default();
        let app = test_app(&ctx);
        assert!(app.screenshot.is_some(), "test_app is a --screenshot app");
        assert!(!app.shot.watchdog_armed);
    }

    /// #222: Copy without tracking and Copy as Markdown link put the cleaned text on the
    /// clipboard; a hidden item, a non-link and an address with a password get nothing.
    #[test]
    fn link_actions_copy_clean_text_and_skip_what_is_not_a_plain_link() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        let add = |app: &mut ShelfApp, t: &str| {
            let mut s = app.store.lock_or_recover();
            s.add_text(t.to_string());
            s.clips[0].id
        };
        let link = add(
            &mut app,
            "https://example.com/a?utm_source=x&id=7&fbclid=y#top",
        );
        app.use_link(&ctx, link, LinkAction::CopyClean);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("https://example.com/a?id=7#top")
        );
        app.use_link(&ctx, link, LinkAction::CopyMarkdown);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("[example.com](https://example.com/a?utm_source=x&id=7&fbclid=y#top)")
        );
        // Not a link, a link with a password, and a hidden item: nothing is copied.
        app.clipboard.last_text = None;
        let words = add(&mut app, "see https://example.com/?utm_source=x");
        let secret = add(&mut app, "https://me:hunter2@example.com/?utm_source=x");
        let hidden = add(&mut app, "https://example.org/?utm_source=x");
        app.store
            .lock_or_recover()
            .clips
            .iter_mut()
            .find(|c| c.id == hidden)
            .unwrap()
            .sensitive = Some(store::Sensitive::Manual);
        for id in [words, secret, hidden] {
            for act in [
                LinkAction::CopyClean,
                LinkAction::CopyMarkdown,
                LinkAction::Open,
            ] {
                app.use_link(&ctx, id, act);
            }
        }
        assert_eq!(app.clipboard.last_text, None);
    }

    /// #221: using a Files item puts the files that are still there on the clipboard as a file
    /// list, in order, and says how many were left out; when none is there any more, their paths
    /// go as text instead. A path that no longer exists never causes an error.
    #[test]
    fn files_are_put_back_as_a_list_and_fall_back_to_their_paths() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        let dir = crate::store::tests::test_dir("files-paste");
        let (a, b) = (dir.join("a.txt"), dir.join("b b.txt"));
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let gone = dir.join("gone.txt");
        let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
        let add = |app: &mut ShelfApp, paths: Vec<String>| {
            let mut st = app.store.lock_or_recover();
            assert!(st.add_files(paths));
            st.clips[0].id
        };
        let mixed = add(&mut app, vec![s(&a), s(&gone), s(&b)]);
        assert!(app.put_clip(&ctx, mixed));
        assert_eq!(
            app.clipboard.last_files,
            Some(vec![s(&a), s(&b)]),
            "the files that are there, in the order copied"
        );
        assert_eq!(app.clipboard.last_text, None);
        assert_eq!(
            app.store.lock_or_recover().clips[0].uses,
            1,
            "it counts as used"
        );

        // None is there: the paths as text, one to a line.
        app.clipboard.last_files = None;
        let nothing = add(&mut app, vec![s(&gone), s(&dir.join("also gone"))]);
        assert!(app.put_clip(&ctx, nothing));
        assert_eq!(app.clipboard.last_files, None);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some(format!("{}\n{}", s(&gone), s(&dir.join("also gone"))).as_str())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #221: "Copy path" copies the paths as text; "Check files" looks at each path once, on
    /// request, and shows a missing one without an error; Reveal of files that are gone only says
    /// so. Practice mode and other kinds of item do nothing.
    #[test]
    fn file_actions_copy_the_path_and_check_on_request() {
        use crate::files_ui::{FileAction, Found};
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        let dir = crate::store::tests::test_dir("files-actions");
        let here = dir.join("here.txt");
        std::fs::write(&here, b"1234").unwrap();
        let gone = dir.join("gone.txt");
        let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
        let (files, text) = {
            let mut st = app.store.lock_or_recover();
            st.add_text("just text".into());
            let text = st.clips[0].id;
            st.add_files(vec![s(&here), s(&gone)]);
            (st.clips[0].id, text)
        };

        app.use_files(&ctx, files, FileAction::CopyPath);
        assert_eq!(
            app.clipboard.last_text,
            Some(format!("{}\n{}", s(&here), s(&gone)))
        );

        // Nothing was looked at yet.
        assert!(app.history.files_checked.is_empty());
        app.use_files(&ctx, files, FileAction::Check);
        let found = &app.history.files_checked[&files];
        assert!(matches!(found[0], Found::There { size: 4, .. }));
        assert_eq!(found[1], Found::Gone);

        // Only files that are gone: Reveal opens nothing and the item stays.
        let lost = {
            let mut st = app.store.lock_or_recover();
            st.add_files(vec![s(&gone)]);
            st.clips[0].id
        };
        app.use_files(&ctx, lost, FileAction::Reveal);
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.id == lost)
        );

        // A text item has no file actions.
        app.clipboard.last_text = None;
        app.use_files(&ctx, text, FileAction::CopyPath);
        app.use_files(&ctx, text, FileAction::Check);
        assert_eq!(app.clipboard.last_text, None);
        assert!(!app.history.files_checked.contains_key(&text));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #221: copied files are found by a name, a folder or an extension in their paths, and by
    /// the word "files"; the filter "Files" has exactly them; a row says the name or the count,
    /// and the folder.
    #[test]
    fn copied_files_are_found_filtered_and_named_in_rows() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = egui::Context::default();
        let app = test_app(&ctx);
        let mut s = crate::store::Store::empty(None);
        s.add_text("plain words".into());
        s.add_files(vec!["/Users/ana/Clients/Acme/Report final.pdf".into()]);
        s.add_files(vec!["/Users/ana/a.txt".into(), "/Users/ana/b.png".into()]);
        let (two, one, text) = (&s.clips[0], &s.clips[1], &s.clips[2]);
        for (q, want) in [
            ("report", true),
            ("acme", true),
            (".pdf", true),
            ("files", true),
            ("b.png", true),
            ("nothing like it", false),
        ] {
            assert_eq!(
                app.query_match(one, q) || app.query_match(two, q),
                want,
                "{q}"
            );
        }
        assert!(!app.query_match(text, "acme"));
        assert!(!app.query_match(one, "plain"));
        let on = |f: crate::history_ui::Filter| s.clips.iter().filter(|c| f.matches(c)).count();
        assert_eq!(on(crate::history_ui::Filter::Files), 2);
        assert_eq!(on(crate::history_ui::Filter::Text), 1);

        let st = crate::store::Settings::default();
        let names = std::collections::HashMap::new();
        let row = crate::views::row_text(one, &st, false, &names);
        assert_eq!(
            (row.title.as_str(), row.tail.as_str()),
            ("Report final.pdf", " · /Users/ana/Clients/Acme")
        );
        let row = crate::views::row_text(two, &st, false, &names);
        assert_eq!(
            (row.title.as_str(), row.tail.as_str()),
            ("2 files", " · /Users/ana")
        );
    }

    /// #219: Copy as HEX / RGB / HSL puts the colour, written that way, on the clipboard and keeps
    /// the item as it is; text that is not one colour, a hidden item, and a name or a hex without
    /// `#` while Settings has them off get nothing.
    #[test]
    fn colour_actions_copy_the_colour_in_the_asked_spelling() {
        use clipcraft_color::Format;
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        let add = |app: &mut ShelfApp, t: &str| {
            let mut s = app.store.lock_or_recover();
            s.add_text(t.to_string());
            s.clips[0].id
        };
        let col = add(&mut app, "rgba(57 153 216 / 80%)");
        let copied = |app: &mut ShelfApp, id, fmt| {
            app.clipboard.last_text = None;
            app.use_color(&ctx, id, fmt, false);
            app.clipboard.last_text.clone()
        };
        assert_eq!(
            copied(&mut app, col, Format::Hex).as_deref(),
            Some("#3999D8CC")
        );
        assert_eq!(
            copied(&mut app, col, Format::Rgb).as_deref(),
            Some("rgba(57, 153, 216, 0.8)")
        );
        assert_eq!(
            copied(&mut app, col, Format::Hsl).as_deref(),
            Some("hsla(204, 67%, 54%, 0.8)")
        );
        // The item is untouched.
        let kept = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .any(|c| c.id == col && c.text() == Some("rgba(57 153 216 / 80%)"));
        assert!(kept);
        // Not a colour, hidden, or a spelling that is off.
        let words = add(&mut app, "see #3999D8");
        let name = add(&mut app, "tan");
        let bare = add(&mut app, "3999d8");
        let hidden = add(&mut app, "#3999d8cc");
        app.store
            .lock_or_recover()
            .clips
            .iter_mut()
            .find(|c| c.id == hidden)
            .unwrap()
            .sensitive = Some(store::Sensitive::Manual);
        for id in [words, name, bare, hidden] {
            assert_eq!(copied(&mut app, id, Format::Rgb), None);
        }
        {
            let mut s = app.store.lock_or_recover();
            s.settings.color_names = true;
            s.settings.color_bare_hex = true;
        }
        assert_eq!(
            copied(&mut app, name, Format::Hex).as_deref(),
            Some("#D2B48C")
        );
        assert_eq!(
            copied(&mut app, bare, Format::Rgb).as_deref(),
            Some("rgb(57, 153, 216)")
        );
    }

    /// #226: the parts of a smart detail and "Copy minified" put exactly that text on the
    /// clipboard; a hidden item and a text that is not JSON get nothing.
    #[test]
    fn smart_copies_put_the_part_on_the_clipboard_and_skip_hidden_items() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        let add = |app: &mut ShelfApp, t: &str| {
            let mut s = app.store.lock_or_recover();
            s.add_text(t.to_string());
            s.clips[0].id
        };
        app.copy_smart(&ctx, "2026-12-07T14:30:05Z");
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("2026-12-07T14:30:05Z")
        );
        let json = add(&mut app, "{ \"a\": [1, 2.0],\n  \"b\": \" x \" }");
        app.copy_minified(&ctx, json);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some(r#"{"a":[1,2.0],"b":" x "}"#)
        );
        app.clipboard.last_text = None;
        let plain = add(&mut app, "just words");
        let hidden = add(&mut app, "{ \"token\": 1 }");
        app.store
            .lock_or_recover()
            .clips
            .iter_mut()
            .find(|c| c.id == hidden)
            .unwrap()
            .sensitive = Some(store::Sensitive::Manual);
        for id in [plain, hidden] {
            app.copy_minified(&ctx, id);
        }
        assert_eq!(app.clipboard.last_text, None);
    }

    /// #280: a watcher that cannot start is said in an error toast with the system's words.
    #[test]
    fn a_clipboard_watcher_that_cannot_start_is_said() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let err = std::io::Error::other("Resource temporarily unavailable");
        app.clipboard_watcher_failed(&ctx, &err);
        let toast = app.toasts.current.take().unwrap();
        assert_eq!(toast.kind, crate::toast::ToastKind::Error);
        assert_eq!(
            toast.msg,
            crate::i18n::t(
                "Couldn't start watching the clipboard. New copies won't be saved until you restart ClipCraft."
            )
        );
        assert_eq!(
            toast.detail.as_deref(),
            Some("Resource temporarily unavailable")
        );
    }

    /// #128: a failed save is said once, in an error toast with the system's words, and again
    /// only after a save worked in between.
    #[test]
    fn a_failed_save_is_said_once() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.note_save_error(&ctx);
        assert!(app.toasts.current.is_none(), "nothing failed");
        app.store.lock_or_recover().save_error = Some("settings.json: Permission denied".into());
        app.note_save_error(&ctx);
        let toast = app.toasts.current.take().unwrap();
        assert_eq!(toast.kind, crate::toast::ToastKind::Error);
        assert_eq!(
            toast.msg,
            crate::i18n::t("Couldn't save your changes. ClipCraft will keep trying.")
        );
        assert_eq!(
            toast.detail.as_deref(),
            Some("settings.json: Permission denied")
        );
        app.note_save_error(&ctx);
        assert!(
            app.toasts.current.is_none(),
            "not again while it keeps failing"
        );
        app.store.lock_or_recover().save_error = None;
        app.note_save_error(&ctx);
        app.store.lock_or_recover().save_error = Some("snippets.json: No space left".into());
        app.note_save_error(&ctx);
        assert!(
            app.toasts.current.take().is_some(),
            "a new failure after a save worked"
        );
    }

    /// #128: "Export history…" into a folder that can't be written says so (it used to look
    /// like it worked); into one that can, it writes the export.
    #[cfg(unix)]
    #[test]
    fn a_failed_history_export_is_said() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("export-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        if crate::store::tests::make_read_only(&dir) {
            let done = crate::settings_ui::export_history(&app.store, &path);
            assert!(done.is_err());
            app.history_exported(&ctx, done);
            let toast = app.toasts.current.take().unwrap();
            assert_eq!(toast.kind, crate::toast::ToastKind::Error);
            assert_eq!(
                toast.msg,
                crate::i18n::t("Couldn't export the history. Try another folder.")
            );
            assert!(toast.detail.is_some(), "with the system's words");
            assert!(!path.exists());
            crate::store::tests::make_writable(&dir);
        }
        let done = crate::settings_ui::export_history(&app.store, &path);
        assert!(done.is_ok());
        app.history_exported(&ctx, done);
        assert!(app.toasts.current.is_none());
        let back: Vec<(String, String, bool)> =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(!back.is_empty(), "the sample history's text items");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An AccessKit node as the checks compare it: its role and name.
    type Node = (egui::accesskit::Role, String);

    /// One frame of the window at `size`; returns every node of the tree and the one with the
    /// keyboard focus, as (role, name).
    pub(crate) fn app_frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (Vec<Node>, Option<Node>) {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        let Some(u) = out.platform_output.accesskit_update.take() else {
            return (Vec::new(), None);
        };
        let focus = u.focus;
        let mut focused = None;
        let nodes = u
            .nodes
            .into_iter()
            .map(|(id, n)| {
                let named = (n.role(), n.label().unwrap_or_default().to_string());
                if id == focus {
                    focused = Some(named.clone());
                }
                named
            })
            .collect();
        (nodes, focused)
    }

    /// One frame of the window at `size` points; returns every node with bounds as (role, name,
    /// value, bounds).
    pub(crate) fn app_frame_bounds(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        size: egui::Vec2,
    ) -> Vec<(egui::accesskit::Role, String, String, egui::Rect)> {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        let Some(u) = out.platform_output.accesskit_update.take() else {
            return Vec::new();
        };
        u.nodes
            .into_iter()
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                let r = egui::Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                );
                Some((
                    n.role(),
                    n.label().unwrap_or_default().to_string(),
                    n.value().unwrap_or_default().to_string(),
                    r,
                ))
            })
            .collect()
    }

    /// Phase 8 (spec §5.3, §9 P8 "done when"): every screen at the narrow sizes, in both
    /// languages and at the larger interface sizes, has no control or text partly over another
    /// and none outside the window. Sizes: the 760 × 480 minimum (rail), 859 (still the rail),
    /// 860 (sidebar, detail 300), 900 (detail 340), and 760 × 380, the height "Larger" leaves on a
    /// 1366 × 768 laptop at 125 % (`min_window_fits_a_small_laptop_at_larger`).
    ///
    /// Nodes are the AccessKit tree's (every control, label and row). Two nodes clash when they
    /// intersect and neither holds the other (a row holds its pin and bin). What scrolls under the
    /// status bar or out of a panel is clipped there, so only nodes wholly inside the content
    /// band (above the status bar) are compared with each other.
    #[test]
    fn narrow_screens_have_no_overlap() {
        use crate::settings_ui::Section;
        use egui::accesskit::Role;
        let controls = [
            Role::Button,
            Role::CheckBox,
            Role::RadioButton,
            Role::ComboBox,
            Role::SpinButton,
            Role::TextInput,
            Role::MultilineTextInput,
            Role::Switch,
            Role::Tab,
            Role::ListItem,
            Role::Label,
            Role::Slider,
        ];
        let mut screens: Vec<(Tab, Option<Section>)> = vec![
            (Tab::History, None),
            (Tab::Snippets, None),
            (Tab::Secrets, None),
        ];
        screens.extend(Section::ALL.iter().map(|s| (Tab::Settings, Some(*s))));
        let mut bad = Vec::new();
        let mut checked = 0;
        for lang in crate::i18n::Language::CONCRETE.iter().copied() {
            for zoom in [1.0f32, 1.15, 1.3] {
                for (w, h) in [
                    (760.0, 480.0),
                    (859.0, 520.0),
                    (860.0, 560.0),
                    (900.0, 600.0),
                    (760.0, 380.0),
                ] {
                    if h < 480.0 && zoom < 1.3 {
                        continue;
                    }
                    let ctx = crate::theme::a11y_check::context();
                    let mut app = test_app(&ctx);
                    {
                        let mut s = app.store.lock_or_recover();
                        s.settings.language = lang;
                        s.settings.ui_scale = zoom;
                    }
                    for &(tab, section) in &screens {
                        app.tab = tab;
                        if let Some(sec) = section {
                            app.settings.section = sec;
                        }
                        let size = vec2(w, h);
                        let mut nodes = Vec::new();
                        for _ in 0..4 {
                            nodes = app_frame_bounds(&ctx, &mut app, size);
                        }
                        let band = egui::Rect::from_min_max(
                            pos2(0.0, 0.0),
                            pos2(w, h - crate::theme::tok::STATUS_H),
                        );
                        let window = egui::Rect::from_min_size(pos2(0.0, 0.0), size);
                        let tag = format!("{lang:?} zoom {zoom} {w}x{h} {tab:?} {section:?}");
                        let shown: Vec<_> = nodes
                            .iter()
                            .filter(|n| controls.contains(&n.0) && n.3.is_positive())
                            .collect();
                        for n in &shown {
                            // Nothing sticks out of the window sideways (scrolled content may run
                            // past the bottom, clipped by its scroll area).
                            if n.3.left() < window.left() - 0.5
                                || n.3.right() > window.right() + 0.5
                            {
                                bad.push(format!(
                                    "{tag}: {:?} {:?} {:?} sticks out at {:?}",
                                    n.0, n.1, n.2, n.3
                                ));
                            }
                        }
                        let inside: Vec<_> =
                            shown.iter().filter(|n| band.contains_rect(n.3)).collect();
                        // The sidebar's items scroll above its pinned Saving row and are clipped
                        // there (`shell_parts_never_overlap` checks what shows of them).
                        let sidebar_w = app.shell.content_left;
                        let saving_row = |n: &&&(Role, String, String, egui::Rect)| {
                            n.0 == Role::Switch && n.3.right() <= sidebar_w + 0.5
                        };
                        for (i, a) in inside.iter().enumerate() {
                            for b in &inside[i + 1..] {
                                if (saving_row(a) || saving_row(b))
                                    && a.3.right() <= sidebar_w + 0.5
                                    && b.3.right() <= sidebar_w + 0.5
                                {
                                    continue;
                                }
                                let (ra, rb) = (a.3.shrink(0.5), b.3.shrink(0.5));
                                if ra.intersects(rb)
                                    && !a.3.expand(0.5).contains_rect(b.3)
                                    && !b.3.expand(0.5).contains_rect(a.3)
                                {
                                    bad.push(format!("{tag}: {:?} {:?} {:?} at {:?} overlaps {:?} {:?} {:?} at {:?}", a.0, a.1, a.2, a.3, b.0, b.1, b.2, b.3));
                                }
                            }
                        }
                        assert!(
                            inside.len() >= 8,
                            "{tag}: only {} nodes to compare",
                            inside.len()
                        );
                        checked += 1;
                    }
                }
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
        bad.dedup();
        assert!(
            bad.is_empty(),
            "{} overlaps:\n{}",
            bad.len(),
            bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n")
        );
        assert!(checked >= 13 * 2 * 9, "screens checked: {checked}");
    }

    pub(crate) fn tab_key(shift: bool) -> egui::Event {
        egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
        }
    }
}
