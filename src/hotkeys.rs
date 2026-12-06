//! Global shortcuts: what each one does, registering them with the system from Settings (and
//! dropping them while a box records a new one), and acting on a press in the next frame.

use crate::app::{How, Pick, ShelfApp, Tab};
use crate::platform;
use crate::store::{self, Store};
use crate::sync::LockExt;
use crate::tours::TourEvent;
use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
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
            crate::folder_tree::pick_label(&s.folders, f.id),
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

/// Why a shortcut can't be a global one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Not something the shortcut library can read (its words).
    Unreadable(String),
    /// A plain key (or Shift + key) would fire while typing anywhere.
    NeedsModifier,
    /// A combination the system and other apps rely on (copy, paste, undo, switching apps…).
    Reserved,
}

/// Combinations kept for the system and other apps. Taking one as a global shortcut would
/// swallow it everywhere (⌘V would paste a snippet instead of the clipboard).
///
/// Kept short on purpose: `apply` also checks stored shortcuts, so anything listed here stops
/// working for someone who set it before. Ordinary launcher keys (⌥Space, ⌃Space) stay allowed;
/// only ⌘Space (Spotlight; the Windows key + Space switches the keyboard layout) is kept.
fn reserved(mods: Modifiers, key: Code) -> bool {
    use Code::*;
    let ctrl_or_cmd = mods == Modifiers::CONTROL || mods == Modifiers::META;
    let with_shift =
        mods == Modifiers::CONTROL | Modifiers::SHIFT || mods == Modifiers::META | Modifiers::SHIFT;
    (ctrl_or_cmd && matches!(key, KeyC | KeyV | KeyX | KeyZ | KeyA | KeyQ | KeyW | Tab))
        || (mods == Modifiers::META && key == Space)
        || (with_shift && matches!(key, KeyZ | Tab))
        || (mods == Modifiers::ALT && matches!(key, Tab | F4))
}

/// A function key (F1…F35): fine alone, nothing types it.
fn function_key(key: Code) -> bool {
    let name = format!("{key:?}");
    name.len() >= 2 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit())
}

/// The one rule for what may be a global shortcut, wherever it comes from: recorded in a box
/// (`shortcuts::combo_check`), brought in with an imported file (`importer::merge_folders`), or
/// read from the stored settings and snippets (`HotkeysState::apply`). It needs ⌘, ⌃ or ⌥ (a
/// function key may be alone), and must not be a combination the system relies on.
pub(crate) fn check_shortcut(text: &str) -> Result<HotKey, Refused> {
    let h = HotKey::from_str(text.trim()).map_err(|e| Refused::Unreadable(e.to_string()))?;
    let real = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    if !h.mods.intersects(real) && !function_key(h.key) {
        return Err(Refused::NeedsModifier);
    }
    if reserved(h.mods, h.key) {
        return Err(Refused::Reserved);
    }
    Ok(h)
}

/// Why `text` was refused, in a sentence: shown by the recorder when the keys pressed can't be
/// a shortcut, and (after the shortcut's name) by Settings and the banners.
pub(crate) fn refused_text(text: &str, why: &Refused) -> String {
    let keys = platform::pretty_hotkey(text);
    match why {
        Refused::Unreadable(e) => e.clone(),
        Refused::NeedsModifier => crate::i18n::tf(
            crate::theme::per_os(
                "{} needs ⌘, ⌃ or ⌥, or it would fire while typing",
                "{} needs Ctrl, Alt or Win, or it would fire while typing",
            ),
            &[&keys],
        ),
        Refused::Reserved => crate::i18n::tf(
            "{} is kept for the system and other apps (copy, paste, undo, switching apps)",
            &[&keys],
        ),
    }
}

/// The sentence Settings and the banners show for a refused shortcut.
fn refusal(label: &str, text: &str, why: &Refused) -> String {
    format!("{label}: {}", refused_text(text, why))
}

/// A shortcut `apply` registers.
struct Planned {
    label: String,
    text: String,
    key: HotKey,
    target: HotTarget,
}

