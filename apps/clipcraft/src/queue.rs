//! Paste one by one (#257, step 2 of #223): after picking several History items, each paste
//! gives the next one.
//!
//! ClipCraft cannot see a paste that you do yourself in another app (⌘V): no system tells it,
//! and a global listener on ⌘V / Ctrl+V would swallow the key. So the queue moves on only
//! when ClipCraft knows: the shortcut "Paste next" (Settings → Shortcuts; registered only
//! while a queue is running), the Next button of the little indicator, or its Stop button.
//! With "Paste automatically" on, the shortcut presses the paste key itself and then loads the
//! next item; with it off, the shortcut only loads the next item (you paste it with ⌘V).
//!
//! The queue holds ids in pick order. Each item goes alone on the clipboard, never joined: a
//! picture is an item like any other, a saved secret keeps its own rules (marked private,
//! wiped after the temporary time) and a hidden item is marked private too. Whatever the
//! queue puts on the clipboard is remembered as seen, so none of it is saved as a new History
//! item, and when the queue ends the clipboard is cleared if it still holds the queue's item.
//!
//! An item pasted from a snippet (#373) is that snippet when its turn comes (#386), as when it
//! is pasted alone: it asks for its fields (a sheet; Esc leaves the queue where it was) and
//! fills in `{date}`, `{clipboard}` and `{selection}` then, not when the queue was started
//! (`crate::turn`). A snippet that is gone leaves the stored text. A queue an AI tool started
//! puts every item as stored.
//!
//! The queue itself (`PasteQueue`) is plain data and functions, tested without a window.

use crate::app::ShelfApp;
use crate::hotkeys::{HotAction, HotTarget};
use crate::store::{hash_image, hash_text};
use crate::sync::LockExt;
use eframe::egui;

/// The ids to paste, in the order they were picked, and where the queue stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasteQueue {
    ids: Vec<u64>,
    /// The item that is on the clipboard now.
    pos: usize,
}

/// What `advance` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    /// There is a next item: it is the current one now.
    Next,
    /// That was the last one: the queue is over (it never wraps round to the first).
    Done,
}

impl PasteQueue {
    /// A queue of `ids` in this order, each once. None for fewer than two: one item is just a
    /// paste.
    pub fn new(ids: &[u64]) -> Option<Self> {
        let mut seen = Vec::with_capacity(ids.len());
        for id in ids {
            if !seen.contains(id) {
                seen.push(*id);
            }
        }
        (seen.len() >= 2).then_some(Self { ids: seen, pos: 0 })
    }

    /// The item to paste now.
    pub fn current(&self) -> Option<u64> {
        self.ids.get(self.pos).copied()
    }

    /// (this item's place from 1, how many there are): "2 of 5".
    pub fn place(&self) -> (usize, usize) {
        ((self.pos + 1).min(self.ids.len()), self.ids.len())
    }

    /// The current item is the last.
    pub fn on_last(&self) -> bool {
        self.pos + 1 >= self.ids.len()
    }

    /// Move to the next item, or say the queue is over.
    pub fn advance(&mut self) -> Advance {
        if self.on_last() {
            Advance::Done
        } else {
            self.pos += 1;
            Advance::Next
        }
    }

    /// Take out the items that `exists` says are gone (deleted meanwhile). The queue stays on
    /// the same item, or on the one after it when that one is gone. True when the current item
    /// changed (the clipboard must be loaded again).
    pub fn drop_missing(&mut self, exists: impl Fn(u64) -> bool) -> bool {
        let current = self.current();
        let mut kept_before = 0;
        let mut kept = Vec::with_capacity(self.ids.len());
        for (i, id) in self.ids.iter().enumerate() {
            if exists(*id) {
                if i < self.pos {
                    kept_before += 1;
                }
                kept.push(*id);
            }
        }
        self.ids = kept;
        self.pos = kept_before;
        self.current() != current
    }
}

/// What the queue put on the clipboard last, to clear it again only if it is still there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Text(u64),
    Image(u64),
}

/// Something the queue does a moment later: the paste key needs time to land before the
/// clipboard changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Later {
    /// Load the next item on the clipboard.
    Load,
    /// The last item was pasted: end the queue.
    Finish,
}

/// How long after pressing the paste key the clipboard may change (the key goes after 350 ms,
/// see `monitor::paste_into_front_app`).
const PASTE_SETTLE_SECS: f64 = 1.0;

/// What `queue_load` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loaded {
    /// The item is on the clipboard (or its turn is later: see [`Resume::Preload`]).
    Yes,
    /// A sheet or a reading of `{selection}` is under way; it goes on by itself.
    Waiting,
    /// Nothing to load, or the clipboard refused it.
    No,
}

