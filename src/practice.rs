//! Practice mode (docs/specs/tours.md §4.2–4.4, §5.6): a practice tour runs on a memory-only
//! store with sample items, swapped in for the real one, so a tour can never add to, change or
//! delete the person's history, Snippets or Secrets, write the system clipboard or touch the
//! system vault.
//!
//! * [`ShelfApp::enter_practice`] builds the practice store ([`tour_store`]) and swaps it into
//!   `ShelfApp::store`. Every screen draws, and every action writes, that store from then on.
//!   The background threads (watcher, saver, update check) hold their own clones of the
//!   **real** `Arc`, so copies made during a tour are still saved for real.
//! * [`Sandbox`] keeps the real store meanwhile. [`ShelfApp::real_store`] is what the places
//!   that act on the world outside the window use: the global shortcuts, the tray, saving,
//!   Pause, the window and Dock behaviour, the update check, the files' state.
//! * [`ShelfApp::leave_practice`] puts the real store back and drops the practice one. Both
//!   swaps run [`ShelfApp::reset_item_state`], so no Undo, selection or cached picture crosses
//!   from one store to the other.
//! * `pick` only pretends ([`ShelfApp::practice_pick`]); the clipboard writes, the paste key
//!   press, Clear history's clipboard wipe, the file dialogs, "Start when I log in" and Restore
//!   factory settings each refuse in practice mode, and Settings is read-only. The test
//!   `guarded_calls_stay_guarded` keeps every one of them guarded.
//! * Each frame [`ShelfApp::practice_logic`] mirrors the real store's Pause and "Ignore next
//!   copy", notices real copies (`CopyMark`) and mirrors saved ones into the practice list, and
//!   expires the practice store's temporary items itself, without any clipboard wipe.
//!
//! The overlay and the tours themselves (T2, T4, T7–T9) build on this: they start a practice
//! tour with `enter_practice`, keep [`Sandbox::progress`] and [`Sandbox::target`] up to date,
//! and drain [`Sandbox::events`] into the run.

use crate::app::{How, Pick, ShelfApp};
use crate::hotkeys::{HotAction, HotTarget};
use crate::store::{Clip, ClipData, LastCopy, Sensitive, Store, now_secs, secret_hash};
use crate::sync::LockExt;
use crate::toast::ToastKind;
use crate::tours::{ItemKind, NotSaved, PickedFrom, Progress, Tour, TourEvent};
use eframe::egui::{self, ViewportCommand};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Practice ids start this far above the real store's largest id (§4.2). Real ids grow by one
/// per copy, so they never reach the practice range during a tour.
pub(crate) const PRACTICE_BASE: u64 = 1 << 40;

/// The item a step points at never expires under it: its time is kept at least this far ahead.
pub(crate) const KEEP_AHEAD_SECS: u64 = 60;

/// The sample card number and password remove themselves this soon, so the `temporary` tour
/// can show an item going away (§4.2).
pub(crate) const SAMPLE_CARD_SECS: u64 = 45;
pub(crate) const SAMPLE_PASSWORD_SECS: u64 = 90;

/// What the watcher last recorded in the real store, compared frame to frame to notice copies
/// (§4.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CopyMark {
    /// `Store::last_seen`: the hash of the newest clipboard content seen.
    pub(crate) last_seen: u64,
    /// `Store::last_copy.at`.
    pub(crate) copy_at: u64,
    /// The real top item's (id, created).
    pub(crate) top: Option<(u64, u64)>,
    /// "Ignore next copy" was on: a copy that turns it off was taken by it.
    pub(crate) ignore_next: bool,
}

impl CopyMark {
    pub(crate) fn of(s: &Store) -> CopyMark {
        CopyMark {
            last_seen: s.last_seen,
            copy_at: s.last_copy.at,
            top: s.clips.first().map(|c| (c.id, c.created)),
            ignore_next: s.ignore_next,
        }
    }

    /// Was a copy seen since `before`? A `last_seen` set to 0 isn't one: the watcher does that
    /// after wiping an expired secret from the clipboard.
    fn copy_since(&self, before: &CopyMark) -> bool {
        (self.last_seen != before.last_seen && self.last_seen != 0)
            || self.copy_at != before.copy_at
    }
}

/// Practice mode's state while it is on.
pub(crate) struct Sandbox {
    /// The real store, swapped out of `ShelfApp::store` (the background threads hold it too).
    pub(crate) real: Arc<Mutex<Store>>,
    /// The tour practice mode is for (None: a `CLIPCRAFT_PRACTICE` check picture).
    pub(crate) tour: Option<&'static Tour>,
    /// What to record for that tour when practice mode is left from outside the tour (quitting,
    /// the tray, an unrelated shortcut, the banner's Leave tour): where it can be resumed. The
    /// overlay keeps it at the current step (T2).
    pub(crate) progress: Progress,
    /// The sample items' ids: they carry the Sample badge. Mirrored copies don't (§5.6).
    pub(crate) samples: HashSet<u64>,
    /// Practice id → the real id it was mirrored from (§4.4).
    pub(crate) mirrored: HashMap<u64, u64>,
    /// The item the current step points at: it never expires under the step (§4.6).
    pub(crate) target: Option<u64>,
    /// What practice mode itself noticed (real copies, simulated picks), for the tour to read.
    pub(crate) events: Vec<TourEvent>,
    /// The real store's mark as of the last frame.
    seen: CopyMark,
    /// A copy seen last frame whose save isn't known yet: the mark from before it.
    unsettled: Option<CopyMark>,
    /// When the practice store's items were last expired (seconds): at most once a second.
    pub(crate) last_expire: u64,
    /// For leaving practice mode where no context is at hand (`before_quit`).
    ctx: egui::Context,
}

/// The largest id the real store has given out, of any kind.
fn largest_id(s: &Store) -> u64 {
    let clips = s.clips.iter().map(|c| c.id);
    let folders = s.folders.iter().map(|f| f.id);
    let snippets = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|x| x.id));
    let secrets = s.secrets.iter().map(|x| x.id);
    clips
        .chain(folders)
        .chain(snippets)
        .chain(secrets)
        .chain(std::iter::once(s.next_id.saturating_sub(1)))
        .max()
        .unwrap_or(0)
}