/// What `apply` registers out of `wanted`: the shortcuts that pass `check_shortcut` (the first
/// of two alike wins), and a sentence for each one left out.
fn plan(wanted: Vec<(String, String, HotTarget)>) -> (Vec<Planned>, Vec<String>) {
    let mut keep: Vec<Planned> = Vec::new();
    let mut errors = Vec::new();
    for (label, text, target) in wanted {
        if text.is_empty() {
            continue;
        }
        match check_shortcut(&text) {
            Ok(h) if keep.iter().any(|p| p.key.id() == h.id()) => {
                errors.push(crate::i18n::tf(
                    "{}: {} is already used by another shortcut",
                    &[&label, &platform::pretty_hotkey(&text)],
                ));
            }
            Ok(key) => keep.push(Planned {
                label,
                text,
                key,
                target,
            }),
            Err(why) => errors.push(refusal(&label, &text, &why)),
        }
    }
    (keep, errors)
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
        // Checked on every apply, so a stored file holding a shortcut the rule refuses (edited
        // by hand, or written before the rule) never registers it, at start or later.
        let (keep, mut errors) = plan(wanted(&store.lock_or_recover()));
        for Planned {
            label,
            text,
            key,
            target,
        } in keep
        {
            match hk.manager.register(key) {
                Ok(()) => hk.registered.push((key, target)),
                Err(e) => {
                    errors.push(format!("{label}: {} ({e})", platform::pretty_hotkey(&text)));
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Security review: the one rule every source of a shortcut goes through.
    #[test]
    fn plain_keys_and_system_combinations_are_refused() {
        for bare in [
            "Enter",
            "Escape",
            "Tab",
            "Space",
            "KeyA",
            "A",
            "Shift+KeyA",
            "Shift+Tab",
        ] {
            assert_eq!(
                check_shortcut(bare).err(),
                Some(Refused::NeedsModifier),
                "{bare}"
            );
        }
        for system in [
            "CmdOrCtrl+V",
            "CmdOrCtrl+C",
            "Cmd+X",
            "Ctrl+Z",
            "Cmd+Shift+Z",
            "Ctrl+A",
            "Cmd+Q",
            "Ctrl+W",
            "Cmd+Tab",
            "Ctrl+Shift+Tab",
            "Cmd+Space",
            "Alt+Tab",
            "Alt+F4",
        ] {
            assert_eq!(
                check_shortcut(system).err(),
                Some(Refused::Reserved),
                "{system}"
            );
        }
        assert!(matches!(
            check_shortcut("Cmd+Nope"),
            Err(Refused::Unreadable(_))
        ));
        // The defaults, the samples, function keys alone and other mixes are fine.
        for fine in [
            "CmdOrCtrl+Shift+V",
            "CmdOrCtrl+Shift+B",
            "CmdOrCtrl+Alt+R",
            "Ctrl+Alt+V",
            "Cmd+Ctrl+Shift+P",
            "F5",
            "Shift+F12",
            " CmdOrCtrl+Alt+K ",
            // Common launcher keys people set on purpose before the rule: still allowed.
            "Alt+Space",
            "Ctrl+Space",
            "Ctrl+Alt+Space",
        ] {
            assert!(check_shortcut(fine).is_ok(), "{fine}");
        }
    }

    /// Security review: a stored settings or snippets file that already holds a refused
    /// shortcut (edited by hand, or imported before the rule) never registers it at start.
    #[test]
    fn stored_shortcuts_the_rule_refuses_are_never_registered() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let mut s = Store::empty(None);
        s.folders.push(store::Folder {
            id: 1,
            name: "Pack".into(),
            enabled: true,
            hotkey: "Enter".into(),
            snippets: vec![
                store::Snippet {
                    id: 2,
                    title: "paste".into(),
                    hotkey: "CmdOrCtrl+V".into(),
                    ..Default::default()
                },
                store::Snippet {
                    id: 3,
                    title: "fine".into(),
                    hotkey: "CmdOrCtrl+Alt+K".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        let (keep, errors) = plan(wanted(&s));
        let targets: Vec<HotTarget> = keep.iter().map(|p| p.target).collect();
        assert!(targets.contains(&HotTarget::Snippet(3)));
        assert!(targets.contains(&HotTarget::Action(HotAction::History)));
        assert!(!targets.contains(&HotTarget::Folder(1)));
        assert!(!targets.contains(&HotTarget::Snippet(2)));
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].starts_with("Pack: ") && errors[0].contains("fire while typing"));
        assert!(errors[1].starts_with("paste: ") && errors[1].contains("kept for the system"));
    }
}