/// What goes on once an item that had to wait (for its fields or `{selection}`) is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resume {
    /// The queue was just started: the rest of `start_queue`.
    Start,
    /// Next moved to it: nothing more, it is on the clipboard.
    Next,
    /// The paste shortcut: paste it now.
    Paste,
    /// Right after the last paste landed. The turn is the next press, so an item that has to
    /// ask or read the selection is left for it.
    Preload,
}

/// The filled-in text of the current linked item, until the queue moves on.
#[derive(Clone, Debug)]
struct Ready {
    id: u64,
    text: String,
    /// Its fields were asked or `{selection}` was read for it, so the text waits for the paste
    /// as it is. Any other item is filled in again when it is pasted (#386).
    asked: bool,
    /// How far the caret goes back after pasting it (`{cursor}`).
    back: usize,
}

/// The running queue, if any.
#[derive(Default)]
pub struct QueueState {
    pub(crate) queue: Option<PasteQueue>,
    /// Every item is put as stored (a queue an AI tool started).
    stored: bool,
    ready: Option<Ready>,
    /// The last text the person copied themselves while the queue ran: what `{clipboard}` is
    /// (never what the queue put there itself, which also takes the clipboard's place).
    theirs: Option<String>,
    /// An item is waiting for its fields or `{selection}`, and what to do when it has them.
    waiting: Option<Resume>,
    put: Option<Put>,
    /// What to do and when (egui seconds). While set, new presses wait: the paste key of the
    /// last one has not landed yet.
    later: Option<(f64, Later)>,
    /// Where the indicator window goes (the bottom centre of the screen the pointer was on).
    place: Option<egui::Pos2>,
    /// The last "2 of 5" announced to a screen reader.
    spoken: Option<(usize, usize)>,
}

impl QueueState {
    /// A queue is running.
    pub fn active(&self) -> bool {
        self.queue.is_some()
    }
}

/// What the indicator's buttons asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Asked {
    next: bool,
    stop: bool,
}

/// The words under "2 of 5": what the shortcut does. `key` is the shortcut as shown (empty:
/// none is set).
fn hint_text(key: &str, auto_paste: bool) -> String {
    use crate::i18n::{t, tf};
    match (key.is_empty(), auto_paste) {
        (true, _) => t("No shortcut set (Settings → Shortcuts). Use Next.").to_string(),
        (false, true) => tf("{} pastes it and moves on", &[&key]),
        (false, false) => tf("Paste it, then press {} for the next one", &[&key]),
    }
}

/// The indicator: "2 of 5", what the shortcut does, Next and Stop. The same pill in its own
/// small window and, in a check picture, over the window.
fn indicator_ui(
    ui: &mut egui::Ui,
    place: (usize, usize),
    on_last: bool,
    hint: &str,
    ctx: &egui::Context,
) -> Asked {
    use crate::i18n::tf;
    use crate::theme::{self as th, Step, Weight};
    use crate::widgets::{Kind, button};
    let pal = th::pal(ctx);
    let mut asked = Asked::default();
    let count = tf("{} of {}", &[&place.0, &place.1]);
    let spoken = tf("Paste one by one: {} of {}", &[&place.0, &place.1]);
    egui::Frame::new()
        .fill(pal.raised)
        .stroke(egui::Stroke::new(1.0, pal.border_subtle))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(INDICATOR_SIZE.x - 24.0 - 2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let head = ui.label(
                        egui::RichText::new(&count)
                            .font(th::font_at(ctx, Step::Heading, Weight::SemiBold))
                            .color(pal.text_primary),
                    );
                    head.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken)
                    });
                    ui.label(
                        egui::RichText::new(hint)
                            .font(th::font_at(ctx, Step::Caption, Weight::Regular))
                            .color(pal.text_secondary),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    asked.stop = button(ui, Kind::Secondary, "Stop").clicked();
                    asked.next =
                        button(ui, Kind::Primary, if on_last { "Done" } else { "Next" }).clicked();
                });
            });
        });
    asked
}

impl ShelfApp {
    /// ⇧⌘O and "Paste one by one": start a queue of `ids` (the picked History items, in pick
    /// order). The first goes on the clipboard now; the window steps aside as it does after any
    /// copy, so the next paste lands in the app you were using.
    pub(crate) fn start_queue(&mut self, ctx: &egui::Context, ids: &[u64]) {
        self.start_queue_as(ctx, ids, false);
    }

    /// `start_queue` for an AI tool: every item goes on the clipboard as stored, never filled
    /// in from a snippet (nothing is asked or read on its behalf).
    pub(crate) fn start_queue_stored(&mut self, ctx: &egui::Context, ids: &[u64]) {
        self.start_queue_as(ctx, ids, true);
    }