/// Give every item, folder, snippet and secret in `s` a new id from `base` on, once, with the
/// pictures, the memory vault and every secret reference rekeyed to match, and `next_id` after
/// the last. Returns old id → new id.
fn renumber(s: &mut Store, base: u64) -> HashMap<u64, u64> {
    let mut map = HashMap::new();
    let mut next = base;
    let mut give = |id: u64, map: &mut HashMap<u64, u64>| {
        map.entry(id).or_insert_with(|| {
            let n = next;
            next += 1;
            n
        });
    };
    for c in &s.clips {
        give(c.id, &mut map);
    }
    for f in &s.folders {
        give(f.id, &mut map);
        for sn in &f.snippets {
            give(sn.id, &mut map);
        }
    }
    for x in &s.secrets {
        give(x.id, &mut map);
    }
    let new = |id: u64| map.get(&id).copied().unwrap_or(id);
    for c in &mut s.clips {
        c.id = new(c.id);
        if let ClipData::Secret { secret_id } = &mut c.data {
            *secret_id = new(*secret_id);
            c.hash = secret_hash(*secret_id);
        }
    }
    for f in &mut s.folders {
        f.id = new(f.id);
        for sn in &mut f.snippets {
            sn.id = new(sn.id);
        }
    }
    for x in &mut s.secrets {
        x.id = new(x.id);
    }
    s.images = std::mem::take(&mut s.images)
        .into_iter()
        .map(|(id, img)| (new(id), img))
        .collect();
    let rekeyed = s.vault.rekey(&map);
    debug_assert!(rekeyed, "a practice store's vault is memory-only");
    s.next_id = base + map.len() as u64;
    map
}

/// The practice store (§4.2): the sample items of `views::demo_store`, its snippet folders and
/// sample secrets in a memory-only vault, and no data folder, so nothing in it is ever written.
/// Its settings are a clone of `real`'s, with the four that act on the outside world or delete
/// by age forced off. Every id is renumbered above `real`'s ([`PRACTICE_BASE`]). Returns it
/// with the sample items' ids.
pub(crate) fn tour_store(real: &Store) -> (Store, HashSet<u64>) {
    let mut s = crate::views::demo_store();
    s.settings = real.settings.clone();
    s.settings.clear_system_clipboard = false;
    s.settings.clear_clipboard_on_expire = false;
    s.settings.clear_on_quit = false;
    s.settings.max_age_days = 0;
    s.paused = real.paused;
    s.ignore_next = real.ignore_next;
    s.last_seen = 0;
    s.last_copy = LastCopy::default();
    let now = now_secs();
    for c in &mut s.clips {
        if let Some(e) = c.expires_at.as_mut() {
            *e = now
                + match c.sensitive {
                    Some(Sensitive::Card) => SAMPLE_CARD_SECS,
                    _ => SAMPLE_PASSWORD_SECS,
                };
        }
    }
    renumber(&mut s, PRACTICE_BASE + largest_id(real));
    s.dirty = false;
    let samples = s.clips.iter().map(|c| c.id).collect();
    (s, samples)
}

/// Why a copy the watcher saw wasn't saved: the first that applies (§4.4).
fn not_saved(before: &CopyMark, real: &Store) -> NotSaved {
    if real.paused {
        NotSaved::Paused
    } else if before.ignore_next && !real.ignore_next {
        NotSaved::IgnoreNext
    } else if !real.last_copy.saved {
        match real.last_copy.reason {
            "excluded app" => NotSaved::ExcludedApp,
            "marked short-lived" => NotSaved::ShortLived,
            "from another device" => NotSaved::OtherDevice,
            _ => NotSaved::Rules,
        }
    } else {
        NotSaved::Rules
    }
}

/// What a copy seen in the real store came to.
enum Seen {
    /// Saved, as this item (now the real top one), with its picture.
    Saved(Clip, Option<Arc<(usize, usize, Vec<u8>)>>),
    NotSaved(NotSaved),
}

impl Sandbox {
    /// Notice a copy in the real store (§4.4): a copy was seen when `last_seen` or
    /// `last_copy.at` changed; it was saved when the real top item changed, by id or by
    /// `created` (a re-copy keeps its id). The save is looked for in the frame the copy is seen
    /// and in the next one. A saved copy is mirrored into `practice`.
    fn watch(&mut self, practice: &Mutex<Store>) {
        let seen = {
            let real = self.real.lock_or_recover();
            let mark = CopyMark::of(&real);
            let open = match self.unsettled.take() {
                Some(before) => Some((before, true)),
                None if mark.copy_since(&self.seen) => Some((self.seen, false)),
                None => None,
            };
            self.seen = mark;
            let Some((before, second)) = open else {
                return;
            };
            if mark.top != before.top {
                let Some(c) = real.clips.first().cloned() else {
                    return;
                };
                let img = real.images.get(&c.id).cloned();
                Seen::Saved(c, img)
            } else if second {
                Seen::NotSaved(not_saved(&before, &real))
            } else {
                self.unsettled = Some(before);
                return;
            }
        };
        let event = match seen {
            Seen::Saved(c, img) => {
                let recopy = c.copies > 1;
                self.mirror(&mut practice.lock_or_recover(), c, img);
                TourEvent::CopySeen {
                    saved: true,
                    recopy,
                    reason: None,
                }
            }
            Seen::NotSaved(why) => TourEvent::CopySeen {
                saved: false,
                recopy: false,
                reason: Some(why),
            },
        };
        self.events.push(event);
    }

    /// Put the real item `c` at the top of the practice list (§4.4): with a fresh practice id
    /// the first time, or by moving the copy already mirrored from it. Pictures share their
    /// `Arc`; temporary items keep their time and expire with the practice store. A saved
    /// secret's name-only item isn't mirrored: its value lives in the real vault, which
    /// practice mode never reads.
    fn mirror(&mut self, p: &mut Store, mut c: Clip, img: Option<Arc<(usize, usize, Vec<u8>)>>) {
        if c.secret_id().is_some() {
            return;
        }
        let real_id = c.id;
        let known = self
            .mirrored
            .iter()
            .find(|(pid, rid)| **rid == real_id && p.clips.iter().any(|x| x.id == **pid))
            .map(|(pid, _)| *pid);
        let pid = match known {
            Some(pid) => {
                if let Some(pos) = p.clips.iter().position(|x| x.id == pid) {
                    p.clips.remove(pos);
                }
                pid
            }
            None => p.new_id(),
        };
        c.id = pid;
        if let Some(img) = img {
            p.images.insert(pid, img);
        }
        p.clips.insert(0, c);
        self.mirrored.insert(pid, real_id);
        p.touch();
    }

    /// The practice store's own expiry (§4.2): only the watcher expires the real store, so
    /// practice mode expires its items here, at most once a second. The item the step points
    /// at is kept [`KEEP_AHEAD_SECS`] ahead first. Afterwards the expired hashes and clipboard
    /// wipes are dropped: the UI thread never acts on them, so no practice item can make the
    /// app wipe the system clipboard.
    fn expire(&mut self, practice: &Mutex<Store>, now: u64) {
        if now <= self.last_expire {
            return;
        }
        self.last_expire = now;
        let mut s = practice.lock_or_recover();
        if let Some(t) = self.target
            && let Some(c) = s.clips.iter_mut().find(|c| c.id == t)
            && let Some(e) = c.expires_at.as_mut()
        {
            *e = (*e).max(now + KEEP_AHEAD_SECS);
        }
        s.expire(now);
        s.expired_hashes.clear();
        s.clipboard_wipes.clear();
    }
}

/// May this global shortcut act in practice mode, on the practice store? Only those a tour step
/// can wait for: History and Snippets, which open the pop-up. Any other leaves the tour first
/// (§4.3).
pub(crate) fn kept_in_practice(target: Option<HotTarget>) -> bool {
    matches!(
        target,
        Some(HotTarget::Action(HotAction::History | HotAction::Snippets))
    )
}

