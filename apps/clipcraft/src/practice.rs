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
pub(crate) mod tests {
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
        real.settings.add_dont_save_pattern("^\\d{6}$");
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
        assert!(!app.set_clipboard_text("a direct call", false));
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
        // The rows, not the bytes: quitting folds the log into the file (`Scrub::Checkpoint`).
        let rows = |dir: &std::path::Path| -> Vec<(i64, String)> {
            let c = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            let mut q = c
                .prepare("SELECT id, data FROM clips ORDER BY rank")
                .unwrap();
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let db = rows(&dir);
        assert!(!db.is_empty());
        let mut app = app_on(&ctx, real);
        app.enter_practice(&ctx, Some(&DELETE));
        let sample = practice_ids(&app)[0];
        app.delete_clip(&ctx, sample);
        // before_quit saves only outside check pictures.
        app.screenshot = None;
        app.before_quit();
        assert!(!app.practising());
        assert_eq!(rows(&dir), db);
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

    /// One frame as eframe runs it: `logic` (here, the global shortcut press it handles) then
    /// `ui`, in the same pass. Returns what egui asked to write to the clipboard.
    fn frame_with_hotkey(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        press: Option<HotTarget>,
        events: Vec<egui::Event>,
    ) -> (u32, Vec<String>) {
        frame_in(ctx, app, press, events, None)
    }

    /// [`frame_with_hotkey`], with the window where the system says it is (`window`: its outer
    /// rect, the inner one the same size).
    fn frame_in(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        press: Option<HotTarget>,
        events: Vec<egui::Event>,
        window: Option<egui::Rect>,
    ) -> (u32, Vec<String>) {
        let mut frame = eframe::Frame::_new_kittest();
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(1100.0, 680.0),
            )),
            events,
            ..Default::default()
        };
        if let Some(r) = window {
            let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            info.outer_rect = Some(r);
            info.inner_rect = Some(r);
        }
        let mut out = ctx.run_ui(input, |ui| {
            if let Some(t) = press {
                app.on_global_hotkey(ui.ctx(), Some(t));
            }
            app.practice_logic();
            eframe::App::ui(app, ui, &mut frame);
        });
        out.textures_delta.clear();
        egui_clipboard_writes(&out)
    }

    /// Hand test 3 (0.7.0): during a practice tour (Welcome, from the hub), one of the person's
    /// own folder shortcuts leaves the tour and opens that **real** folder, the way "Shortcut
    /// opens" says: the pop-up on that folder, or the Snippets screen on it.
    #[test]
    fn a_folder_shortcut_leaves_the_tour_for_the_real_folder() {
        for mode in [
            crate::store::OpenMode::Popup,
            crate::store::OpenMode::Window,
        ] {
            let ctx = egui::Context::default();
            let (dir, mut real) = real_store("practice-folder-hotkey");
            real.settings.open_mode = mode;
            let folder = real.folders[0].id;
            let real_snippets: Vec<u64> = real.folders[0].snippets.iter().map(|s| s.id).collect();
            assert!(!real_snippets.is_empty());
            let mut app = app_on(&ctx, real);
            let real = Arc::clone(&app.store);
            app.start_tour(&ctx, &crate::tour_catalogue::WELCOME, None);
            for _ in 0..3 {
                frame_with_hotkey(&ctx, &mut app, None, Vec::new());
            }
            assert!(app.practising() && app.tours.run.is_some());
            frame_with_hotkey(&ctx, &mut app, Some(HotTarget::Folder(folder)), Vec::new());
            for _ in 0..3 {
                frame_with_hotkey(&ctx, &mut app, None, Vec::new());
            }
            assert!(!app.practising(), "{mode:?}: practice mode is over");
            assert!(Arc::ptr_eq(&app.store, &real), "{mode:?}: the real store");
            assert!(app.tours.run.is_none(), "{mode:?}: the tour is over");
            assert!(
                matches!(
                    real.lock_or_recover()
                        .settings
                        .tours
                        .progress(TourId::Welcome),
                    crate::tours::Progress::InProgress { .. }
                ),
                "{mode:?}: and can be resumed"
            );
            match mode {
                crate::store::OpenMode::Popup => {
                    let p = app.popup.open.as_ref().expect("the pop-up is open");
                    assert_eq!(p.tab, crate::popup::PopupTab::Snippets);
                    assert_eq!(p.folder, Some(folder), "on that folder");
                }
                crate::store::OpenMode::Window => {
                    assert!(app.popup.open.is_none());
                    assert_eq!(app.tab, Tab::Snippets);
                    assert_eq!(app.snippets.sel_folder, Some(folder), "on that folder");
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// Every text egui asked to copy, seen before the copy guard (added first).
    #[derive(Default)]
    struct AskedCopies(Vec<String>);

    impl egui::Plugin for AskedCopies {
        fn debug_name(&self) -> &'static str {
            "asked-copies"
        }

        fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
            for c in &output.platform_output.commands {
                if let egui::OutputCommand::CopyText(t) = c {
                    self.0.push(t.clone());
                }
            }
        }
    }

    /// Hand test 3, from the pop-up: a folder shortcut pressed while a practice tour shows the
    /// pop-up (the welcome tour's "Pick one", the pop-up tour) swaps it for the real folder's
    /// without taking the window out of pop-up form and back in the same frame. Before the fix
    /// the pop-up's own place and size were remembered as the full window's, so the window came
    /// back the pop-up's size, where the pop-up was, and the pop-up's place was written to the
    /// practice store, which is dropped.
    #[test]
    fn a_folder_shortcut_from_the_practice_popup_keeps_the_full_window() {
        let ctx = egui::Context::default();
        let (dir, mut real) = real_store("practice-folder-hotkey-popup");
        real.settings.open_mode = crate::store::OpenMode::Popup;
        let folder = real.folders[0].id;
        let mut app = app_on(&ctx, real);
        let real = Arc::clone(&app.store);
        let full = egui::Rect::from_min_size(pos2(100.0, 80.0), vec2(1100.0, 680.0));
        let small = egui::Rect::from_min_size(pos2(640.0, 300.0), vec2(420.0, 520.0));
        app.start_tour(&ctx, &crate::tour_catalogue::WELCOME, None);
        frame_in(&ctx, &mut app, None, Vec::new(), Some(full));
        // The practice pop-up opens from the full window (a step's setup, or the shortcut).
        frame_in(
            &ctx,
            &mut app,
            Some(HotTarget::Action(HotAction::History)),
            Vec::new(),
            Some(full),
        );
        assert!(app.practising() && app.popup.open.is_some());
        assert_eq!(app.popup.saved_geom, Some(full));
        for _ in 0..2 {
            frame_in(&ctx, &mut app, None, Vec::new(), Some(small));
        }
        frame_in(
            &ctx,
            &mut app,
            Some(HotTarget::Folder(folder)),
            Vec::new(),
            Some(small),
        );
        frame_in(&ctx, &mut app, None, Vec::new(), Some(small));
        assert!(
            !app.practising() && app.tours.run.is_none(),
            "the tour is over"
        );
        let p = app.popup.open.as_ref().expect("the pop-up is open");
        assert_eq!(p.folder, Some(folder), "on the real folder");
        assert_eq!(
            app.popup.saved_geom,
            Some(full),
            "the full window's place and size are still the full window's"
        );
        // The pop-up goes: the full window comes back as it was.
        app.restore_full_layout(&ctx);
        assert_eq!(
            real.lock_or_recover().settings.popup_last_pos,
            Some((small.min.x, small.min.y)),
            "the pop-up's place is the real store's"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rect of the right-most AccessKit node named exactly `name` (the detail panel's copy
    /// of a row's text sits right of the list).
    fn rightmost_node(ctx: &egui::Context, app: &mut ShelfApp, name: &str) -> Option<egui::Rect> {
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
        u.nodes
            .into_iter()
            .filter(|(_, n)| n.role() == egui::accesskit::Role::Label && n.value() == Some(name))
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                Some(egui::Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                ))
            })
            .max_by(|a, b| a.min.x.total_cmp(&b.min.x))
    }

    /// Hand test 4 (0.7.0): during a practice tour, sample text selected in the detail panel
    /// and copied with ⌘C never reaches the system clipboard, the whole app frame as eframe
    /// runs it. Outside practice mode the same drag and ⌘C copy it (so the test drags the
    /// right place).
    #[test]
    fn copying_selected_sample_text_never_reaches_the_clipboard() {
        let pin = crate::tour_catalogue::WELCOME
            .steps
            .iter()
            .position(|s| s.key == "pin")
            .unwrap();
        for practising in [true, false] {
            let ctx = crate::theme::a11y_check::context();
            // Before the guard: it sees what egui copied before the guard drops it.
            ctx.add_plugin(AskedCopies::default());
            let mut app = test_app(&ctx);
            app.open_tour_at(&ctx, &crate::tour_catalogue::WELCOME, pin, None);
            if !practising {
                app.leave_tour(&ctx);
                let id = app
                    .store
                    .lock_or_recover()
                    .clips
                    .iter()
                    .find(|c| c.text().is_some() && c.sensitive.is_none())
                    .map(|c| c.id);
                app.history.selected = id;
            }
            assert_eq!(app.practising(), practising);
            let id = app.history.selected.expect("an item is selected");
            let text = app
                .store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == id)
                .and_then(|c| c.text().map(str::to_string))
                .unwrap();
            for _ in 0..3 {
                frame_with_hotkey(&ctx, &mut app, None, Vec::new());
            }
            let r = (0..3)
                .find_map(|_| rightmost_node(&ctx, &mut app, &text))
                .expect("the detail panel shows the text");
            // Along its last line, right of the tour card (which sits left of the Pin button).
            let y = r.max.y - 6.0;
            let from = pos2(r.max.x - 120.0, y);
            let to = pos2(r.max.x - 2.0, y);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let mut writes = 0;
            let mut copied = Vec::new();
            for events in [
                vec![egui::Event::PointerMoved(from)],
                vec![button(from, true)],
                vec![egui::Event::PointerMoved(to)],
                vec![button(to, false)],
                vec![egui::Event::Copy],
                Vec::new(),
            ] {
                let (w, c) = frame_with_hotkey(&ctx, &mut app, None, events);
                writes += w;
                copied.extend(c);
            }
            let asked = ctx.with_plugin(|a: &mut AskedCopies| a.0.clone()).unwrap();
            assert!(
                asked
                    .iter()
                    .any(|c| text.contains(c.as_str()) && c.len() > 5),
                "egui copied the selection: {asked:?}"
            );
            if practising {
                assert_eq!(writes, 0, "practice mode: no clipboard write");
                assert_eq!(app.clipboard.writes, 0);
            } else {
                assert!(
                    copied
                        .iter()
                        .any(|c| text.contains(c.as_str()) && c.len() > 5),
                    "outside practice mode the drag and ⌘C copy it: {copied:?}"
                );
            }
        }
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
        // Sample snippets too (#170), and the pop-up's rows.
        app.tab = Tab::Snippets;
        let mut all = Vec::new();
        for _ in 0..2 {
            all.extend(app_frame(&ctx, &mut app, vec2(1100.0, 680.0), Vec::new()).0);
        }
        assert!(
            all.iter().any(|(_, n)| n.ends_with(", sample")),
            "snippet rows are read as samples"
        );
        for tab in [
            crate::popup::PopupTab::History,
            crate::popup::PopupTab::Snippets,
        ] {
            app.open_popup(&ctx, tab);
            let mut all = Vec::new();
            for _ in 0..2 {
                all.extend(app_frame(&ctx, &mut app, vec2(1100.0, 680.0), Vec::new()).0);
            }
            assert!(
                all.iter().any(|(_, n)| n.ends_with(", sample")),
                "the pop-up's {tab:?} rows are read as samples"
            );
            app.restore_full_layout(&ctx);
        }
        app.tab = Tab::Settings;
        let mut all = Vec::new();
        for _ in 0..2 {
            all.extend(app_frame(&ctx, &mut app, vec2(1100.0, 680.0), Vec::new()).0);
        }
        // One banner on Settings, its own: not the general one stacked over it.
        let alerts: Vec<&str> = all
            .iter()
            .filter(|(r, _)| *r == egui::accesskit::Role::Alert)
            .map(|(_, n)| n.as_str())
            .collect();
        assert!(
            alerts.contains(
                &"You're practising, so settings can't be changed. Leave the tour to change them."
            ),
            "{alerts:?}"
        );
        assert!(
            !alerts.contains(
                &"You're practising with sample items. Nothing here changes your real history."
            ),
            "only one practice banner on Settings: {alerts:?}"
        );
        assert_eq!(
            all.iter().filter(|(_, n)| n == "Leave tour").count(),
            2,
            "one banner's Leave tour (each frame drawn twice)"
        );
        let id = practice_ids(&app)[0];
        assert!(app.is_sample(id));
        app.leave_practice();
        assert!(!app.is_sample(id));
    }

    /// What egui asked the integration to write to the system clipboard in `out` (eframe
    /// writes these), and the texts it copied.
    fn egui_clipboard_writes(out: &egui::FullOutput) -> (u32, Vec<String>) {
        let cmds = &out.platform_output.commands;
        let writes = cmds.iter().filter(|c| writes_clipboard(c)).count() as u32;
        let copied = cmds
            .iter()
            .filter_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        (writes, copied)
    }

    /// A selectable label, as a sample's text in the detail panel or the pop-up and a revealed
    /// secret are: drag across it to select it, then ⌘C / Ctrl+C. egui copies it itself, in its
    /// end-of-pass plugin. Returns the clipboard writes egui asked for, and the texts.
    fn copy_a_selected_label(ctx: &egui::Context, text: &str) -> (u32, Vec<String>) {
        let size = vec2(600.0, 200.0);
        let mut rect = egui::Rect::NOTHING;
        let mut writes = 0;
        let mut copied = Vec::new();
        let mut run = |events: Vec<egui::Event>, rect: &mut egui::Rect| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                *rect = ui.add(egui::Label::new(text).selectable(true)).rect;
            });
            out.textures_delta.clear();
            let (w, c) = egui_clipboard_writes(&out);
            writes += w;
            copied.extend(c);
        };
        run(Vec::new(), &mut rect);
        let from = rect.left_center() + vec2(1.0, 0.0);
        let to = rect.right_center() - vec2(1.0, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
            vec![egui::Event::Copy],
            Vec::new(),
        ] {
            run(events, &mut rect);
        }
        (writes, copied)
    }

    /// #170: egui's own copy (a selected sample's text with ⌘C / Ctrl+C, or anything that
    /// asks egui to copy) never reaches the system clipboard in practice mode, so the watcher
    /// can't save a sample to the real history. Outside practice mode the same copies work.
    #[test]
    fn egui_copy_never_reaches_the_clipboard_in_practice() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let sample = "4111 1111 1111 1111";
        for practising in [true, false, true] {
            if practising {
                app.enter_practice(&ctx, Some(&DELETE));
            } else {
                app.leave_practice();
            }
            let (label_writes, copied) = copy_a_selected_label(&ctx, sample);
            // Anything that asks egui to copy during an app frame, a picture too.
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    pos2(0.0, 0.0),
                    vec2(1100.0, 680.0),
                )),
                ..Default::default()
            };
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = ctx.run_ui(input, |ui| {
                eframe::App::ui(&mut app, ui, &mut frame);
                ui.ctx().copy_text(sample.to_string());
                ui.ctx()
                    .copy_image(egui::ColorImage::new([1, 1], vec![egui::Color32::RED]));
            });
            out.textures_delta.clear();
            let (frame_writes, _) = egui_clipboard_writes(&out);
            let writes = app.clipboard.writes + label_writes + frame_writes;
            if practising {
                assert_eq!(writes, 0, "practice mode: no clipboard write at all");
                assert!(copied.is_empty());
            } else {
                assert_eq!(copied, vec![sample.to_string()], "the label's copy works");
                assert!(frame_writes >= 2, "and so do egui's other copies");
            }
        }
        // Leave tour mid-pass: what was copied earlier in that pass is still dropped.
        let input = egui::RawInput::default();
        let mut out = ctx.run_ui(input, |ui| {
            ui.ctx().copy_text(sample.to_string());
            app.leave_practice();
        });
        out.textures_delta.clear();
        assert_eq!(egui_clipboard_writes(&out).0, 0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().copy_text(sample.to_string());
        });
        out.textures_delta.clear();
        assert_eq!(
            egui_clipboard_writes(&out).0,
            1,
            "the next pass copies again"
        );
    }

    // ------------------------------------------------------------------ the source scan

    /// The function a line opens, if it opens one: every `fn` form, with any visibility (`pub`,
    /// `pub(crate)`, `pub(super)`, `pub(in …)`) and qualifiers (`const`, `async`, `unsafe`,
    /// `extern "…"`, `default`). Returns its name and where the name ends in the line.
    fn fn_header(line: &str) -> Option<(String, usize)> {
        let mut t = line.trim_start();
        loop {
            if let Some(r) = t.strip_prefix("pub(") {
                t = r.split_once(')')?.1.trim_start();
            } else if let Some(r) = t.strip_prefix("extern ") {
                t = r.trim_start();
                if let Some(abi) = t.strip_prefix("\"") {
                    t = abi.split_once("\"")?.1.trim_start();
                }
            } else if let Some(r) = ["pub ", "const ", "async ", "unsafe ", "default "]
                .iter()
                .find_map(|q| t.strip_prefix(q))
            {
                t = r.trim_start();
            } else {
                break;
            }
        }
        let rest = t.strip_prefix("fn ")?.trim_start();
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            return None;
        }
        let end = line.len() - rest.len() + name.len();
        Some((name, end))
    }

    // The bytes the splitter looks for, as numbers: as char literals, a quote or a brace would
    // throw off `code_only`'s skipping of this test module, which skips strings but not chars.
    const QUOTE: u8 = 0x22;
    const BACKSLASH: u8 = 0x5c;
    const OPEN: u8 = 0x7b;
    const CLOSE: u8 = 0x7d;

    /// Where a string literal is, carried from line to line.
    #[derive(Clone, Copy, PartialEq)]
    enum Lit {
        Code,
        Str,
        /// A raw string closed by `"` and this many `#`.
        Raw(usize),
    }

    /// `code` (comments and char literals already blanked by `code_only`) one function at a
    /// time: (name, body). Every `fn` form opens one, nested ones too: a nested function is
    /// split out of the one around it, whose body goes on after it ends. Braces are counted
    /// outside string literals; a function ends where its body's braces close, or at its `;` if
    /// it has no body (not a `;` inside `[]` or `()` in its header, as in `-> [u8; 2]`). Code
    /// outside any function is "(top)".
    fn split_fns(code: &str) -> Vec<(String, String)> {
        struct Open {
            name: String,
            /// The brace depth outside its body.
            depth: usize,
            /// The `[]`/`()` depth outside its header.
            nest: usize,
            started: bool,
            body: String,
        }
        let top = |name: &str| Open {
            name: name.to_string(),
            depth: 0,
            nest: 0,
            started: true,
            body: String::new(),
        };
        let mut out = Vec::new();
        let mut stack = vec![top("(top)")];
        let mut depth = 0usize;
        let mut nest = 0usize;
        let mut lit = Lit::Code;
        for line in code.lines() {
            if lit == Lit::Code
                && let Some((name, _)) = fn_header(line)
            {
                stack.push(Open {
                    name,
                    depth,
                    nest,
                    started: false,
                    body: String::new(),
                });
            }
            if let Some(open) = stack.last_mut() {
                open.body.push_str(line);
                open.body.push('\n');
            }
            let b = line.as_bytes();
            let mut i = 0;
            while i < b.len() {
                let c = b[i];
                match lit {
                    Lit::Str => match c {
                        BACKSLASH => i += 1,
                        QUOTE => lit = Lit::Code,
                        _ => {}
                    },
                    Lit::Raw(h) => {
                        if c == QUOTE
                            && b[i + 1..].iter().take(h).filter(|x| **x == b'#').count() == h
                        {
                            lit = Lit::Code;
                            i += h;
                        }
                    }
                    Lit::Code => match c {
                        QUOTE => {
                            let hashes = b[..i].iter().rev().take_while(|x| **x == b'#').count();
                            let raw = i > hashes && b[i - hashes - 1] == b'r';
                            lit = if raw { Lit::Raw(hashes) } else { Lit::Str };
                        }
                        OPEN => {
                            if let Some(o) = stack.last_mut()
                                && !o.started
                                && depth == o.depth
                            {
                                o.started = true;
                            }
                            depth += 1;
                        }
                        CLOSE => {
                            depth = depth.saturating_sub(1);
                            if stack.len() > 1
                                && stack.last().is_some_and(|o| o.started && depth == o.depth)
                                && let Some(o) = stack.pop()
                            {
                                out.push((o.name, o.body));
                            }
                        }
                        b'(' | b'[' => nest += 1,
                        b')' | b']' => nest = nest.saturating_sub(1),
                        b';' => {
                            if stack.len() > 1
                                && stack.last().is_some_and(|o| {
                                    !o.started && depth == o.depth && nest == o.nest
                                })
                                && let Some(o) = stack.pop()
                            {
                                out.push((o.name, o.body));
                            }
                        }
                        _ => {}
                    },
                }
                i += 1;
            }
        }
        out.extend(stack.into_iter().map(|o| (o.name, o.body)));
        out
    }

    /// The app's non-test code, one function at a time: (file, name, body without comments).
    pub(crate) fn functions() -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        // Module folders (`settings_ui/`) count too, each file named by its path below `src/`.
        for (file, p) in crate::i18n::coverage::app_files() {
            // Without comments and `#[cfg(test)]` items.
            let code = crate::i18n::coverage::code_only(&std::fs::read_to_string(&p).unwrap());
            out.extend(
                split_fns(&code)
                    .into_iter()
                    .map(|(name, body)| (file.clone(), name, body)),
            );
        }
        out
    }

    /// The functions that must check `practising()` themselves (§4.3, §9.3), with how many
    /// calls that reach outside the window each makes. Each such call must come after a
    /// `practising()` check in the function, and a new one changes the count: look at it, make
    /// sure the guard covers it, and update the count.
    const GUARDED: &[(&str, &str, usize)] = &[
        ("ai_clipboard.rs", "ai_copy", 1),
        // Connect an AI tool (#358, #370): the Copy buttons of the steps, the app's own link, and
        // running an app's add command.
        ("ai_apps_ui.rs", "ai_apps_dialog", 2),
        ("ai_apps_ui.rs", "ai_apps_start", 1),
        ("app.rs", "pick_as", 0),
        // Backup & data (#217): choosing a file to read.
        ("data_ui.rs", "pick_restore", 1),
        ("data_ui.rs", "pick_import", 1),
        ("app.rs", "set_clipboard_text_rich", 4),
        ("app.rs", "set_clipboard_image", 1),
        // Copied files (#221): the file list, and the paths as text when it fails or none is there.
        ("app.rs", "set_clipboard_files", 3),
        // Several snippets pasted together: pretends in practice mode, like `pick`.
        ("app.rs", "use_snippets_joined_as", 0),
        ("app.rs", "use_snippets_joined_filled", 1),
        // Paste one by one (#257): ending a queue clears the clipboard if it still holds the
        // queue's item.
        ("queue.rs", "clear_queue_clipboard", 1),
        // Several History items pasted together (#223): the same.
        ("history_pick.rs", "use_clips_joined_as", 0),
        ("history_pick.rs", "use_clips_joined_with", 0),
        ("history_pick.rs", "use_clips_joined_filled", 1),
        // Link actions (#222): opening the browser and the clipboard copy.
        ("app.rs", "use_link", 2),
        // Copy or paste a colour as HEX, RGB or HSL (#219): its clipboard write.
        ("app.rs", "use_color", 1),
        // Copy one part of a smart detail (#226): its clipboard write.
        ("app.rs", "copy_smart", 1),
        // "Copy text" on a picture (#227): its text goes to the clipboard.
        ("ocr.rs", "put_picture_text", 1),
        // Its clipboard branch.
        ("app.rs", "clear_history", 1),
        // The paste key press.
        ("app.rs", "after_use", 1),
        ("app.rs", "before_quit", 0),
        // The clipboard wipe on quit.
        ("app.rs", "wipe_clipboard_on_quit", 1),
        ("onboarding.rs", "factory_reset", 2),
        ("onboarding.rs", "reset_ui", 3),
        ("onboarding.rs", "clipy_block", 1),
        ("views.rs", "ask_set_history_aside", 0),
        ("snippets_ui/transfer.rs", "import_snippets", 1),
        ("snippets_ui/transfer.rs", "export_snippets", 1),
        // Export history…
        ("data_ui.rs", "export_history_button", 1),
        // Start ClipCraft when I log in.
        ("settings_ui/general.rs", "general", 1),
        // Read-only in practice mode.
        ("settings_ui/mod.rs", "settings_tab", 0),
        ("app_picker.rs", "app_picker_ui", 0),
        // Each press, resolved by `handle_global_hotkeys`.
        ("hotkeys.rs", "on_global_hotkey", 0),
        ("window.rs", "handle_tray", 0),
        // A script's `copy` (#233): practice mode is left first (`leave_practice_keeping_place`),
        // so the clipboard it writes is the real one, on purpose. (What an AI tool asks, #315,
        // reads the real store and never ends practice mode: `run_control` hands only the window
        // commands to this one.)
        ("control.rs", "run_window_control", 1),
        // Download and install an update (#75): each starts what `update_install` writes.
        ("app.rs", "download_update", 0),
        ("app.rs", "restart_to_update", 0),
        ("app.rs", "open_update_file", 0),
    ];

    /// Places that may make those calls without a check of their own, how many they make, and
    /// why.
    const ALLOWED: &[(&str, &str, usize, &str)] = &[
        (
            "ai_bridge/window.rs",
            "save",
            1,
            "the system's Save window an AI tool asked for (#358); reached only through `run_file_window`, which answers `busy` without showing it while practising",
        ),
        (
            "ai_bridge/window.rs",
            "open",
            1,
            "the system's Open window an AI tool asked for (#358); reached only through `run_file_window`, which answers `busy` without showing it while practising",
        ),
        (
            "ai_bridge/window.rs",
            "write_whole",
            3,
            "writes the export to the file the person chose in the Save window (#358), through a temporary file beside it; reached only from that window, which is never shown while practising",
        ),
        (
            "ai_activity.rs",
            "record",
            1,
            "appends to the activity log's own file; the practice store has no data folder (its log has no file), and Settings → AI tools is read-only in practice mode",
        ),
        (
            "ai_activity.rs",
            "clear",
            1,
            "deletes the activity log's own file; the practice store has no data folder (its log has no file), and Settings → AI tools is read-only in practice mode",
        ),
        (
            "backup.rs",
            "save_backup_text",
            5,
            "writes a backup file; reached from Settings → Backup & data, which is read-only in practice mode, and from the restore and import dialogs (`data_dialog` stops while practising)",
        ),
        (
            "auto_backup.rs",
            "rotate",
            2,
            "removes the oldest automatic backups after one was written, and this install's `.part` files an unfinished backup left; only the clipboard watcher starts it (`poll`), through `take_job`, which finds no backup folder in the practice store (it has no data folder), and the switch is read-only in practice mode",
        ),
        (
            "data_ui.rs",
            "data_section",
            1,
            "Choose folder only sets the backup folder's name; Settings is read-only in practice mode",
        ),
        (
            "data_ui.rs",
            "open_import",
            1,
            "reads the file the person picked; Maccy's reader (`clipcraft-import`) copies it to a folder of its own to read it there and removes that folder again; reached only from `pick_import`, which is guarded",
        ),
        (
            "control.rs",
            "listen",
            3,
            "makes (or finds out about) the control channel's socket or `control.pipe` in the data folder when the app starts, before any window or practice mode exists",
        ),
        (
            "control.rs",
            "cleanup",
            1,
            "removes that socket or `control.pipe` when the app quits",
        ),
        (
            "startup.rs",
            "note_update_relaunch",
            1,
            "writes the marker file the update's relaunch reads; called only by the update's hand-off, which is guarded",
        ),
        (
            "startup.rs",
            "take_update_relaunch",
            1,
            "removes that marker at the start of the app, before any window or practice mode exists",
        ),
        (
            "fuzz_api.rs",
            "transfer_sources",
            3,
            "the fuzz target's own temporary file",
        ),
        (
            "i18n_check.rs",
            "write_i18n_template",
            1,
            "a test run by hand: writes crates/clipcraft-i18n/i18n/template.yml in the source folder",
        ),
        (
            "app.rs",
            "put_clip_as",
            2,
            "reached only through `pick` and the paste queue, which pretends in practice mode",
        ),
        (
            "app.rs",
            "set_clipboard_text",
            1,
            "the plain form of `set_clipboard_text_rich`, which is guarded",
        ),
        (
            "app.rs",
            "put_secret",
            1,
            "reached only through `pick` and the paste queue, which pretends in practice mode",
        ),
        (
            "queue.rs",
            "queue_put_expanded",
            1,
            "reached only through the paste queue, which pretends in practice mode",
        ),
        (
            "app.rs",
            "use_snippet_id_keeping",
            1,
            "reached only through `pick`",
        ),
        (
            "app.rs",
            "use_snippet_filled",
            1,
            "reached only through `pick` (by way of `use_snippet`)",
        ),
        (
            "selection.rs",
            "restore",
            2,
            "puts the clipboard back after the copy-key fallback of `{selection}` (#375); that fallback starts only from `start_selection`, which does nothing while practising",
        ),
        (
            "about_ui.rs",
            "about",
            1,
            "Settings → About opens a web page: no data, no clipboard",
        ),
        (
            "about_ui.rs",
            "about_updates",
            1,
            "Settings → About opens the release page: no data, no clipboard",
        ),
        (
            "help_ui.rs",
            "other_help",
            1,
            "Settings → Help's Release notes opens the Releases page: no data, no clipboard",
        ),
        (
            "platform.rs",
            "launch",
            1,
            "the browser call itself, behind open_url and open_link; every caller is scanned",
        ),
        (
            "platform.rs",
            "set_concealed_text",
            1,
            "the marked clipboard write itself; every caller is scanned",
        ),
        (
            "platform.rs",
            "open_paste_permission_settings",
            1,
            "opens the system's settings to allow pasting: no data, no clipboard",
        ),
        (
            "platform.rs",
            "pick_apps",
            1,
            "only from the Exclusions window (app_picker_ui)",
        ),
        (
            "monitor.rs",
            "pass",
            1,
            "the watcher: the real store only, never a practice item",
        ),
        (
            "practice.rs",
            "writes_clipboard",
            3,
            "the copy guard's own test of egui's clipboard output",
        ),
        (
            "save.rs",
            "run",
            1,
            "the save thread writes a store's data folder; a practice store has none \
             (asserted in enter_practice)",
        ),
        (
            "save.rs",
            "write_png",
            1,
            "the save thread writes a store's data folder; a practice store has none",
        ),
        (
            "private.rs",
            "create",
            1,
            "the owner-only file opener itself; every caller is scanned",
        ),
        (
            "save.rs",
            "write_atomic",
            2,
            "the save thread writes a store's data folder; a practice store has none",
        ),
        (
            "secrets.rs",
            "(top)",
            1,
            "`keyring::Error` in the error type: no call",
        ),
        (
            "secrets.rs",
            "entry",
            2,
            "`Vault::System` only; a practice store's vault is memory-only (asserted in renumber)",
        ),
        (
            "secrets.rs",
            "set",
            1,
            "`Vault::System` only; a practice store's vault is memory-only (asserted in renumber)",
        ),
        (
            "secrets.rs",
            "get",
            1,
            "`Vault::System` only; a practice store's vault is memory-only (asserted in renumber)",
        ),
        (
            "secrets.rs",
            "delete",
            2,
            "`Vault::System` only; a practice store's vault is memory-only (asserted in renumber)",
        ),
        (
            "secrets.rs",
            "write_private",
            4,
            "the fingerprint key in the real data folder; a practice store has none",
        ),
        (
            "settings_ui/privacy.rs",
            "export_history",
            1,
            "only from Export history… in `export_history_button`, after its file dialog",
        ),
        (
            "snippets_ui/transfer.rs",
            "export_to",
            1,
            "only from `export_snippets`, after its file dialog",
        ),
        (
            "update_install.rs",
            "download_to_file",
            3,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "run",
            2,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "steps",
            4,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "writable",
            2,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "stage_app",
            3,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "stage_appimage",
            3,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "update_install.rs",
            "discard",
            2,
            "the update download's own temporary folder and staged copy (#75): only from `download_update`, `restart_to_update` and quitting, which refuse in practice mode and from a tour",
        ),
        (
            "snippet_files.rs",
            "copy_pictures",
            1,
            "loading the real data folder; a practice store is never loaded from one",
        ),
        (
            "snippet_files.rs",
            "migrate",
            1,
            "moving the real data folder's snippets.json at start; a practice store has no data folder",
        ),
        (
            "snippet_files.rs",
            "save",
            1,
            "the save thread writes a store's data folder; a practice store has none",
        ),
        (
            "store.rs",
            "load_history",
            1,
            "loading the real data folder; a practice store is never loaded from one",
        ),
        (
            "store.rs",
            "read_or_set_aside",
            1,
            "loading the real data folder; a practice store is never loaded from one",
        ),
        (
            "store.rs",
            "set_history_aside",
            2,
            "only from `ask_set_history_aside`, which refuses in practice mode",
        ),
    ];

    /// The calls that reach outside the window: the clipboard (also egui's own copy output),
    /// the paste key, file dialogs and file writes, the browser, the system vault, the login
    /// item and Restore factory settings.
    const OUTSIDE: &[&str] = &[
        "set_clipboard_text(",
        "set_clipboard_text_rich(",
        "clip_rich::write(",
        "set_clipboard_image(",
        "set_concealed_text(",
        ".set_image(",
        ".file_list(&",
        ".set_text(",
        "copy_text(",
        "copy_image(",
        "OutputCommand::CopyText",
        "OutputCommand::CopyImage",
        "OutputCommand::TextSelectionSettled",
        "paste_into_front_app(",
        "FileDialog::new(",
        "fs::write(",
        "private::write(",
        "private::create(",
        "File::create(",
        "OpenOptions::new(",
        "fs::rename(",
        "fs::copy(",
        // Maccy's reader copies the file the person picked (`clipcraft-import`), so the call that
        // reads a source's file is listed as the call that reaches outside.
        ".parse_file(",
        // The folder files are written by `clipcraft_snippets::files`; the app reaches them only
        // through `snippet_files.rs`, which is listed above.
        "clipcraft_snippets::files::save(",
        "clipcraft_snippets::files::migrate(",
        "clipcraft_snippets::files::copy_pictures(",
        "fs::remove_file(",
        "fs::remove_dir",
        "open_url(",
        "open_link(",
        // An AI app's own link (#370) and a program started for it.
        "open_app_link(",
        "Running::start(",
        "OpenUrl",
        "keyring::",
        ".set_password(",
        ".get_password(",
        ".delete_credential(",
        "set_launch_at_login(",
        "factory_reset(",
    ];

    /// `.clear()` on a clipboard handle: a receiver named `cb` or `…_cb`, `clipboard` or
    /// `…_clipboard`, or `self.clipboard.system` (not `clipboard_wipes`, a list).
    fn clears_a_clipboard(line: &str) -> Option<usize> {
        let mut from = 0;
        while let Some(at) = line[from..].find(".clear()").map(|x| x + from) {
            let receiver: String = line[..at]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let last = receiver.rsplit('.').next().unwrap_or("");
            let handle = last == "cb"
                || last.ends_with("_cb")
                || last == "clipboard"
                || last.ends_with("_clipboard")
                || (last == "system" && receiver.contains("clipboard"));
            if handle {
                return Some(at);
            }
            from = at + 1;
        }
        None
    }

    /// Every call in `body` that reaches outside the window: (byte offset in `body`, call).
    /// The function's own name on its first line isn't a call.
    fn outside_calls(body: &str) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        let mut at = 0;
        for (n, line) in body.split_inclusive('\n').enumerate() {
            let skip = if n == 0 {
                fn_header(line).map_or(0, |(_, end)| end)
            } else {
                0
            };
            let rest = &line[skip..];
            for call in OUTSIDE {
                let mut from = 0;
                while let Some(i) = rest[from..].find(call).map(|x| x + from) {
                    out.push((at + skip + i, call.to_string()));
                    from = i + call.len();
                }
            }
            if let Some(i) = clears_a_clipboard(rest) {
                out.push((at + skip + i, "clipboard .clear()".to_string()));
            }
            at += line.len();
        }
        out.sort();
        out
    }

    /// The scan of `fns` against `guarded` and `allowed`: every problem found.
    fn scan(
        fns: &[(String, String, String)],
        guarded: &[(&str, &str, usize)],
        allowed: &[(&str, &str, usize, &str)],
    ) -> Vec<String> {
        let mut bad = Vec::new();
        let body_of = |file: &str, name: &str| -> Option<String> {
            let parts: Vec<&str> = fns
                .iter()
                .filter(|(f, n, _)| f == file && n == name)
                .map(|(_, _, b)| b.as_str())
                .collect();
            (!parts.is_empty()).then(|| parts.concat())
        };
        for (file, name, count) in guarded {
            let Some(body) = body_of(file, name) else {
                bad.push(format!("{file}: no function {name}"));
                continue;
            };
            let Some(guard) = body.find("practising()") else {
                bad.push(format!("{file}: {name} lost its practice-mode guard"));
                continue;
            };
            let calls = outside_calls(&body);
            for (at, call) in &calls {
                if *at < guard {
                    bad.push(format!(
                        "{file}: {name} calls {call} before its practice-mode guard"
                    ));
                }
            }
            if calls.len() != *count {
                let list: Vec<&str> = calls.iter().map(|(_, c)| c.as_str()).collect();
                bad.push(format!(
                    "{file}: {name} makes {} such calls, not {count} ({}): guard each new one \
                     and update the count",
                    calls.len(),
                    list.join(", ")
                ));
            }
        }
        for (file, name, count, why) in allowed {
            let calls = body_of(file, name).map_or_else(Vec::new, |b| outside_calls(&b));
            let n = calls.len();
            if n == 0 {
                bad.push(format!(
                    "{file}: {name} ({why}) makes no such call any more: remove it from ALLOWED"
                ));
            } else if n != *count {
                let list: Vec<&str> = calls.iter().map(|(_, c)| c.as_str()).collect();
                bad.push(format!(
                    "{file}: {name} ({why}) makes {n} such calls, not {count} ({}): check the \
                     reason still holds for each one and update the count, or guard the new one",
                    list.join(", ")
                ));
            }
        }
        for (file, name, body) in fns {
            let listed = guarded.iter().any(|(f, n, _)| f == file && n == name)
                || allowed.iter().any(|(f, n, _, _)| f == file && n == name);
            if listed {
                continue;
            }
            for (_, call) in outside_calls(body) {
                bad.push(format!("{file}: {name} calls {call}"));
            }
        }
        bad.sort();
        bad.dedup();
        bad
    }

    /// §9.3: every guarded function still checks `practising()`, before each call it makes that
    /// reaches outside the window and with no new such call, and every such call sits in one of
    /// them, or in a place listed with its reason.
    #[test]
    fn guarded_calls_stay_guarded() {
        let fns = functions();
        let mut bad = scan(&fns, GUARDED, ALLOWED);
        // The ones "reached only through `pick`" are called from nowhere else.
        let only_pick = [
            "use_clip_as",
            "use_secret",
            "use_snippet_id",
            "use_snippet_id_keeping",
            "use_snippet",
        ];
        for (file, name, body) in &fns {
            // (The sheet that asks for a snippet's fields is opened by a pick and finishes it.)
            let inside = file == "app.rs"
                && (name == "pick_as" || name == "pick" || only_pick.contains(&name.as_str()))
                || file == "ask_ui.rs" && name == "ask_finish";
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

    /// Fake source for the scan's own tests: a guarded function with its one guarded call,
    /// and every `fn` form.
    const FIXTURE: &str = r##"
impl ShelfApp {
    pub(crate) fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let practising = self.practising();
        if !practising && ui.button("Start at login").clicked() {
            crate::platform::set_launch_at_login(true);
        }
        let label = "a CLOSE in a string OPEN";
        let raw = r#"CLOSE and "OPEN"#;
        let _ = (label, raw);
    }
    pub(super) async fn helper() -> bool {
        true
    }
    unsafe extern "C" fn callback() {}
    const fn limit() -> u32 {
        fn nested() {}
        3
    }
}
"##;

    /// `FIXTURE` with real braces in its strings (written as words here, so the stripping of
    /// this test module in `code_only`, which counts braces in strings too, isn't thrown off).
    fn fixture() -> String {
        FIXTURE.replace("CLOSE", "}").replace("OPEN", "{")
    }

    /// `code` split as the scan does, as file "fixture.rs".
    fn fixture_fns(code: &str) -> Vec<(String, String, String)> {
        split_fns(&crate::i18n::coverage::code_only(code))
            .into_iter()
            .map(|(n, b)| ("fixture.rs".to_string(), n, b))
            .collect()
    }

    /// `FIXTURE` with `extra` added as the last line of `settings_tab`.
    fn fixture_with(extra: &str) -> Vec<(String, String, String)> {
        let code = fixture().replace(
            "        let _ = (label, raw);\n",
            &format!("        let _ = (label, raw);\n        {extra}\n"),
        );
        fixture_fns(&code)
    }

    const FIXTURE_GUARDED: &[(&str, &str, usize)] = &[("fixture.rs", "settings_tab", 1)];

    /// The splitter sees every `fn` form, nested ones too, and braces inside strings don't
    /// end a function.
    #[test]
    fn the_scan_splits_every_fn_form() {
        let fns = fixture_with("");
        let names: Vec<&str> = fns.iter().map(|(_, n, _)| n.as_str()).collect();
        for name in ["settings_tab", "helper", "callback", "limit", "nested"] {
            assert!(names.contains(&name), "{name} in {names:?}");
        }
        let body = |name: &str| {
            fns.iter()
                .find(|(_, n, _)| n == name)
                .map(|(_, _, b)| b.clone())
                .unwrap()
        };
        assert!(body("settings_tab").contains("let _ = (label, raw);"));
        assert!(body("limit").contains('3'), "after the nested function");
        assert!(!body("limit").contains("fn nested"));
        assert!(!body("helper").contains("set_launch_at_login"));
        assert!(
            scan(&fns, FIXTURE_GUARDED, &[]).is_empty(),
            "the clean fixture passes"
        );
    }

    /// A `;` inside `[]` or `()` in a header doesn't end the function: the call in its body is
    /// still its own, and a bodiless one still ends at its `;`.
    #[test]
    fn the_scan_reads_array_types_in_a_header() {
        let code = "trait T {\n    fn g(x: [u8; 2]);\n}\nfn f() -> [u8; 2] {\n    \
                    crate::platform::open_url(\"x\");\n    [0; 2]\n}\nfn h(p: (u8, [u8; 1])) {}\n";
        let fns = fixture_fns(code);
        let bad = scan(&fns, &[], &[]);
        assert_eq!(bad, ["fixture.rs: f calls open_url("], "{fns:?}");
        let body = |name: &str| fns.iter().find(|(_, n, _)| n == name).unwrap().2.clone();
        assert!(body("g").contains("fn g(x: [u8; 2]);"));
        assert!(!body("g").contains("fn f"));
        assert!(body("f").contains("[0; 2]"));
        assert!(body("h").contains("fn h"));
    }

    /// A count that doesn't match says what to do, for `GUARDED` and `ALLOWED` alike.
    #[test]
    fn the_scan_says_what_to_do_on_a_count_mismatch() {
        let fns = fixture_with("");
        let guarded = scan(&fns, &[("fixture.rs", "settings_tab", 2)], &[]);
        let allowed = scan(&fns, &[], &[("fixture.rs", "settings_tab", 2, "a reason")]);
        for (bad, next) in [(guarded, "update the count"), (allowed, "update the count")] {
            assert!(
                bad.iter()
                    .any(|b| b.contains("makes 1 such calls, not 2") && b.contains(next)),
                "{bad:?}"
            );
        }
        let gone = scan(&fns, &[], &[("fixture.rs", "helper", 1, "a reason")]);
        assert!(
            gone.iter()
                .any(|b| b.contains("helper (a reason) makes no such call any more: remove it")),
            "{gone:?}"
        );
    }

    /// The negative fixtures: an unguarded call added inside a guarded function fails the
    /// scan, and so does a call before the guard, or in a function of any other `fn` form.
    #[test]
    fn the_scan_catches_an_unguarded_call_in_a_guarded_function() {
        for extra in [
            "crate::platform::open_url(\"https://example.com\");",
            "let _ = self.clipboard.system.as_mut().map(|cb| cb.clear());",
            "std::fs::write(\"notes.txt\", \"x\").ok();",
            "ui.ctx().copy_text(\"sample\".into());",
            "keyring::Entry::new(\"ClipCraft\", \"1\").ok();",
        ] {
            let bad = scan(&fixture_with(extra), FIXTURE_GUARDED, &[]);
            assert!(
                bad.iter()
                    .any(|b| b.contains("settings_tab makes 2 such calls")),
                "{extra}: {bad:?}"
            );
        }
        // Before the guard, even with the count right.
        let code = fixture().replace(
            "        let practising = self.practising();\n",
            "        crate::platform::open_url(\"https://example.com\");\n        let practising = self.practising();\n",
        );
        let bad = scan(
            &fixture_fns(&code),
            &[("fixture.rs", "settings_tab", 2)],
            &[],
        );
        assert!(
            bad.iter()
                .any(|b| b.contains("settings_tab calls open_url( before its practice-mode guard")),
            "{bad:?}"
        );
        // In a `pub(super) async fn`, an `unsafe extern` one or a nested one.
        for (from, to, name) in [
            (
                "        true\n",
                "        let _ = std::fs::write(\"x\", \"y\");\n        true\n",
                "helper",
            ),
            (
                "fn callback() {}",
                "fn callback() { let _ = self.cb.clear(); }",
                "callback",
            ),
            (
                "fn nested() {}",
                "fn nested() { crate::platform::open_url(\"x\"); }",
                "nested",
            ),
        ] {
            let code = fixture().replace(from, to);
            let bad = scan(&fixture_fns(&code), FIXTURE_GUARDED, &[]);
            assert!(
                bad.iter()
                    .any(|b| b.starts_with(&format!("fixture.rs: {name} calls"))),
                "{name}: {bad:?}"
            );
        }
    }

    /// #364: "Delete now" or "Keep it" on a system notification during a practice tour acts on
    /// the real item it is about (practice mode is left first), not on the sample store, where
    /// that id isn't.
    #[test]
    fn a_notification_button_during_practice_acts_on_the_real_item() {
        use crate::temp_notice::Action;
        let ctx = egui::Context::default();
        let (dir, mut real) = real_store("practice-notice");
        real.add_text_rich("4242 4242 4242 4242".into(), false, None);
        real.add_text_rich("Zx9!kQ2#vB7$".into(), false, None);
        let (card, key) = (real.clips[1].id, real.clips[0].id);
        assert!(real.clips[0].expires_at.is_some() && real.clips[1].expires_at.is_some());
        let mut app = app_on(&ctx, real);

        app.enter_practice(&ctx, Some(&DELETE));
        app.notice_action(&ctx, Action::Delete, card);
        assert!(!app.practising(), "practice mode was left");
        assert!(
            !app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.id == card),
            "the real item was deleted"
        );

        app.enter_practice(&ctx, Some(&DELETE));
        app.notice_action(&ctx, Action::Keep, key);
        assert!(!app.practising());
        let kept = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == key)
            .map(|c| c.expires_at);
        assert_eq!(kept, Some(None), "the real item was kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