    fn start_queue_as(&mut self, ctx: &egui::Context, ids: &[u64], stored: bool) {
        use crate::i18n::t;
        if self.practising() {
            // Pretends, as every paste does in a tour.
            self.toasts.info(ctx, t("Practice: nothing was pasted"));
            return;
        }
        // A sheet for another snippet's fields is open: it stays, and this press does nothing.
        if self.dialogs.ask.is_some() {
            return;
        }
        let have: Vec<u64> = {
            let s = self.store.lock_or_recover();
            ids.iter()
                .copied()
                .filter(|id| s.clips.iter().any(|c| c.id == *id))
                .collect()
        };
        let Some(queue) = PasteQueue::new(&have) else {
            self.toasts.info(
                ctx,
                t("Pick two or more items first (Shift-click or ⌘-click), then paste them one by one."),
            );
            return;
        };
        if self.queue.active() {
            self.stop_queue(ctx, false);
        }
        self.queue = QueueState {
            queue: Some(queue),
            stored,
            ..QueueState::default()
        };
        match self.queue_load(ctx, Resume::Start) {
            Loaded::No => self.queue = QueueState::default(),
            Loaded::Waiting => {}
            Loaded::Yes => self.queue_started(ctx),
        }
    }

    /// The first item is on the clipboard: show the indicator, turn the shortcut on.
    fn queue_started(&mut self, ctx: &egui::Context) {
        use crate::i18n::tf;
        let total = self.queue.queue.as_ref().map_or(0, |q| q.place().1);
        self.queue.place = self.indicator_place(ctx);
        self.hotkeys.queue_active = true;
        self.apply_hotkeys();
        self.toasts.success(
            ctx,
            tf(
                "Paste one by one: {} items. The first is on the clipboard.",
                &[&total],
            ),
        );
        // Out of the way, as after a copy.
        let hide = self.store.lock_or_recover().settings.hide_after_use;
        if self.popup.open.is_some() {
            self.hide_window(ctx);
            self.restore_full_layout(ctx);
        } else if hide && self.screenshot.is_none() {
            self.hide_window(ctx);
        }
    }

    /// Put the current item on the clipboard (dropping items deleted meanwhile): as stored, or,
    /// for an item pasted from a snippet, filled in now (#386). A sheet for its fields or a
    /// reading of `{selection}` is `Waiting`: it goes on as `resume` says when it is done.
    fn queue_load(&mut self, ctx: &egui::Context, resume: Resume) -> Loaded {
        self.queue_note_theirs();
        let gone: Vec<u64> = {
            let s = self.store.lock_or_recover();
            let Some(q) = &self.queue.queue else {
                return Loaded::No;
            };
            q.ids
                .iter()
                .copied()
                .filter(|id| !s.clips.iter().any(|c| c.id == *id))
                .collect()
        };
        if !gone.is_empty()
            && let Some(q) = &mut self.queue.queue
        {
            q.drop_missing(|id| !gone.contains(&id));
        }
        let Some(id) = self.queue.queue.as_ref().and_then(PasteQueue::current) else {
            return Loaded::No;
        };
        let linked = if self.queue.stored {
            None
        } else {
            self.linked_text_of(id)
        };
        if let Some(l) = linked {
            return self.queue_turn(ctx, id, &l.content, resume);
        }
        if !self.put_clip(ctx, id) {
            return Loaded::No;
        }
        let s = self.store.lock_or_recover();
        self.queue.put = s.clips.iter().find(|c| c.id == id).map(|c| {
            if c.is_image() {
                Put::Image(s.last_seen)
            } else {
                Put::Text(s.last_seen)
            }
        });
        Loaded::Yes
    }

    /// Remember the clipboard's text when it is not one the queue put there: it is what the
    /// person copied, and the queue is about to take its place.
    fn queue_note_theirs(&mut self) {
        let Some(now) = self.clipboard_text_now() else {
            return;
        };
        let own = matches!(self.queue.put, Some(Put::Text(h)) if hash_text(&now) == h);
        if !own {
            self.queue.theirs = Some(now);
        }
    }