/// The words for something practice mode doesn't allow.
pub(crate) fn blocked_tip() -> &'static str {
    crate::i18n::t("Not available while you practise")
}

/// The toast for an action practice mode doesn't allow (a file dialog asked for anyway).
pub(crate) fn blocked_toast() -> (ToastKind, String, Option<String>) {
    (ToastKind::Info, blocked_tip().to_string(), None)
}

/// A control practice mode doesn't allow (Import…, Export…): drawn disabled, with the tooltip
/// "Not available while you practise", while `practising`.
pub(crate) fn guard(
    ui: &mut egui::Ui,
    practising: bool,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    if !practising {
        return add(ui);
    }
    ui.add_enabled_ui(false, add)
        .inner
        .on_disabled_hover_text(blocked_tip())
}

impl ShelfApp {
    /// Is practice mode on?
    pub(crate) fn practising(&self) -> bool {
        self.practice.is_some()
    }

    /// The real store: the sandbox's while practice mode is on, else `store`. What acts on the
    /// world outside the window uses this (§4.2).
    pub(crate) fn real_store(&self) -> &Arc<Mutex<Store>> {
        self.practice.as_ref().map_or(&self.store, |p| &p.real)
    }

    /// Is `id` one of practice mode's sample items?
    pub(crate) fn is_sample(&self, id: u64) -> bool {
        self.practice
            .as_ref()
            .is_some_and(|p| p.samples.contains(&id))
    }

    /// Start practice mode for `tour` (§4.2): build the practice store, swap it in, and reset
    /// what the screens held from the real one. Starting it again leaves the earlier one first.
    pub(crate) fn enter_practice(&mut self, ctx: &egui::Context, tour: Option<&'static Tour>) {
        if self.practising() {
            self.leave_practice_keeping_place();
        }
        // The pop-up is put back on the store it was opened on.
        self.restore_full_layout(ctx);
        let (practice, samples, seen) = {
            let real = self.store.lock_or_recover();
            let (practice, samples) = tour_store(&real);
            (practice, samples, CopyMark::of(&real))
        };
        assert!(
            practice.data_dir.is_none(),
            "a practice store has no data folder"
        );
        let progress = Progress::InProgress {
            step: tour
                .and_then(|t| t.steps.first())
                .map_or_else(String::new, |s| s.key.to_string()),
        };
        let real = std::mem::replace(&mut self.store, Arc::new(Mutex::new(practice)));
        self.practice = Some(Sandbox {
            real,
            tour,
            progress,
            samples,
            mirrored: HashMap::new(),
            target: None,
            events: Vec::new(),
            seen,
            unsettled: None,
            last_expire: 0,
            ctx: ctx.clone(),
        });
        self.reset_item_state(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Title(
            crate::i18n::t("ClipCraft — Practice").to_string(),
        ));
    }

    /// End practice mode (every way out: Done, Skipped, Leave, quitting, the tray, an unrelated
    /// shortcut): put the real store back, reset the screens' item state again, and drop the
    /// practice store, sample secrets and all. Records nothing: the tour's own buttons do that.
    pub(crate) fn leave_practice(&mut self) {
        let Some(ctx) = self.practice.as_ref().map(|p| p.ctx.clone()) else {
            return;
        };
        self.restore_full_layout(&ctx);
        let Some(sandbox) = self.practice.take() else {
            return;
        };
        self.store = sandbox.real;
        self.reset_item_state(&ctx);
        ctx.send_viewport_cmd(ViewportCommand::Title("ClipCraft".to_string()));
    }

    /// Leave practice mode from outside the tour (quitting, the tray, an unrelated shortcut,
    /// the banner): the tour is recorded as in progress where it was, in the **real** store's
    /// settings, so it can be resumed (§3.8, §4.6).
    pub(crate) fn leave_practice_keeping_place(&mut self) {
        if let Some(p) = &self.practice
            && let Some(tour) = p.tour
        {
            let mut real = p.real.lock_or_recover();
            real.settings
                .tours
                .set_progress(tour, p.progress.clone(), now_secs());
            real.touch();
        }
        self.leave_practice();
    }

    /// Reset everything that holds ids or results from the store that was live (§4.2): run on
    /// every swap, entering and leaving. An Undo from before a swap would restore its item into
    /// the other store; a selection, a reveal or a cached picture would point into it.
    pub(crate) fn reset_item_state(&mut self, ctx: &egui::Context) {
        self.toasts.undo = None;
        self.media.textures.clear();
        let filter = self.history.filter;
        self.history = Default::default();
        self.history.filter = filter;
        self.snippets = Default::default();
        crate::snippets_ui::set_popover_open(ctx, false);
        self.secrets = Default::default();
        let mode = self.queries.mode;
        self.queries = Default::default();
        self.queries.mode = mode;
        self.dialogs.confirm_clear = false;
        self.dialogs.confirm_set_aside = None;
        self.dialogs.reset = None;
        self.settings.app_picker = None;
        self.settings.exclude_sel = None;
        self.settings.exclude_new.clear();
        self.settings.pattern_new.clear();
        self.settings.login_error = None;
        self.recorder.key = None;
    }

    /// Once a frame in practice mode (§4.2, §4.4): show the real Pause and "Ignore next copy",
    /// notice real copies and mirror the saved ones, and expire the practice items.
    pub(crate) fn practice_logic(&mut self) {
        let practice = Arc::clone(&self.store);
        let Some(p) = &mut self.practice else {
            return;
        };
        let (paused, ignore_next) = {
            let r = p.real.lock_or_recover();
            (r.paused, r.ignore_next)
        };
        {
            let mut s = practice.lock_or_recover();
            s.paused = paused;
            s.ignore_next = ignore_next;
        }
        p.watch(&practice);
        p.expire(&practice, now_secs());
    }

    /// `pick` in practice mode (§4.3): nothing is written to the system clipboard and no key is
    /// pressed. The row flashes, the use counts in the practice store, the pick is noted for
    /// the tour, and a toast says nothing was pasted. From the pop-up, the full window comes
    /// back without hiding.
    pub(crate) fn practice_pick(&mut self, ctx: &egui::Context, item: Pick, how: How) {
        let kind = match item {
            Pick::Clip(id) => {
                self.history.flash = Some((id, ctx.input(|i| i.time)));
                let mut s = self.store.lock_or_recover();
                let secret = s
                    .clips
                    .iter()
                    .any(|c| c.id == id && c.secret_id().is_some());
                s.mark_used(id);
                if secret {
                    ItemKind::Secret
                } else {
                    ItemKind::Clip
                }
            }
            Pick::Snippet(_) => ItemKind::Snippet,
            Pick::Secret(_) => ItemKind::Secret,
        };
        let from = if self.popup.open.is_some() {
            PickedFrom::Popup
        } else {
            PickedFrom::Window
        };
        if let Some(p) = &mut self.practice {
            p.events.push(TourEvent::Picked { from, how, kind });
        }
        self.toasts
            .info(ctx, crate::i18n::t("Practice: nothing was pasted"));
        self.restore_full_layout(ctx);
    }

