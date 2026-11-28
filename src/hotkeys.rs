//! Global shortcuts: what each one does, registering them with the system from Settings (and
//! dropping them while a box records a new one), and acting on a press in the next frame.

use crate::app::{How, Pick, ShelfApp, Tab};
use crate::platform;
use crate::store::{self, Store};
use crate::sync::LockExt;
use crate::tours::TourEvent;
use eframe::egui;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

/// Global shortcuts: what is registered, and presses not handled yet.
pub(crate) struct HotkeysState {
    /// The system's shortcut manager and what is registered with it (None: no manager, as in
    /// a `--screenshot` run or when the system has none).
    pub(crate) global: Option<Hotkeys>,
    /// Shortcuts that couldn't be registered: the sentence the banners and Settings show.
    pub(crate) error: Option<String>,
    /// Ids of shortcuts pressed since the last frame, pushed by the system's callback.
    pub(crate) pending: Arc<Mutex<Vec<u32>>>,
    /// Tests: every `apply`, with the shortcuts it wanted (practice mode must register the
    /// real store's, docs/specs/tours.md §9.3).
    #[cfg(test)]
    pub(crate) applied: Vec<Vec<(String, HotTarget)>>,
}

impl Default for HotkeysState {
    fn default() -> Self {
        Self {
            global: None,
            error: None,
            pending: Arc::new(Mutex::new(Vec::new())),
            #[cfg(test)]
            applied: Vec::new(),
        }
    }
}

/// Everything in `s` that has a shortcut: the app's own actions, snippet folders and single
/// snippets, as (label, shortcut text, what it does). The text may be empty.
pub(crate) fn wanted(s: &Store) -> Vec<(String, String, HotTarget)> {
    let mut wanted = Vec::new();
    let mut st = s.settings.clone();
    for action in HotAction::ALL {
        wanted.push((
            crate::i18n::t(action.label()).to_string(),
            action.setting(&mut st).trim().to_string(),
            HotTarget::Action(action),
        ));
    }
    for f in &s.folders {
        wanted.push((
            f.name.clone(),
            f.hotkey.trim().to_string(),
            HotTarget::Folder(f.id),
        ));
        for sn in &f.snippets {
            wanted.push((
                sn.title.clone(),
                sn.hotkey.trim().to_string(),
                HotTarget::Snippet(sn.id),
            ));
        }
    }
    wanted
}

impl HotkeysState {
    /// Register every shortcut from Settings (and drop the old ones). The app always passes
    /// the real store (`ShelfApp::apply_hotkeys`), also in practice mode.
    pub(crate) fn apply(&mut self, store: &Mutex<Store>) {
        #[cfg(test)]
        self.applied.push(
            wanted(&store.lock_or_recover())
                .into_iter()
                .map(|(_, text, target)| (text, target))
                .collect(),
        );
        let Some(hk) = &mut self.global else {
            return;
        };
        for (h, _) in hk.registered.drain(..) {
            let _ = hk.manager.unregister(h);
        }
        let wanted = wanted(&store.lock_or_recover());
        let mut errors = Vec::new();
        let mut used: Vec<u32> = Vec::new();
        for (label, text, target) in wanted {
            if text.is_empty() {
                continue;
            }
            match HotKey::from_str(&text) {
                Ok(h) if used.contains(&h.id()) => {
                    errors.push(crate::i18n::tf(
                        "{}: {} is already used by another shortcut",
                        &[&label, &platform::pretty_hotkey(&text)],
                    ));
                }
                Ok(h) => match hk.manager.register(h) {
                    Ok(()) => {
                        used.push(h.id());
                        hk.registered.push((h, target));
                    }
                    Err(e) => {
                        errors.push(format!("{label}: {} ({e})", platform::pretty_hotkey(&text)));
                    }
                },
                Err(e) => errors.push(format!("{label}: {e}")),
            }
        }
        self.error = if errors.is_empty() {
            None
        } else {
            Some(errors.join("\n"))
        };
    }

    /// How many global shortcuts are registered right now.
    pub(crate) fn count(&self) -> usize {
        self.global
            .as_ref()
            .map(|h| h.registered.len())
            .unwrap_or(0)
    }

    /// Switch every global shortcut off (while a box records one).
    pub(crate) fn suspend(&mut self) {
        if let Some(hk) = &mut self.global {
            for (h, _) in hk.registered.drain(..) {
                let _ = hk.manager.unregister(h);
            }
        }
    }
}

/// What a global shortcut does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum HotAction {
    History,
    Snippets,
    Secrets,
    Clear,
    Settings,
}

impl HotAction {
    pub const ALL: [HotAction; 5] = [
        HotAction::History,
        HotAction::Snippets,
        HotAction::Secrets,
        HotAction::Clear,
        HotAction::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HotAction::History => crate::i18n::t("Open history"),
            HotAction::Snippets => crate::i18n::t("Snippets"),
            HotAction::Secrets => crate::i18n::t("Secrets"),
            HotAction::Clear => crate::i18n::t("Clear history"),
            HotAction::Settings => crate::i18n::t("Open settings"),
        }
    }

    pub fn setting(self, st: &mut store::Settings) -> &mut String {
        match self {
            HotAction::History => &mut st.hotkey_history,
            HotAction::Snippets => &mut st.hotkey_snippets,
            HotAction::Secrets => &mut st.hotkey_secrets,
            HotAction::Clear => &mut st.hotkey_clear,
            HotAction::Settings => &mut st.hotkey_settings,
        }
    }
}