    /// The turn of item `id`, which stands for the snippet whose text is `content`.
    fn queue_turn(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        resume: Resume,
    ) -> Loaded {
        // Asked for already (the sheet or the reading is done): the text waits for the paste.
        // Any other item is filled in when it is pasted, so `{time}` and `{clipboard}` are
        // those of that moment, not of the moment it was loaded onto the clipboard (#386).
        if let Some(r) = self.queue.ready.clone().filter(|r| r.id == id && r.asked) {
            return if self.queue_put_expanded(ctx, &r.text) {
                Loaded::Yes
            } else {
                Loaded::No
            };
        }
        let needs = crate::turn::needs(content);
        let waits = !needs.asks.is_empty() || needs.selection;
        if waits && resume == Resume::Preload {
            return Loaded::Yes;
        }
        if !needs.asks.is_empty() {
            if self.screenshot.is_none() {
                crate::platform::show(ctx);
            }
            self.queue.waiting = Some(resume);
            self.dialogs.ask = Some(crate::ask_ui::AskSheet::new(
                needs.asks,
                crate::ask_ui::AskJob::Queue {
                    id,
                    content: content.to_string(),
                },
                false,
            ));
            return Loaded::Waiting;
        }
        if needs.selection {
            self.queue.waiting = Some(resume);
            if self.queue_read_selection(ctx, id, content, None) {
                return Loaded::Waiting;
            }
            self.queue.waiting = None;
        }
        // Nothing to ask or read: fill in at once.
        if self.queue_fill(ctx, id, content, None, None) {
            Loaded::Yes
        } else {
            Loaded::No
        }
    }

    /// The fields are answered (`answers`): read `{selection}` if it is used, then fill in.
    pub(crate) fn queue_filled(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        answers: Option<&[(String, String)]>,
    ) {
        if !(crate::turn::needs(content).selection
            && self.queue_read_selection(ctx, id, content, answers))
        {
            self.queue_expanded(ctx, id, content, answers, None);
        }
    }

    /// Start reading `{selection}` for item `id`. False when nothing can be read.
    fn queue_read_selection(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        answers: Option<&[(String, String)]>,
    ) -> bool {
        self.start_selection(
            ctx,
            crate::selection::Then::Queue {
                id,
                content: content.to_string(),
                answers: answers.map(<[_]>::to_vec),
            },
            true,
        )
    }

    /// Item `id` is filled in (`selection`: what was read, if anything): put it on the
    /// clipboard and go on as the item was waiting for.
    pub(crate) fn queue_expanded(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        answers: Option<&[(String, String)]>,
        selection: Option<&str>,
    ) {
        let resume = self.queue.waiting;
        let ok = self.queue_fill(ctx, id, content, answers, selection);
        if resume.is_none() {
            return;
        }
        match (ok, resume) {
            (false, _) => self.stop_queue(ctx, false),
            (true, Some(Resume::Start)) => self.queue_started(ctx),
            (true, Some(Resume::Paste)) => self.queue_next(ctx, true),
            _ => {}
        }
    }

    /// Fill in item `id` and put it on the clipboard, ready for its paste. False when the
    /// clipboard refused it or the item is not the current one any more.
    fn queue_fill(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        content: &str,
        answers: Option<&[(String, String)]>,
        selection: Option<&str>,
    ) -> bool {
        self.queue.waiting = None;
        if self.queue.queue.as_ref().and_then(PasteQueue::current) != Some(id) {
            return false;
        }
        // What you copied yourself, not what the queue put there.
        self.queue_note_theirs();
        let clip = self.queue.theirs.clone();
        let needs = crate::turn::needs(content);
        let out = crate::turn::expand(content, clip.as_deref(), selection, answers.unwrap_or(&[]));
        let cursor_on = self.store.lock_or_recover().settings.snippet_cursor;
        let back = if cursor_on {
            crate::placeholders::usable_back(out.back)
        } else {
            0
        };
        if !self.queue_put_expanded(ctx, &out.text) {
            return false;
        }
        self.queue.ready = Some(Ready {
            id,
            text: out.text,
            asked: !needs.asks.is_empty() || needs.selection,
            back,
        });
        true
    }

    /// Put a filled-in item's text on the clipboard, and remember it as the queue's.
    fn queue_put_expanded(&mut self, ctx: &egui::Context, text: &str) -> bool {
        if !self.set_clipboard_text(text, false) {
            self.toasts.clipboard_error(ctx);
            return false;
        }
        self.queue.put = Some(Put::Text(hash_text(text)));
        true
    }

    /// The item is pasted or passed: it counts as a use of its snippet, and what was filled in
    /// for it is forgotten.
    fn queue_used(&mut self, id: Option<u64>) {
        self.queue.ready = None;
        if let Some(id) = id.filter(|_| !self.queue.stored) {
            self.store.lock_or_recover().count_linked_use(id);
        }
    }

    /// Where the indicator goes: the bottom centre of the screen the pointer is on.
    fn indicator_place(&self, ctx: &egui::Context) -> Option<egui::Pos2> {
        if self.screenshot.is_some() {
            return None;
        }
        let screen = crate::platform::screen_under_cursor(ctx.pixels_per_point())?;
        Some(egui::pos2(
            screen.center().x - INDICATOR_SIZE.x / 2.0,
            screen.bottom() - INDICATOR_SIZE.y - 24.0,
        ))
    }

