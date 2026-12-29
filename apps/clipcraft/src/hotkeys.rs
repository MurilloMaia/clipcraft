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
    /// Which shortcuts they are (refused, shared with another, or taken by the system or
    /// another app): Settings → Shortcuts says so on the row.
    pub(crate) failed: Vec<HotTarget>,
    /// A paste queue is running (#257): only then is its "Paste next" shortcut registered, so
    /// the keys stay free for other apps the rest of the time.
    pub(crate) queue_active: bool,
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
            failed: Vec::new(),
            queue_active: false,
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
        let all = wanted(&store.lock_or_recover());
        let (keep, mut errors) = plan(all.clone());
        self.failed = all
            .iter()
            .filter(|(_, text, target)| {
                !text.is_empty() && !keep.iter().any(|p| p.target == *target)
            })
            .map(|(_, _, target)| *target)
            .collect();
        for Planned {
            label,
            text,
            key,
            target,
        } in keep
        {
            if target == HotTarget::Action(HotAction::QueueNext) && !self.queue_active {
                continue;
            }
            match hk.manager.register(key) {
                Ok(()) => hk.registered.push((key, target)),
                Err(e) => {
                    errors.push(format!("{label}: {} ({e})", platform::pretty_hotkey(&text)));
                    self.failed.push(target);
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

    /// Is this target registered with the system right now?
    pub(crate) fn registered(&self, target: HotTarget) -> bool {
        self.global
            .as_ref()
            .is_some_and(|h| h.registered.iter().any(|(_, t)| *t == target))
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

/// The key and modifiers (as egui reads them) that step back in the pop-up (#231): the open
/// shortcut with ⇧ added, or ⌥ added when it already has ⇧ (the default does). The global
/// shortcut can't carry them: the system only fires the exact combination registered, so the
/// extra key reaches the window as an ordinary key press. None for a shortcut that has both,
/// can't be read, or uses the Windows / Super key (egui doesn't see it).
pub(crate) fn reverse_combo(text: &str) -> Option<(egui::Key, egui::Modifiers)> {
    let h = check_shortcut(text).ok()?;
    let mac = cfg!(target_os = "macos");
    if h.mods.contains(Modifiers::META) && !mac {
        return None;
    }
    let mut mods = h.mods;
    if !mods.contains(Modifiers::SHIFT) {
        mods |= Modifiers::SHIFT;
    } else if !mods.contains(Modifiers::ALT) {
        mods |= Modifiers::ALT;
    } else {
        return None;
    }
    let name = format!("{:?}", h.key);
    let name = name
        .strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .unwrap_or(&name);
    let key = egui::Key::ALL
        .iter()
        .copied()
        .find(|k| crate::shortcuts::key_name(*k) == name)?;
    let mac_cmd = mac && mods.contains(Modifiers::META);
    let ctrl = mods.contains(Modifiers::CONTROL);
    Some((
        key,
        egui::Modifiers {
            alt: mods.contains(Modifiers::ALT),
            ctrl,
            shift: mods.contains(Modifiers::SHIFT),
            mac_cmd,
            command: if mac { mac_cmd } else { ctrl },
        },
    ))
}

/// "Paste when I let go of the shortcut keys" (#231): the modifiers the open shortcut needs
/// and whether the shortcut was pressed again to step to an item. The pop-up checks the
/// keyboard every frame while this is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseWatch {
    pub need: crate::shortcuts::Mods,
    /// The shortcut stepped to another item: only then does letting go paste (a quick tap that
    /// just opens the pop-up never pastes what is on top).
    pub stepped: bool,
}

/// What a frame of watching decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReleaseStep {
    /// The keys are still down.
    Wait,
    /// They were let go after stepping: paste the item the pop-up stopped on.
    Paste,
    /// Stop watching: they were let go without stepping, or the system can't tell.
    Off,
}

impl ReleaseWatch {
    /// The watch for `text`, a stored shortcut: None when it has no modifier to let go of (a
    /// function key alone) or can't be read.
    pub(crate) fn for_shortcut(text: &str, stepped: bool) -> Option<Self> {
        let h = check_shortcut(text).ok()?;
        let need = crate::shortcuts::Mods {
            ctrl: h.mods.contains(Modifiers::CONTROL),
            alt: h.mods.contains(Modifiers::ALT),
            shift: h.mods.contains(Modifiers::SHIFT),
            cmd: h.mods.contains(Modifiers::META),
        };
        (need.ctrl || need.alt || need.shift || need.cmd).then_some(Self { need, stepped })
    }

    /// One look at the keyboard (`held`: the modifiers down now, None where the system doesn't
    /// say). Pastes once none of the shortcut's modifiers is down any more.
    pub(crate) fn update(&self, held: Option<crate::shortcuts::Mods>) -> ReleaseStep {
        let Some(h) = held else {
            return ReleaseStep::Off;
        };
        let n = self.need;
        let still =
            (n.ctrl && h.ctrl) || (n.alt && h.alt) || (n.shift && h.shift) || (n.cmd && h.cmd);
        if still {
            ReleaseStep::Wait
        } else if self.stepped {
            ReleaseStep::Paste
        } else {
            ReleaseStep::Off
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
    /// Paste the next item of a paste queue (#257).
    QueueNext,
}

impl HotAction {
    pub const ALL: [HotAction; 6] = [
        HotAction::History,
        HotAction::Snippets,
        HotAction::Secrets,
        HotAction::Clear,
        HotAction::Settings,
        HotAction::QueueNext,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HotAction::History => crate::i18n::t("Open history"),
            HotAction::Snippets => crate::i18n::t("Snippets"),
            HotAction::Secrets => crate::i18n::t("Secrets"),
            HotAction::Clear => crate::i18n::t("Clear history"),
            HotAction::Settings => crate::i18n::t("Open settings"),
            HotAction::QueueNext => crate::i18n::t("Paste next, one by one"),
        }
    }

    pub fn setting(self, st: &mut store::Settings) -> &mut String {
        match self {
            HotAction::History => &mut st.hotkey_history,
            HotAction::Snippets => &mut st.hotkey_snippets,
            HotAction::Secrets => &mut st.hotkey_secrets,
            HotAction::Clear => &mut st.hotkey_clear,
            HotAction::Settings => &mut st.hotkey_settings,
            HotAction::QueueNext => &mut st.hotkey_queue,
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
        // "Test it" on Settings → Shortcuts: the press only says it was heard.
        if let (Some((id, false)), Some(HotTarget::Action(a))) = (self.keys.editor.testing, target)
            && crate::settings_ui::keymap_page::id_of(a) == id
        {
            self.keys.editor.testing = Some((id, true));
            return;
        }
        // Before acting, as a tour step waiting for it sees it (tours spec §3.5).
        match target {
            Some(HotTarget::Action(a)) => self.tours.observe(TourEvent::HotkeyPressed(a)),
            Some(HotTarget::Folder(_)) => self.tours.observe(TourEvent::FolderHotkey),
            Some(HotTarget::Snippet(_)) | None => {}
        }
        if target == Some(HotTarget::Action(HotAction::QueueNext)) {
            // "Paste next" while pasting one by one (#257): paste this one and move on, or only
            // move on when pasting isn't automatic.
            let paste =
                crate::app::pastes_on_choosing(self.store.lock_or_recover().settings.auto_paste);
            self.queue_next(ctx, paste);
            return;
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
        // The open shortcut again, with the pop-up already showing that list: one item down
        // (⇧ added, or ⌥ when it has ⇧: one up, read by the pop-up's own keys), #231.
        if popup_mode
            && let Some(tab) = action.and_then(popup_tab_of)
            && self.popup.open.as_ref().is_some_and(|p| p.tab == tab)
        {
            self.step_popup(ctx, 1);
            return;
        }
        match action {
            Some(HotAction::History) if popup_mode => {
                self.open_popup(ctx, crate::popup::PopupTab::History);
                self.arm_release(crate::popup::PopupTab::History, false);
                return;
            }
            Some(HotAction::Snippets) if popup_mode => {
                self.open_popup(ctx, crate::popup::PopupTab::Snippets);
                self.arm_release(crate::popup::PopupTab::Snippets, false);
                return;
            }
            Some(HotAction::History) => {
                self.tab = Tab::History;
                self.history.clear_search();
                self.history.selected = None;
            }
            Some(HotAction::Snippets) => self.tab = Tab::Snippets,
            Some(HotAction::Secrets) => self.tab = Tab::Secrets,
            Some(HotAction::Settings) => self.tab = Tab::Settings,
            Some(HotAction::Clear) => {
                self.request_clear(ctx);
                return;
            }
            Some(HotAction::QueueNext) | None => return,
        }
        self.history.focus_search = true;
        self.show_full_from(ctx, crate::tours::ShownFrom::Hotkey);
    }
}

/// The pop-up list a global shortcut opens, for the two that open one.
fn popup_tab_of(a: HotAction) -> Option<crate::popup::PopupTab> {
    match a {
        HotAction::History => Some(crate::popup::PopupTab::History),
        HotAction::Snippets => Some(crate::popup::PopupTab::Snippets),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