/// What a registered global shortcut triggers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotTarget {
    Action(HotAction),
    /// Open the quick pop-up with this snippet folder.
    Folder(u64),
    /// Paste this snippet straight away.
    Snippet(u64),
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    registered: Vec<(HotKey, HotTarget)>,
}

impl ShelfApp {
    /// Register the global shortcuts again, from the real store: in practice mode the sample
    /// folders' shortcuts must never replace the person's own (docs/specs/tours.md §4.2).
    pub(crate) fn apply_hotkeys(&mut self) {
        let real = Arc::clone(self.real_store());
        self.hotkeys.apply(&real);
    }

    /// Start global shortcuts: register those in Settings, and hear their presses (handled in
    /// the next frame, by `handle_global_hotkeys`).
    pub(crate) fn install_hotkeys(&mut self, ctx: &egui::Context) {
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                self.hotkeys.global = Some(Hotkeys {
                    manager,
                    registered: Vec::new(),
                });
                self.apply_hotkeys();
            }
            Err(e) => {
                self.hotkeys.error = Some(crate::i18n::tf(
                    "Global shortcuts are unavailable here: {}",
                    &[&e],
                ));
            }
        }
        let pending = self.hotkeys.pending.clone();
        let ctx2 = ctx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                pending.lock_or_recover().push(e.id);
                ctx2.request_repaint();
            }
        }));
    }

    pub(crate) fn handle_global_hotkeys(&mut self, ctx: &egui::Context) {
        let ids: Vec<u32> = std::mem::take(&mut *self.hotkeys.pending.lock_or_recover());
        if ids.is_empty() || self.recorder.key.is_some() {
            return;
        }
        for id in ids {
            let target = self.hotkeys.global.as_ref().and_then(|h| {
                h.registered
                    .iter()
                    .find(|(k, _)| k.id() == id)
                    .map(|(_, a)| *a)
            });
            self.on_global_hotkey(ctx, target);
        }
    }

    /// Act on one global shortcut press: `target` is what it was registered for (None: one
    /// that is no longer registered).
    pub(crate) fn on_global_hotkey(&mut self, ctx: &egui::Context, target: Option<HotTarget>) {
        // In practice mode only the shortcuts a tour step can wait for open the pop-up on
        // the practice store. Any other leaves the tour first (it can be resumed), then
        // acts on the real store (docs/specs/tours.md §4.3).
        if target.is_some() && self.practising() && !crate::practice::kept_in_practice(target) {
            // A folder's pop-up takes the place of a practice pop-up that is showing, as one
            // pop-up replaces another outside a tour: the window stays in pop-up form across the
            // swap. Taking it out of pop-up form and back in within one frame would read the
            // pop-up's own place and size as the full window's (the system hasn't moved it yet).
            let reopens = matches!(target, Some(HotTarget::Folder(_)))
                && self.real_store().lock_or_recover().settings.open_mode == store::OpenMode::Popup;
            let popup = if reopens {
                self.popup.open.take()
            } else {
                None
            };
            self.leave_practice_keeping_place();
            if popup.is_some() {
                self.popup.open = popup;
            }
        }
        // Before acting, as a tour step waiting for it sees it (tours spec §3.5).
        match target {
            Some(HotTarget::Action(a)) => self.tours.observe(TourEvent::HotkeyPressed(a)),
            Some(HotTarget::Folder(_)) => self.tours.observe(TourEvent::FolderHotkey),
            Some(HotTarget::Snippet(_)) | None => {}
        }
        let action = match target {
            Some(HotTarget::Action(a)) => Some(a),
            Some(HotTarget::Folder(fid)) => {
                // A folder's own shortcut opens the same thing the general snippets shortcut
                // does ("Shortcut opens" in Settings), just on that folder.
                if self.store.lock_or_recover().settings.open_mode == store::OpenMode::Popup {
                    self.open_popup_folder(ctx, fid);
                } else {
                    self.tab = Tab::Snippets;
                    self.snippets.all = false;
                    self.snippets.sel_folder = Some(fid);
                    self.snippets.sel_snippet = None;
                    self.show_full_from(ctx, crate::tours::ShownFrom::Hotkey);
                }
                return;
            }
            Some(HotTarget::Snippet(sid)) => {
                // A snippet's own shortcut uses it like picking it anywhere else.
                self.pick(ctx, Pick::Snippet(sid), How::Use);
                return;
            }
            None => None,
        };
        let popup_mode = self.store.lock_or_recover().settings.open_mode == store::OpenMode::Popup;
        match action {
            Some(HotAction::History) if popup_mode => {
                self.open_popup(ctx, crate::popup::PopupTab::History);
                return;
            }
            Some(HotAction::Snippets) if popup_mode => {
                self.open_popup(ctx, crate::popup::PopupTab::Snippets);
                return;
            }
            Some(HotAction::History) => {
                self.tab = Tab::History;
                self.history.search.clear();
                self.history.selected = None;
            }
            Some(HotAction::Snippets) => self.tab = Tab::Snippets,
            Some(HotAction::Secrets) => self.tab = Tab::Secrets,
            Some(HotAction::Settings) => self.tab = Tab::Settings,
            Some(HotAction::Clear) => {
                self.request_clear(ctx);
                return;
            }
            None => return,
        }
        self.history.focus_search = true;
        self.show_full_from(ctx, crate::tours::ShownFrom::Hotkey);
    }
}