    /// The shortcut "Paste next", the Next button and the Done/Next of a screen reader: with
    /// `paste` the current item is pasted into the front app first, then the next one is loaded
    /// a moment later; without it the next one is loaded at once (you pasted this one yourself).
    pub(crate) fn queue_next(&mut self, ctx: &egui::Context, paste: bool) {
        if !self.queue.active() {
            return;
        }
        if self.practising() {
            self.queue = QueueState::default();
            return;
        }
        // The last paste key has not landed yet: another press now would paste the wrong item.
        if self.queue.later.is_some() || self.queue.waiting.is_some() {
            return;
        }
        // Another snippet's sheet is open: the press is ignored, and the sheet is not replaced
        // by this item's (#386).
        if self.dialogs.ask.is_some() {
            return;
        }
        // A pop-up that came from a field of ClipCraft's own window is closed first, with its
        // field forgotten: the queue pastes into the app in front, and nothing may be put into
        // the field when that pop-up is closed later (#382).
        if paste && self.own_field_active() {
            self.dismiss_popup(ctx);
        }
        let now = ctx.input(|i| i.time);
        if paste {
            // Whatever was copied meanwhile, the item to paste is the queue's.
            match self.queue_load(ctx, Resume::Paste) {
                Loaded::No => {
                    self.stop_queue(ctx, false);
                    return;
                }
                // Its fields are asked: it is pasted when they are answered.
                Loaded::Waiting => return,
                Loaded::Yes => {}
            }
            let current = self.queue.queue.as_ref().and_then(PasteQueue::current);
            let back = self.queue.ready.as_ref().map_or(0, |r| r.back);
            self.clipboard.paste_blocked = false;
            self.after_use(ctx, true, back);
            if self.clipboard.paste_blocked {
                // Without the system permission nothing was pasted: stay on this item.
                return;
            }
            self.queue_used(current);
            let on_last = self.queue.queue.as_ref().is_some_and(PasteQueue::on_last);
            self.queue.later = Some((
                now + PASTE_SETTLE_SECS,
                if on_last { Later::Finish } else { Later::Load },
            ));
            if !on_last && let Some(q) = &mut self.queue.queue {
                q.advance();
            }
        } else {
            let current = self.queue.queue.as_ref().and_then(PasteQueue::current);
            self.queue_used(current);
            let step = self.queue.queue.as_mut().map(PasteQueue::advance);
            match step {
                Some(Advance::Next) => {
                    if self.queue_load(ctx, Resume::Next) == Loaded::No {
                        self.stop_queue(ctx, false);
                    }
                }
                _ => self.stop_queue(ctx, true),
            }
        }
        ctx.request_repaint();
    }

    /// End the queue: Esc, Stop, the end of the items, or quitting. The shortcut goes back to
    /// being free, and the clipboard is cleared if it still holds the queue's item. `finished`
    /// says whether every item was reached.
    pub(crate) fn stop_queue(&mut self, ctx: &egui::Context, finished: bool) {
        use crate::i18n::t;
        if !self.queue.active() {
            return;
        }
        self.clear_queue_clipboard();
        self.queue = QueueState::default();
        self.hotkeys.queue_active = false;
        self.apply_hotkeys();
        let said = if finished {
            t("Paste queue finished")
        } else {
            t("Paste queue ended")
        };
        crate::widgets::announce(ctx, said.to_string());
        self.toasts.info(ctx, said.to_string());
    }

    /// Clear the system clipboard if it still holds what the queue put there last (a picture
    /// or a text): never something you copied since.
    pub(crate) fn clear_queue_clipboard(&mut self) {
        if self.practising() {
            return;
        }
        let Some(put) = self.queue.put.take() else {
            return;
        };
        let Some(cb) = &mut self.clipboard.system else {
            return;
        };
        let ours = match put {
            Put::Text(h) => cb.get_text().is_ok_and(|t| hash_text(&t) == h),
            Put::Image(h) => cb
                .get_image()
                .is_ok_and(|i| hash_image(i.width, i.height, &i.bytes) == h),
        };
        if ours {
            self.clipboard.writes += 1;
            let _ = cb.clear();
            self.store.lock_or_recover().last_seen = 0;
        }
    }

