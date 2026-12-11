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
    /// The sample items' and sample snippets' ids: they carry the Sample badge. Mirrored copies
    /// don't (§5.6).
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
            next = next.saturating_add(1);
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
    // A hard check, like the data folder's in `enter_practice`: a practice store with the
    // system's vault would write the person's Keychain.
    let rekeyed = s.vault.rekey(&map);
    assert!(rekeyed, "a practice store's vault is memory-only");
    s.next_id = base.saturating_add(map.len() as u64);
    map
}

/// The paths of the practice store's sample of copied files, in this system's form.
fn sample_files() -> Vec<String> {
    let names = ["Trip plan.pdf", "Budget.xlsx"];
    let (folder, sep) = if cfg!(windows) {
        (r"C:\Users\Sample\Documents", '\\')
    } else if cfg!(target_os = "macos") {
        ("/Users/sample/Documents", '/')
    } else {
        ("/home/sample/Documents", '/')
    };
    names.iter().map(|n| format!("{folder}{sep}{n}")).collect()
}

/// The practice store (§4.2): the sample items of `views::demo_store`, its snippet folders and
/// sample secrets in a memory-only vault, and no data folder, so nothing in it is ever written.
/// Its settings are a clone of `real`'s, with the four that act on the outside world or delete
/// by age forced off. Every id is renumbered above `real`'s ([`PRACTICE_BASE`]). Returns it
/// with the sample items' and sample snippets' ids, which carry the Sample badge.
pub(crate) fn tour_store(real: &Store) -> (Store, HashSet<u64>) {
    let mut s = crate::views::demo_store();
    // A sample of files copied in a file manager (#221), for the `files` tour. It is added
    // before the person's settings are (they may have "Files" off), and as the oldest item, so
    // the other samples keep their places. Only the paths exist: no such file is looked for.
    if s.add_files(sample_files()) {
        let mut c = s.clips.remove(0);
        c.created = now_secs().saturating_sub(250_000);
        c.first_copied = c.created;
        s.clips.push(c);
    }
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
    renumber(&mut s, PRACTICE_BASE.saturating_add(largest_id(real)));
    s.dirty = false;
    let snippets = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|x| x.id));
    let samples = s.clips.iter().map(|c| c.id).chain(snippets).collect();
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
    // Boxed: an item is large, and the other variant is one byte.
    Saved(Box<Clip>, Option<Arc<(usize, usize, Vec<u8>)>>),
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
                Seen::Saved(Box::new(c), img)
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
                self.mirror(&mut practice.lock_or_recover(), *c, img);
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
        // A pasted snippet's link (#373) names a real snippet, which the practice store does not
        // have: there the item would say its snippet no longer exists.
        c.snippet = None;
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

/// Drops egui's own clipboard output while practice mode is on (§4.3). A selectable label (a
/// sample's text in the detail panel or the pop-up, a revealed sample secret) copies its
/// selection with ⌘C / Ctrl+C through `PlatformOutput::commands`, which eframe then writes to
/// the system clipboard, and the watcher would save it to the real history. egui's own label
/// selection copies in its end-of-pass plugin, after `App::ui`, so the guard is a plugin too:
/// `output_hook` runs on every pass's output just before the integration applies it.
#[derive(Default)]
pub(crate) struct CopyGuard {
    /// Practice mode is on.
    on: bool,
    /// Practice mode was on at some point of this pass: left mid-pass (Leave tour), the copies
    /// made earlier in the pass are still dropped.
    this_pass: bool,
}

impl CopyGuard {
    /// Turn the guard on or off for `ctx`, adding it the first time.
    pub(crate) fn set(ctx: &egui::Context, on: bool) {
        ctx.add_plugin(CopyGuard::default());
        ctx.with_plugin(|g: &mut CopyGuard| {
            g.on = on;
            g.this_pass |= on;
        });
    }
}

/// Is this output command a write to the system clipboard (on X11 and Wayland, a settled
/// selection goes to the PRIMARY selection)?
pub(crate) fn writes_clipboard(c: &egui::OutputCommand) -> bool {
    matches!(
        c,
        egui::OutputCommand::CopyText(_)
            | egui::OutputCommand::CopyImage(_)
            | egui::OutputCommand::TextSelectionSettled(_)
    )
}

impl egui::Plugin for CopyGuard {
    fn debug_name(&self) -> &'static str {
        "practice-copy-guard"
    }

    fn on_begin_pass(&mut self, _ui: &mut egui::Ui) {
        self.this_pass = self.on;
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if self.on || self.this_pass {
            output
                .platform_output
                .commands
                .retain(|c| !writes_clipboard(c));
        }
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
            let mut real = self.store.lock_or_recover();
            // An AI tool's writes wait while the tour runs (#316): they would change the real
            // snippets out of sight, with no Undo. A question that waits is a no.
            real.ai_confirm.held = true;
            real.ai_confirm.answer_all(false);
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
        CopyGuard::set(ctx, true);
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
        sandbox.real.lock_or_recover().ai_confirm.held = false;
        self.store = sandbox.real;
        self.reset_item_state(&ctx);
        CopyGuard::set(&ctx, false);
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
        self.toasts.hold = false;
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
        self.settings.rules = Default::default();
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

    /// The practice banner at the top of the content, on every screen but Settings (§5.6), with
    /// Leave tour. Settings shows its own ([`Self::practice_settings_banner`]) instead: one
    /// banner, not two stacked.
    pub(crate) fn practice_banner(&mut self, ui: &mut egui::Ui) {
        if !self.practising() || self.tab == crate::app::Tab::Settings {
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

    /// Settings' own banner in practice mode (§4.3), in place of the general one: it can't be
    /// changed, and why.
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
pub(crate) mod tests;