    /// The practice banner at the top of the content, on every screen (§5.6), with Leave tour.
    pub(crate) fn practice_banner(&mut self, ui: &mut egui::Ui) {
        if !self.practising() {
            return;
        }
        let mut leave = false;
        egui::Panel::top("practice-banner")
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 12,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                leave = crate::widgets::banner(
                    ui,
                    crate::widgets::BannerKind::Info,
                    crate::icons::Icon::Info,
                    crate::i18n::t(
                        "You're practising with sample items. Nothing here changes your real history.",
                    ),
                    Some("Leave tour"),
                    None,
                )
                .action;
            });
        if leave {
            self.leave_practice_keeping_place();
        }
    }

    /// Settings' own banner in practice mode (§4.3): it can't be changed, and why.
    pub(crate) fn practice_settings_banner(&mut self, ui: &mut egui::Ui) {
        if !self.practising() {
            return;
        }
        let leave = crate::widgets::banner(
            ui,
            crate::widgets::BannerKind::Info,
            crate::icons::Icon::Info,
            crate::i18n::t(
                "You're practising, so settings can't be changed. Leave the tour to change them.",
            ),
            Some("Leave tour"),
            None,
        )
        .action;
        ui.add_space(8.0);
        if leave {
            self.leave_practice_keeping_place();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Tab;
    use crate::app::tests::{app_frame, test_app};
    use crate::secrets::Vault;
    use crate::store::{AppRef, hash_image};
    use crate::tours::{SandboxKind, Step, StepKind, TourId, Wait};
    use eframe::egui::{pos2, vec2};
    use std::path::{Path, PathBuf};

    static STEPS: [Step; 2] = [
        Step {
            key: "delete-one",
            kind: StepKind::Do,
            wait: Wait::Next,
            ..Step::BLANK
        },
        Step {
            key: "undo",
            kind: StepKind::Do,
            wait: Wait::Next,
            ..Step::BLANK
        },
    ];

    /// A practice tour for the tests (the catalogue comes with T4 and T7–T9).
    static DELETE: Tour = Tour {
        id: TourId::Delete,
        title: || "Delete, undo and clear",
        rev: 1,
        sandbox: SandboxKind::Practice,
        offer_on: None,
        steps: &STEPS,
    };

    /// A real store in a fresh data folder of its own (never the person's), with history (a
    /// pinned item, a picture), snippet folders with shortcuts and a secret in a memory vault,
    /// saved. Clear history and expiry would wipe the clipboard for real.
    fn real_store(name: &str) -> (PathBuf, Store) {
        let dir = crate::store::tests::test_dir(name);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = Vault::memory(HashMap::new());
        s.settings.clear_system_clipboard = true;
        s.settings.clear_clipboard_on_expire = true;
        s.settings.clear_on_quit = false;
        for t in ["first real copy", "second real copy", "third real copy"] {
            s.add_text(t.into());
        }
        s.clips[1].pinned = true;
        let rgba = vec![200u8; 4 * 4 * 4];
        let h = hash_image(4, 4, &rgba);
        s.add_image(4, 4, rgba, h);
        s.folders = crate::store::starter_folders(&mut s.next_id);
        s.folders[0].hotkey = "CmdOrCtrl+Alt+J".into();
        s.add_secret("Router", "correct horse").unwrap();
        s.save().unwrap();
        assert!(!s.dirty);
        (dir, s)
    }

    /// The app (as a check picture runs it, so nothing touches the system) on `real`.
    fn app_on(ctx: &egui::Context, real: Store) -> ShelfApp {
        let mut app = test_app(ctx);
        app.store = Arc::new(Mutex::new(real));
        app.history.selected = None;
        app
    }

    /// Every file under `dir`, with its bytes.
    fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    todo.push(p);
                } else {
                    let bytes = std::fs::read(&p).unwrap();
                    out.push((p, bytes));
                }
            }
        }
        out.sort();
        out
    }

    /// Everything the person would call their data, in memory: history, snippets, secrets
    /// (names and values), settings, the next id and the flags.
    fn snapshot(s: &Store) -> String {
        let values: Vec<(u64, String)> = s
            .secrets
            .iter()
            .map(|x| (x.id, s.vault.get(x.id).unwrap_or_default()))
            .collect();
        let images: std::collections::BTreeSet<&u64> = s.images.keys().collect();
        serde_json::to_string(&(
            (&s.clips, &s.folders, &s.secrets, values, &s.settings),
            (s.next_id, s.paused, s.ignore_next, s.last_seen, images),
        ))
        .unwrap()
    }

    fn frame(ctx: &egui::Context, app: &mut ShelfApp) {
        app.practice_logic();
        app_frame(ctx, app, vec2(1100.0, 680.0), Vec::new());
    }

    fn practice_ids(app: &ShelfApp) -> Vec<u64> {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .map(|c| c.id)
            .collect()
    }

    /// Everything a practice tour can do to the store it runs on, the way the screens do it.
    fn practise_everything(ctx: &egui::Context, app: &mut ShelfApp) {
        for tab in [Tab::History, Tab::Snippets, Tab::Secrets, Tab::Settings] {
            app.tab = tab;
            frame(ctx, app);
        }
        app.tab = Tab::History;
        let ids = practice_ids(app);
        let (snippet, secret) = {
            let s = app.store.lock_or_recover();
            (s.folders[0].snippets[0].id, s.secrets[0].id)
        };
        for how in [How::Use, How::CopyOnly, How::Paste] {
            app.pick(ctx, Pick::Clip(ids[0]), how);
            app.pick(ctx, Pick::Snippet(snippet), how);
            app.pick(ctx, Pick::Secret(secret), how);
        }
        // From the pop-up too.
        app.open_popup(ctx, crate::popup::PopupTab::History);
        frame(ctx, app);
        app.pick(ctx, Pick::Clip(ids[1]), How::Use);
        assert!(app.popup.open.is_none(), "the pop-up closed");
        app.toggle_pin(ids[2]);
        app.toggle_temporary(ids[3]);
        app.delete_clip(ctx, ids[4]);
        app.undo_delete(ctx);
        app.delete_clip(ctx, ids[5]);
        app.new_folder();
        app.delete_snippet(ctx, snippet);
        let new = crate::store::add_secret_in(&app.store, "Practice secret", "s3cret").unwrap();
        crate::store::change_secret_value_in(&app.store, new, "other").unwrap();
        crate::store::delete_secret_in(&app.store, secret).unwrap();
        let pic = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.is_image())
            .map(|c| c.id);
        if let Some(pic) = pic {
            app.store
                .lock_or_recover()
                .rename_clip(pic, "Renamed in practice");
        }
        app.request_clear(ctx);
        app.clear_history(true);
        app.clear_history(false);
        for tab in [Tab::History, Tab::Snippets, Tab::Secrets] {
            app.tab = tab;
            frame(ctx, app);
        }
    }

    /// §9.3: a practice tour, done twice through, changes nothing of the person's: not the
    /// files (byte for byte), not the real store in memory, not the clipboard. A real copy made
    /// during the tour is still saved for real.
    #[test]
    fn practice_mode_leaves_real_data_byte_for_byte() {
        let (dir, real) = real_store("practice-byte-for-byte");
        let before_files = files(&dir);
        let before = snapshot(&real);
        let ctx = egui::Context::default();
        let mut app = app_on(&ctx, real);
        for _ in 0..2 {
            app.enter_practice(&ctx, Some(&DELETE));
            assert!(app.practising());
            practise_everything(&ctx, &mut app);
            app.leave_practice();
            assert!(!app.practising());
        }
        assert_eq!(app.clipboard.writes, 0, "the clipboard was never written");
        {
            let mut s = app.store.lock_or_recover();
            assert!(!s.dirty, "nothing in the real store changed");
            s.save().unwrap();
            assert_eq!(snapshot(&s), before, "the real store in memory");
        }
        assert_eq!(
            files(&dir),
            before_files,
            "the files on disk, byte for byte"
        );

        // A real copy mid-tour: saved for real, mirrored into the practice list.
        app.enter_practice(&ctx, Some(&DELETE));
        {
            let mut r = app.real_store().lock_or_recover();
            r.add_text("copied during the tour".into());
            r.last_copy.at += 1;
        }
        frame(&ctx, &mut app);
        let top = app.store.lock_or_recover().clips[0]
            .text()
            .map(str::to_string);
        assert_eq!(top.as_deref(), Some("copied during the tour"));
        app.leave_practice();
        assert_eq!(
            app.store.lock_or_recover().clips[0].text(),
            Some("copied during the tour")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// §9.3: an Undo never crosses a swap, either way.
    #[test]
    fn undo_never_crosses_the_swap() {
        let ctx = egui::Context::default();
        let (dir, real) = real_store("practice-undo");
        let mut app = app_on(&ctx, real);
        let before = snapshot(&app.store.lock_or_recover());

        app.enter_practice(&ctx, Some(&DELETE));
        let sample = practice_ids(&app)[0];
        app.delete_clip(&ctx, sample);
        assert!(app.toasts.undo.is_some());
        app.leave_practice();
        assert!(app.toasts.undo.is_none(), "leaving dropped the Undo");
        app.toasts.current = None;
        app.undo_delete(&ctx);
        assert!(app.toasts.current.is_none(), "no “Restored”");
        assert_eq!(snapshot(&app.store.lock_or_recover()), before);
        assert!(!practice_ids(&app).contains(&sample));

        let real_id = practice_ids(&app)[0];
        app.delete_clip(&ctx, real_id);
        assert!(app.toasts.undo.is_some());
        app.enter_practice(&ctx, Some(&DELETE));
        assert!(app.toasts.undo.is_none(), "entering dropped the Undo");
        let practice_before = snapshot(&app.store.lock_or_recover());
        app.undo_delete(&ctx);
        assert_eq!(snapshot(&app.store.lock_or_recover()), practice_before);
        app.leave_practice();
        assert!(
            !practice_ids(&app).contains(&real_id),
            "the real deletion stands"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Copy `text` in the real store as the watcher would, and run one practice frame.
    fn real_copy(app: &mut ShelfApp, text: &str) {
        {
            let mut r = app.real_store().lock_or_recover();
            r.add_text(text.into());
            r.last_copy.at += 1;
        }
        app.practice_logic();
    }

    /// §9.3: practice ids never meet real ids, mirrored copies get fresh practice ids, and a
    /// re-copy moves the practice item already mirrored from it.
    #[test]
    fn practice_ids_never_meet_real_ids() {
        let ctx = egui::Context::default();
        let mut real = Store::empty(None);
        real.settings.max_history = 500;
        real.settings.replace_duplicate = true;
        real.settings.save_duplicates = true;
        for i in 1..=50 {
            real.add_text(format!("real item {i}"));
        }
        assert_eq!(real.next_id, 51);
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        {
            let p = app.store.lock_or_recover();
            let all: Vec<u64> = p
                .clips
                .iter()
                .map(|c| c.id)
                .chain(p.folders.iter().map(|f| f.id))
                .chain(
                    p.folders
                        .iter()
                        .flat_map(|f| f.snippets.iter().map(|x| x.id)),
                )
                .chain(p.secrets.iter().map(|x| x.id))
                .collect();
            assert!(all.iter().all(|id| *id >= PRACTICE_BASE + 50), "{all:?}");
            assert!(p.next_id > *all.iter().max().unwrap());
            // Secret references and the memory vault follow the new ids.
            for c in &p.clips {
                if let Some(sid) = c.secret_id() {
                    assert!(p.secrets.iter().any(|x| x.id == sid));
                    assert_eq!(c.hash, secret_hash(sid));
                }
            }
            for x in &p.secrets {
                assert!(p.vault.get(x.id).is_ok(), "the vault was rekeyed");
            }
            for id in p.images.keys() {
                assert!(*id >= PRACTICE_BASE, "pictures were rekeyed");
            }
        }
        real_copy(&mut app, "new one");
        real_copy(&mut app, "another one");
        real_copy(&mut app, "real item 7"); // a re-copy: same real id, moved to the top
        real_copy(&mut app, "new one"); // a re-copy of a mirrored copy
        let real = app.real_store().lock_or_recover();
        let real_ids: HashSet<u64> = real.clips.iter().map(|c| c.id).collect();
        let p = app.store.lock_or_recover();
        let practice: HashSet<u64> = p.clips.iter().map(|c| c.id).collect();
        assert!(real_ids.is_disjoint(&practice));
        let sb = app.practice.as_ref().unwrap();
        assert_eq!(
            sb.mirrored.len(),
            3,
            "three items mirrored, the re-copy moved"
        );
        for (pid, rid) in &sb.mirrored {
            let pc = p.clips.iter().find(|c| c.id == *pid).unwrap();
            let rc = real.clips.iter().find(|c| c.id == *rid).unwrap();
            assert_eq!(pc.text(), rc.text());
            assert!(!sb.samples.contains(pid), "mirrored items aren't samples");
        }
        assert_eq!(p.clips[0].text(), Some("new one"));
        let texts: Vec<_> = p.clips.iter().filter_map(|c| c.text()).collect();
        assert_eq!(texts.iter().filter(|t| **t == "new one").count(), 1);
        let seen = sb
            .events
            .iter()
            .filter(|e| matches!(e, TourEvent::CopySeen { saved: true, .. }))
            .count();
        assert_eq!(seen, 4);
        assert!(matches!(
            sb.events[2],
            TourEvent::CopySeen { recopy: true, .. }
        ));
    }

    /// §9.3: every swap resets what the screens held from the store that was live.
    #[test]
    fn every_switch_resets_item_state() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let set_state = |app: &mut ShelfApp| {
            let ids = practice_ids(app);
            app.history.selected = Some(ids[1]);
            app.history.reveal.insert(ids[2], 0.0);
            app.history.search = "notes".into();
            app.history.flash = Some((ids[1], 0.0));
            app.history.visible = ids.clone();
            app.dialogs.confirm_clear = true;
            app.delete_clip(&ctx, ids[3]);
            assert!(app.toasts.undo.is_some());
            let tex = ctx.load_texture(
                "t",
                egui::ColorImage::new([1, 1], vec![egui::Color32::RED]),
                egui::TextureOptions::default(),
            );
            app.media.textures.insert(ids[0], tex);
            app.secrets.search = "wifi".into();
            app.secrets.revealed = Some((1, "x".into()));
            app.snippets.sel_snippet = Some(ids[0]);
            app.snippets.search = "re".into();
            crate::snippets_ui::set_popover_open(&ctx, true);
            app.recorder.key = Some(crate::shortcuts::RecKey::Folder(1));
            app.settings.exclude_new = "Safari".into();
        };
        let check = |app: &ShelfApp, when: &str| {
            assert!(app.toasts.undo.is_none(), "{when}: undo");
            assert!(app.media.textures.is_empty(), "{when}: pictures");
            assert_eq!(app.history.selected, None, "{when}: selection");
            assert!(app.history.reveal.is_empty(), "{when}: reveal");
            assert!(app.history.search.is_empty(), "{when}: search");
            assert!(app.history.flash.is_none(), "{when}: flash");
            assert!(app.history.visible.is_empty(), "{when}: ids in view");
            assert!(!app.dialogs.confirm_clear, "{when}: Clear history?");
            assert!(app.secrets.search.is_empty() && app.secrets.revealed.is_none());
            assert!(app.snippets.sel_snippet.is_none() && app.snippets.search.is_empty());
            assert!(!crate::snippets_ui::popover_open(&ctx), "{when}: pop-over");
            assert!(app.recorder.key.is_none(), "{when}: recording");
            assert!(app.settings.exclude_new.is_empty(), "{when}: typed text");
        };
        set_state(&mut app);
        app.enter_practice(&ctx, Some(&DELETE));
        check(&app, "entering");
        set_state(&mut app);
        app.leave_practice();
        check(&app, "leaving");
    }

    /// §9.3: the practice store expires its own items, never the one the step points at, and
    /// never asks for a clipboard wipe.
    #[test]
    fn practice_items_expire_without_touching_the_clipboard() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.enter_practice(&ctx, Some(&DELETE));
        let now = now_secs();
        let (gone, kept) = {
            let mut p = app.store.lock_or_recover();
            // As if the clone had kept the wipe on: the guard must still drop the wipes.
            p.settings.clear_clipboard_on_expire = true;
            let temp: Vec<u64> = p
                .clips
                .iter()
                .filter(|c| c.expires_at.is_some())
                .map(|c| c.id)
                .collect();
            assert!(temp.len() >= 2, "the samples have temporary items");
            for c in &mut p.clips {
                if c.expires_at.is_some() {
                    c.expires_at = Some(now - 1);
                }
            }
            p.clipboard_wipes.push((42, now - 1));
            (temp[0], temp[1])
        };
        app.practice.as_mut().unwrap().target = Some(kept);
        app.practice_logic();
        {
            let p = app.store.lock_or_recover();
            assert!(p.clips.iter().all(|c| c.id != gone), "expired");
            let k = p
                .clips
                .iter()
                .find(|c| c.id == kept)
                .expect("the step's item stays");
            assert!(k.expires_at.unwrap() >= now + KEEP_AHEAD_SECS);
            assert!(p.expired_hashes.is_empty());
            assert!(p.clipboard_wipes.is_empty());
        }
        assert_eq!(app.clipboard.writes, 0);
        // The forced settings of the clone.
        let s = app.store.lock_or_recover();
        let real = app.real_store().lock_or_recover();
        assert!(!s.settings.clear_system_clipboard && !s.settings.clear_on_quit);
        assert_eq!(s.settings.max_age_days, 0);
        assert_eq!(
            s.settings.sensitive_ttl_secs,
            real.settings.sensitive_ttl_secs
        );
    }

    /// §9.3: copies are seen through `last_seen` and `last_copy.at`, driven as the watcher
    /// does; saved ones (also a re-copy) are mirrored, the others say why they weren't saved.
    #[test]
    fn copy_seen_follows_last_copy() {
        let ctx = egui::Context::default();
        let vault_app = AppRef {
            name: "Vault".into(),
            id: "com.example.vault".into(),
            path: "/Applications/Vault.app".into(),
        };
        let notes = AppRef {
            name: "Notes".into(),
            id: "com.apple.Notes".into(),
            path: "/System/Applications/Notes.app".into(),
        };
        let mut real = Store::empty(None);
        real.add_text("already there".into());
        real.add_text("newest".into());
        real.settings.excluded_apps = vec![vault_app.clone()];
        real.settings.ignore_patterns = vec!["^\\d{6}$".into()];
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        let marks = crate::platform::Marks {
            confidential: false,
            transient: false,
            remote: false,
            types: Vec::new(),
        };
        let copy = |app: &mut ShelfApp, text: &str, front: &AppRef| -> Vec<TourEvent> {
            {
                let real = Arc::clone(app.real_store());
                let mut r = real.lock_or_recover();
                // `at` is in seconds: two copies within one second must still differ.
                r.last_copy.at = 0;
                let paused = r.paused;
                crate::monitor::note_text_copy(
                    &mut r,
                    text.into(),
                    &marks,
                    Some(front),
                    None,
                    paused,
                    false,
                );
            }
            // The frame the copy is seen, and the next.
            app.practice_logic();
            app.practice_logic();
            std::mem::take(&mut app.practice.as_mut().unwrap().events)
        };
        let saved = |recopy| TourEvent::CopySeen {
            saved: true,
            recopy,
            reason: None,
        };
        let not = |why| TourEvent::CopySeen {
            saved: false,
            recopy: false,
            reason: Some(why),
        };
        let top = |app: &ShelfApp| {
            app.store.lock_or_recover().clips[0]
                .text()
                .map(str::to_string)
        };
        assert_eq!(copy(&mut app, "a new text", &notes), vec![saved(false)]);
        assert_eq!(top(&app).as_deref(), Some("a new text"));
        assert_eq!(copy(&mut app, "already there", &notes), vec![saved(true)]);
        assert_eq!(top(&app).as_deref(), Some("already there"), "mirrored");
        app.real_store().lock_or_recover().paused = true;
        assert_eq!(
            copy(&mut app, "while paused", &notes),
            vec![not(NotSaved::Paused)]
        );
        app.real_store().lock_or_recover().paused = false;
        assert_eq!(
            copy(&mut app, "from the vault app", &vault_app),
            vec![not(NotSaved::ExcludedApp)]
        );
        assert_eq!(copy(&mut app, "123456", &notes), vec![not(NotSaved::Rules)]);
        app.real_store().lock_or_recover().ignore_next = true;
        app.practice_logic();
        assert_eq!(
            copy(&mut app, "skip me", &notes),
            vec![not(NotSaved::IgnoreNext)]
        );
        // The watcher wiping an expired secret (last_seen = 0) is no copy.
        app.real_store().lock_or_recover().last_seen = 0;
        app.practice_logic();
        app.practice_logic();
        assert!(app.practice.as_ref().unwrap().events.is_empty());
        // Pause shows in practice mode as it is for real.
        app.real_store().lock_or_recover().paused = true;
        app.practice_logic();
        assert!(app.store.lock_or_recover().paused);
    }

    /// The centre of the first AccessKit node whose name starts with `name`, drawn this frame.
    fn node_centre(ctx: &egui::Context, app: &mut ShelfApp, name: &str) -> Option<egui::Pos2> {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(1100.0, 680.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        let u = out.platform_output.accesskit_update.take()?;
        u.nodes.into_iter().find_map(|(_, n)| {
            let b = n.bounds()?;
            n.label()
                .is_some_and(|l| l.starts_with(name))
                .then(|| pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0))
        })
    }

    fn click(ctx: &egui::Context, app: &mut ShelfApp, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let size = vec2(1100.0, 680.0);
        app_frame(ctx, app, size, vec![egui::Event::PointerMoved(at)]);
        app_frame(ctx, app, size, vec![button(true)]);
        app_frame(ctx, app, size, vec![button(false)]);
        app_frame(ctx, app, size, Vec::new());
    }

    /// §9.3: in practice mode a click on "Show the icon" or on a shortcut field changes nothing
    /// in either store, and no shortcut is registered again. (The same clicks work outside
    /// practice mode, so the test clicks the right places.)
    #[test]
    fn settings_are_read_only_in_practice() {
        use crate::settings_ui::Section;
        for practising in [false, true] {
            let ctx = crate::theme::a11y_check::context();
            let mut app = test_app(&ctx);
            if practising {
                app.enter_practice(&ctx, Some(&DELETE));
            }
            app.tab = Tab::Settings;
            app.settings.section = Section::Menu;
            let real_before = snapshot(&app.real_store().lock_or_recover());
            let shown_before = app.store.lock_or_recover().settings.show_tray;
            let applied = app.hotkeys.applied.len();
            let at = (0..3)
                .find_map(|_| node_centre(&ctx, &mut app, "Show the icon"))
                .expect("the switch is drawn");
            click(&ctx, &mut app, at);
            let shown = app.store.lock_or_recover().settings.show_tray;
            // The "Open ClipCraft" shortcut field, named after its shortcut.
            app.settings.section = Section::General;
            let keys = crate::platform::pretty_hotkey(
                &app.store.lock_or_recover().settings.hotkey_history,
            );
            let field = (0..3).find_map(|_| node_centre(&ctx, &mut app, &keys));
            if let Some(at) = field {
                click(&ctx, &mut app, at);
            }
            if practising {
                assert_eq!(shown, shown_before, "the switch didn't change");
                assert_eq!(snapshot(&app.real_store().lock_or_recover()), real_before);
                assert!(app.recorder.key.is_none(), "no shortcut is being recorded");
                assert_eq!(app.hotkeys.applied.len(), applied, "no hotkeys.apply");
            } else {
                assert_ne!(shown, shown_before, "outside practice mode the click works");
                assert!(field.is_some(), "the shortcut field is drawn");
                assert!(app.recorder.key.is_some(), "and a click starts recording");
            }
        }
    }

    /// §9.3: practice mode never writes or clears the system clipboard, whatever is picked and
    /// even with "also wipe the clipboard" on for Clear history. Outside it, the same counts.
    #[test]
    fn practice_mode_never_writes_the_clipboard() {
        let ctx = egui::Context::default();
        let (dir, real) = real_store("practice-clipboard");
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        practise_everything(&ctx, &mut app);
        assert!(!app.set_clipboard_text("a direct call"));
        assert!(!app.set_clipboard_image(&(1, 1, vec![0; 4])));
        assert_eq!(app.clipboard.writes, 0);
        let picked = app
            .practice
            .as_ref()
            .unwrap()
            .events
            .iter()
            .filter(|e| matches!(e, TourEvent::Picked { .. }))
            .count();
        assert_eq!(picked, 10, "every pick was noted");
        app.leave_practice();
        let id = practice_ids(&app)[0];
        app.pick(&ctx, Pick::Clip(id), How::CopyOnly);
        app.clear_history(true);
        assert_eq!(app.clipboard.writes, 2, "outside practice mode it counts");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// §9.3: quitting mid-tour leaves practice mode first, records the tour as in progress, and
    /// saves the real store, which the practice deletion never reached.
    #[test]
    fn quitting_mid_tour_saves_the_real_store() {
        let ctx = egui::Context::default();
        let (dir, real) = real_store("practice-quit");
        let db = std::fs::read(dir.join("history.db")).unwrap();
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        let sample = practice_ids(&app)[0];
        app.delete_clip(&ctx, sample);
        // before_quit saves only outside check pictures.
        app.screenshot = None;
        app.before_quit();
        assert!(!app.practising());
        assert_eq!(std::fs::read(dir.join("history.db")).unwrap(), db);
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        let record = &settings["tours"]["records"]["delete"]["progress"];
        assert_eq!(record["state"], "in-progress");
        assert_eq!(record["step"], "delete-one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// §9.3: in practice mode the global shortcuts are registered from the real store (its
    /// folder shortcuts, never the samples'), and a shortcut no step waits for leaves the tour.
    #[test]
    fn hotkeys_and_tray_use_the_real_store() {
        let ctx = egui::Context::default();
        let (dir, real) = real_store("practice-hotkeys");
        let real_folder = real.folders[0].id;
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        app.apply_hotkeys();
        // Deleting a sample snippet with a shortcut registers them again: from the real store.
        let with_key = app
            .store
            .lock_or_recover()
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter())
            .find(|s| !s.hotkey.is_empty())
            .map(|s| s.id);
        app.delete_snippet(&ctx, with_key.expect("a sample snippet has a shortcut"));
        assert!(app.hotkeys.applied.len() >= 2);
        for wanted in &app.hotkeys.applied {
            assert!(wanted.contains(&(
                "CmdOrCtrl+Alt+J".to_string(),
                HotTarget::Folder(real_folder)
            )));
            assert!(wanted.iter().all(|(_, t)| match t {
                HotTarget::Folder(id) | HotTarget::Snippet(id) => *id < PRACTICE_BASE,
                HotTarget::Action(_) => true,
            }));
        }
        // Only History and Snippets stay in practice mode.
        assert!(kept_in_practice(Some(HotTarget::Action(
            HotAction::History
        ))));
        assert!(kept_in_practice(Some(HotTarget::Action(
            HotAction::Snippets
        ))));
        assert!(!kept_in_practice(Some(HotTarget::Action(HotAction::Clear))));
        assert!(!kept_in_practice(Some(HotTarget::Folder(real_folder))));
        // The tray, the save tick and Pause see the real store.
        assert!(Arc::ptr_eq(
            app.real_store(),
            &app.practice.as_ref().unwrap().real
        ));
        app.toggle_saving(&ctx, false);
        assert!(
            app.real_store().lock_or_recover().paused,
            "real saving paused"
        );
        assert!(app.store.lock_or_recover().paused, "and shown so");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Sample rows say so, to the eye and to a screen reader, and the status bar and banner
    /// say practice mode is on.
    #[test]
    fn sample_rows_say_sample() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.enter_practice(&ctx, None);
        let mut all = Vec::new();
        for _ in 0..2 {
            all.extend(app_frame(&ctx, &mut app, vec2(1100.0, 680.0), Vec::new()).0);
        }
        assert!(
            all.iter().any(|(_, n)| n.ends_with(", sample")),
            "rows are read as samples"
        );
        assert!(
            all.iter().any(|(_, n)| n == "Leave tour"),
            "the practice banner, with Leave tour"
        );
        app.tab = Tab::Settings;
        let mut all = Vec::new();
        for _ in 0..2 {
            all.extend(app_frame(&ctx, &mut app, vec2(1100.0, 680.0), Vec::new()).0);
        }
        for text in [
            "You're practising with sample items. Nothing here changes your real history.",
            "You're practising, so settings can't be changed. Leave the tour to change them.",
        ] {
            assert!(
                all.iter()
                    .any(|(r, n)| *r == egui::accesskit::Role::Alert && n == text),
                "the banner: {text}"
            );
        }
        let id = practice_ids(&app)[0];
        assert!(app.is_sample(id));
        app.leave_practice();
        assert!(!app.is_sample(id));
    }

    // ------------------------------------------------------------------ the source scan

    /// The app's non-test code, one function at a time: (file, name, body without comments).
    fn functions() -> Vec<(String, String, String)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut out = Vec::new();
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let file = p.file_name().unwrap().to_string_lossy().to_string();
            // Without comments and `#[cfg(test)]` items.
            let code = crate::i18n::coverage::code_only(&std::fs::read_to_string(&p).unwrap());
            let mut name = String::from("(top)");
            let mut body = String::new();
            for line in code.lines() {
                let t = line.trim_start();
                let header = ["fn ", "pub fn ", "pub(crate) fn ", "const fn "]
                    .iter()
                    .find_map(|h| t.strip_prefix(h));
                if let Some(rest) = header {
                    out.push((
                        file.clone(),
                        std::mem::take(&mut name),
                        std::mem::take(&mut body),
                    ));
                    name = rest
                        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .next()
                        .unwrap_or("")
                        .to_string();
                }
                body.push_str(line);
                body.push('\n');
            }
            out.push((file, name, body));
        }
        out
    }

    /// The functions that must check `practising()` themselves (§4.3, §9.3).
    const GUARDED: &[(&str, &str)] = &[
        ("app.rs", "pick"),
        ("app.rs", "set_clipboard_text"),
        ("app.rs", "set_clipboard_image"),
        // Its clipboard branch.
        ("app.rs", "clear_history"),
        // The paste key press.
        ("app.rs", "after_use"),
        ("app.rs", "before_quit"),
        ("onboarding.rs", "factory_reset"),
        ("onboarding.rs", "reset_ui"),
        ("onboarding.rs", "clipy_block"),
        ("views.rs", "ask_set_history_aside"),
        ("snippets_ui.rs", "import_snippets"),
        ("snippets_ui.rs", "export_snippets"),
        // Export history…
        ("settings_ui.rs", "privacy"),
        // Start ClipCraft when I log in.
        ("settings_ui.rs", "general"),
        // Read-only in practice mode.
        ("settings_ui.rs", "settings_tab"),
        ("app_picker.rs", "app_picker_ui"),
        ("hotkeys.rs", "handle_global_hotkeys"),
        ("window.rs", "handle_tray"),
    ];

    /// Places that may make those calls without a check of their own, and why.
    const ALLOWED: &[(&str, &str, &str)] = &[
        ("app.rs", "use_clip", "reached only through `pick`"),
        ("app.rs", "use_secret", "reached only through `pick`"),
        ("app.rs", "use_snippet_id", "reached only through `pick`"),
        ("app.rs", "use_snippet", "reached only through `pick`"),
        (
            "about_ui.rs",
            "about",
            "Settings → About: read-only in practice mode",
        ),
        (
            "platform.rs",
            "pick_apps",
            "only from the Exclude apps window (app_picker_ui)",
        ),
        (
            "monitor.rs",
            "pass",
            "the watcher: the real store only, never a practice item",
        ),
    ];

    /// The calls that reach outside the window: the clipboard, the paste key, file dialogs,
    /// the login item and Restore factory settings.
    const OUTSIDE: &[&str] = &[
        "set_clipboard_text(",
        "set_clipboard_image(",
        "cb.clear()",
        ".set_image(",
        ".set_text(",
        "rfd::FileDialog::new()",
        "set_launch_at_login(",
        "factory_reset(",
        "paste_into_front_app(",
    ];

    /// §9.3: every guarded function still checks `practising()`, and every call that reaches
    /// outside the window sits in one of them, or in a place listed with its reason.
    #[test]
    fn guarded_calls_stay_guarded() {
        let fns = functions();
        for (file, name) in GUARDED {
            let body: String = fns
                .iter()
                .filter(|(f, n, _)| f == file && n == name)
                .map(|(_, _, b)| b.as_str())
                .collect();
            assert!(!body.is_empty(), "{file}: no function {name}");
            assert!(
                body.contains("practising()"),
                "{file}: {name} lost its practice-mode guard"
            );
        }
        // No stale entry: each allowed place still makes such a call.
        for (file, name, why) in ALLOWED {
            let calls = fns.iter().any(|(f, n, b)| {
                f == file
                    && n == name
                    && b.lines()
                        .filter(|l| !l.contains("fn "))
                        .any(|l| OUTSIDE.iter().any(|c| l.contains(c)))
            });
            assert!(calls, "{file}: {name} ({why}) makes no such call any more");
        }
        let mut bad = Vec::new();
        for (file, name, body) in &fns {
            let guarded = GUARDED.contains(&(file.as_str(), name.as_str()));
            let allowed = ALLOWED.iter().any(|(f, n, _)| f == file && n == name);
            for line in body.lines().filter(|l| !l.contains("fn ")) {
                for call in OUTSIDE {
                    if line.contains(call) && !guarded && !allowed {
                        bad.push(format!("{file}: {name} calls {call}"));
                    }
                }
            }
        }
        // The ones "reached only through `pick`" are called from nowhere else.
        let only_pick = ["use_clip", "use_secret", "use_snippet_id", "use_snippet"];
        for (file, name, body) in &fns {
            let inside = file == "app.rs" && (name == "pick" || only_pick.contains(&name.as_str()));
            for f in only_pick {
                if body.contains(&format!(".{f}(")) && !inside {
                    bad.push(format!("{file}: {name} calls {f} outside `pick`"));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "calls that reach outside the window with no practice-mode guard (guard them, or \
             list them with a reason):\n{}",
            bad.join("\n")
        );
    }
}