    /// Every frame: the queue's keys (Esc ends it), what is due a moment after a paste, and the
    /// indicator.
    pub(crate) fn queue_frame(&mut self, ctx: &egui::Context) {
        if !self.queue.active() {
            return;
        }
        if self.practising() {
            self.queue = QueueState::default();
            return;
        }
        // Esc ends it, unless Esc has a job of its own right now (a pop-up, a dialog, a box that
        // records a shortcut).
        if self.popup.open.is_none()
            && !self.dialog_open()
            && self.dialogs.ask.is_none()
            && self.recorder.key.is_none()
            && crate::keymap::take(ctx, "queue.stop")
        {
            self.stop_queue(ctx, false);
            return;
        }
        // The sheet for a linked item's fields was closed (Esc) and nothing is being read: a
        // queue that had not started is dropped, one that had stays on the same item.
        if let Some(resume) = self.queue.waiting
            && self.dialogs.ask.is_none()
            && !self.clipboard.selection.busy()
        {
            self.queue.waiting = None;
            if resume == Resume::Start {
                self.queue = QueueState::default();
                return;
            }
        }
        if self.queue.waiting == Some(Resume::Start) {
            return;
        }
        let now = ctx.input(|i| i.time);
        if let Some((at, what)) = self.queue.later {
            if now >= at {
                self.queue.later = None;
                match what {
                    Later::Load => {
                        if self.queue_load(ctx, Resume::Preload) == Loaded::No {
                            self.stop_queue(ctx, false);
                            return;
                        }
                    }
                    Later::Finish => {
                        self.stop_queue(ctx, true);
                        return;
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let Some(q) = &self.queue.queue else {
            return;
        };
        let (place, on_last) = (q.place(), q.on_last());
        if self.queue.spoken != Some(place) {
            self.queue.spoken = Some(place);
            crate::widgets::announce(
                ctx,
                crate::i18n::tf("Paste one by one: {} of {}", &[&place.0, &place.1]),
            );
        }
        let (auto_paste, key) = {
            let s = self.store.lock_or_recover();
            (s.settings.auto_paste, s.settings.hotkey_queue.clone())
        };
        let key = if self.screenshot.is_some()
            || self
                .hotkeys
                .registered(HotTarget::Action(HotAction::QueueNext))
        {
            crate::platform::pretty_hotkey(&key)
        } else {
            String::new()
        };
        let hint = hint_text(&key, auto_paste);
        let asked = if self.screenshot.is_some() {
            // A check picture shows the pill over the window: it takes only one window.
            let mut asked = Asked::default();
            egui::Area::new(egui::Id::unique("paste-queue-indicator"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -48.0))
                .show(ctx, |ui| {
                    asked = indicator_ui(ui, place, on_last, &hint, ctx);
                });
            asked
        } else {
            self.indicator_window(ctx, place, on_last, &hint)
        };
        if asked.stop {
            self.stop_queue(ctx, false);
        } else if asked.next {
            // Next only moves on; pasting is the shortcut's job (the window you clicked is not
            // the app you paste into).
            self.queue_next(ctx, false);
        }
    }

    /// The indicator in a small window of its own, always on top and never in the task bar, so
    /// it shows while another app is in front.
    fn indicator_window(
        &mut self,
        ctx: &egui::Context,
        place: (usize, usize),
        on_last: bool,
        hint: &str,
    ) -> Asked {
        let mut builder = egui::ViewportBuilder::default()
            .with_title(crate::i18n::t("ClipCraft: paste one by one"))
            .with_inner_size(INDICATOR_SIZE)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop);
        if let Some(p) = self.queue.place {
            builder = builder.with_position(p);
        }
        let mut asked = Asked::default();
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("clipcraft-paste-queue"),
            builder,
            |ui, _class| {
                let ctx = ui.ctx().clone();
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ui, |ui| {
                        asked = indicator_ui(ui, place, on_last, hint, &ctx);
                    });
                if ctx.input(|i| i.viewport().close_requested())
                    || crate::keymap::take(&ctx, "queue.stop")
                {
                    asked.stop = true;
                }
            },
        );
        asked
    }
}

/// The indicator window's size, in points.
const INDICATOR_SIZE: egui::Vec2 = egui::vec2(460.0, 64.0);

/// Was the key of "Paste the picked items one by one" (⇧⌘O, Ctrl+Shift+O) pressed (consumed if so)?
pub fn take_queue_key(ctx: &egui::Context) -> bool {
    ctx.input_mut(queue_key_in)
}

/// `take_queue_key` for code that already holds the input.
pub fn queue_key_in(i: &mut egui::InputState) -> bool {
    crate::keymap::take_in(i, "queue.start", false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(ids: &[u64]) -> PasteQueue {
        PasteQueue::new(ids).unwrap()
    }

    #[test]
    fn a_queue_needs_two_items_and_keeps_pick_order() {
        assert!(PasteQueue::new(&[]).is_none());
        assert!(PasteQueue::new(&[7]).is_none());
        assert!(
            PasteQueue::new(&[7, 7]).is_none(),
            "the same item twice is one"
        );
        let queue = q(&[9, 3, 5, 3]);
        assert_eq!(queue.current(), Some(9));
        assert_eq!(queue.place(), (1, 3));
    }

    #[test]
    fn it_steps_through_the_items_and_stops_at_the_end() {
        let mut queue = q(&[1, 2, 3]);
        assert!(!queue.on_last());
        assert_eq!(queue.advance(), Advance::Next);
        assert_eq!((queue.current(), queue.place()), (Some(2), (2, 3)));
        assert_eq!(queue.advance(), Advance::Next);
        assert_eq!((queue.current(), queue.place()), (Some(3), (3, 3)));
        assert!(queue.on_last());
        assert_eq!(queue.advance(), Advance::Done, "it does not wrap round");
        assert_eq!(queue.current(), Some(3), "and stays where it was");
    }

    #[test]
    fn a_deleted_item_is_skipped() {
        // Gone before the current one: the current one stays.
        let mut queue = q(&[1, 2, 3, 4]);
        queue.advance();
        queue.advance();
        assert!(!queue.drop_missing(|id| id != 1));
        assert_eq!((queue.current(), queue.place()), (Some(3), (2, 3)));
        // The current one gone: the one after it takes its place.
        assert!(queue.drop_missing(|id| id != 3));
        assert_eq!((queue.current(), queue.place()), (Some(4), (2, 2)));
        // The current one is the last and gone: nothing current is left of it.
        assert!(queue.drop_missing(|id| id != 4));
        assert_eq!(queue.current(), None);
        assert_eq!(queue.place().1, 1);
    }

    #[test]
    fn every_item_gone_leaves_an_empty_queue() {
        let mut queue = q(&[1, 2]);
        assert!(queue.drop_missing(|_| false));
        assert_eq!(queue.current(), None);
        assert_eq!(queue.advance(), Advance::Done);
    }

    /// An app on the sample data with five plain texts, newest first: alpha, bravo, charlie, delta,
    /// echo (the ids in that order).
    fn app_with_texts(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
        crate::i18n::set_language(crate::i18n::Language::English);
        let app = crate::app::tests::test_app(ctx);
        let ids = {
            let mut s = app.store.lock_or_recover();
            s.clips.clear();
            s.settings.save_duplicates = false;
            for t in ["echo", "delta", "charlie", "bravo", "alpha"] {
                s.add_text(t.into());
            }
            s.clips.iter().map(|c| c.id).collect::<Vec<u64>>()
        };
        (app, ids)
    }

    /// One frame at time `t`: `act` runs inside it (so `ctx.input` has the time), then the
    /// queue's own per-frame work, with `keys` pressed.
    fn frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: f64,
        keys: &[egui::Key],
        act: impl FnOnce(&mut ShelfApp, &egui::Context),
    ) {
        let mut input = egui::RawInput {
            time: Some(t),
            ..Default::default()
        };
        for key in keys {
            input.events.push(egui::Event::Key {
                key: *key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut act = Some(act);
        let mut out = ctx.run_ui(input, |ui| {
            if let Some(act) = act.take() {
                act(app, ui.ctx());
            }
            app.queue_frame(ui.ctx());
        });
        out.textures_delta.clear();
    }

    fn on_clipboard(app: &ShelfApp) -> Option<&str> {
        app.clipboard.last_text.as_deref()
    }

    /// Four picked items: the first goes on the clipboard at once, each Next gives the following
    /// one in pick order, the queue ends after the last, and nothing becomes a History item.
    #[test]
    fn next_gives_the_picked_items_one_at_a_time_and_the_end_stops_it() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = app_with_texts(&ctx);
        let before = app.store.lock_or_recover().clips.len();
        // Pick order is not list order: charlie, alpha, delta, bravo.
        let picked = [ids[2], ids[0], ids[3], ids[1]];
        frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
            app.start_queue(ctx, &picked);
        });
        assert_eq!(on_clipboard(&app), Some("charlie"));
        assert_eq!(
            app.queue.queue.as_ref().map(PasteQueue::place),
            Some((1, 4))
        );
        assert!(app.hotkeys.queue_active, "the shortcut is on while it runs");
        let mut t = 1.0;
        for (n, want) in ["alpha", "delta", "bravo"].into_iter().enumerate() {
            t += 0.1;
            frame(&ctx, &mut app, t, &[], |app, ctx| {
                app.queue_next(ctx, false);
            });
            assert_eq!(on_clipboard(&app), Some(want));
            assert_eq!(
                app.queue.queue.as_ref().map(PasteQueue::place),
                Some((n + 2, 4))
            );
        }
        t += 0.1;
        frame(&ctx, &mut app, t, &[], |app, ctx| {
            app.queue_next(ctx, false);
        });
        assert!(!app.queue.active(), "after the last one it is over");
        assert!(!app.hotkeys.queue_active, "and the shortcut is free again");
        assert_eq!(
            app.store.lock_or_recover().clips.len(),
            before,
            "no queue item became a History item"
        );
    }

    /// With "Paste automatically" the shortcut pastes the current item, and the next one is
    /// loaded only a moment later (the paste key must land first); a second press in between
    /// does nothing; the last paste ends the queue after that moment.
    #[test]
    fn pasting_waits_for_the_key_to_land_before_loading_the_next_item() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = app_with_texts(&ctx);
        frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
            app.start_queue(ctx, &[ids[0], ids[1]]);
        });
        assert_eq!(on_clipboard(&app), Some("alpha"));
        frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
            app.queue_next(ctx, true);
        });
        assert_eq!(
            on_clipboard(&app),
            Some("alpha"),
            "alpha is what gets pasted"
        );
        let writes = app.clipboard.writes;
        frame(&ctx, &mut app, 2.2, &[], |app, ctx| {
            app.queue_next(ctx, true);
        });
        assert_eq!(
            app.clipboard.writes, writes,
            "a press while it settles waits"
        );
        frame(&ctx, &mut app, 3.2, &[], |_, _| {});
        assert_eq!(
            on_clipboard(&app),
            Some("bravo"),
            "then the next one is loaded"
        );
        assert_eq!(
            app.queue.queue.as_ref().map(PasteQueue::place),
            Some((2, 2))
        );
        frame(&ctx, &mut app, 4.0, &[], |app, ctx| {
            app.queue_next(ctx, true);
        });
        assert!(app.queue.active(), "the last paste is still landing");
        frame(&ctx, &mut app, 5.1, &[], |_, _| {});
        assert!(!app.queue.active(), "then the queue is over");
    }

    /// Esc ends it from the window; a deleted item is skipped; one item is no queue.
    #[test]
    fn esc_ends_it_a_deleted_item_is_skipped_and_one_item_is_no_queue() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = app_with_texts(&ctx);
        frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
            app.start_queue(ctx, &[ids[0]]);
        });
        assert!(!app.queue.active(), "one item is just a paste");
        assert!(
            app.toasts.current.is_some(),
            "and the toast says to pick more"
        );
        frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
            app.start_queue(ctx, &[ids[0], ids[1], ids[2]]);
        });
        assert_eq!(on_clipboard(&app), Some("alpha"));
        app.store.lock_or_recover().take_clip(ids[1]);
        frame(&ctx, &mut app, 3.0, &[], |app, ctx| {
            app.queue_next(ctx, false);
        });
        assert_eq!(on_clipboard(&app), Some("charlie"), "bravo was deleted");
        frame(&ctx, &mut app, 4.0, &[egui::Key::Escape], |_, _| {});
        assert!(!app.queue.active());
        assert!(!app.hotkeys.queue_active);
    }

    /// A picture is an item like any other: it goes on the clipboard alone.
    #[test]
    fn a_picture_goes_on_the_clipboard_alone() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = app_with_texts(&ctx);
        let pic = {
            let mut s = app.store.lock_or_recover();
            s.add_image(2, 2, vec![0; 16], 4242);
            s.clips.iter().find(|c| c.is_image()).unwrap().id
        };
        frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
            app.start_queue(ctx, &[ids[0], pic, ids[1]]);
        });
        assert_eq!(on_clipboard(&app), Some("alpha"));
        let writes = app.clipboard.writes;
        frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
            app.queue_next(ctx, false);
        });
        assert_eq!(app.clipboard.writes, writes + 1, "the picture alone");
        assert_eq!(on_clipboard(&app), Some("alpha"), "no text written with it");
        frame(&ctx, &mut app, 3.0, &[], |app, ctx| {
            app.queue_next(ctx, false);
        });
        assert_eq!(on_clipboard(&app), Some("bravo"));
    }

    #[test]
    fn the_hint_says_what_the_shortcut_does() {
        assert!(hint_text("", true).contains("Next"));
        assert!(hint_text("⌥⌘J", true).contains("⌥⌘J"));
        assert!(hint_text("⌥⌘J", true).contains("moves on"));
        assert!(hint_text("⌥⌘J", false).starts_with("Paste it"));
    }

    /// #366: the key that starts pasting one by one is the keymap's.
    #[test]
    fn a_remapped_queue_key_starts_it_and_the_old_one_does_not() {
        use crate::keymap::tests::{chord_press, frame, press, remap};
        let read = |text: &str| {
            let (key, mods) = chord_press(text);
            frame(vec![press(key, mods)], take_queue_key)
        };
        assert!(read("Mod+Shift+O"));
        assert!(!read("Mod+Alt+Shift+O"), "Alt added is another key");
        let _moved = remap(&[("queue.start", "Mod+Alt+J")]);
        assert!(!read("Mod+Shift+O"));
        assert!(read("Mod+Alt+J"));
    }
}
