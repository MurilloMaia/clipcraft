//! The pop-up opened from ClipCraft's own window (#382).
//!
//! The pop-up is the full window turned small, so when a text field of ClipCraft had the focus
//! as it opened, picking an item puts the text into that field instead of hiding the window and
//! pressing the paste key in the app that was in front before. This module holds what is
//! remembered when the pop-up opens (the field and its cursor), what a pick may put into a field,
//! and the small state machine that writes it once the full window is back.
//!
//! How the text gets in: egui keeps a field's text in the app's own `String`, which cannot be
//! reached by id. So the text goes in the way the system's own paste does, as an
//! [`egui::Event::Paste`] for the field that has the focus, which replaces a selection and moves
//! the cursor after the text. That works for every `TextEdit` without a wrapper. The field says
//! nothing about a refusal (read-only, gone, full), so the result is checked by where its cursor
//! ends up; when it is not there, the text was copied only and a notice says so.

use crate::app::ShelfApp;
use crate::sync::LockExt;
use eframe::egui::{self, text::CCursor, text::CCursorRange};

/// The notice when a pick is only copied because it is not plain text.
const NOT_TEXT: &str =
    "Copied. Pictures, files, secrets and hidden items can't go into a text field.";

/// The text field that had the focus when the pop-up opened, and its cursor then.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Field {
    pub(crate) id: egui::Id,
    pub(crate) range: CCursorRange,
}

/// Where a pick from the pop-up goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// Into this field of ClipCraft, which the pop-up came from.
    OwnField(Field),
    /// Into the app that was in front before ClipCraft (the paste key), as always.
    PreviousApp,
}

/// The target for a pop-up that opens now: the field, only when ClipCraft's own window is the
/// one in front and a text field of it has the focus. Anything else (another app in front, the
/// window hidden, no field focused) pastes into the previous app, as before.
pub(crate) fn choose_target(window_focused: bool, field: Option<Field>) -> Target {
    match field {
        Some(f) if window_focused => Target::OwnField(f),
        _ => Target::PreviousApp,
    }
}

/// The focused text field of this window and its cursor, if the focus is in one.
pub(crate) fn focused_field(ctx: &egui::Context) -> Option<Field> {
    let id = ctx.memory(egui::Memory::focused)?;
    // Only a `TextEdit` leaves its state under its id.
    let state = egui::TextEdit::load_state(ctx, id)?;
    // A field never clicked into has no cursor yet: it is at the start.
    let range = state
        .cursor
        .char_range()
        .unwrap_or_else(|| CCursorRange::one(CCursor::new(0)));
    Some(Field { id, range })
}

/// What ClipCraft last put on the clipboard, as far as a field cares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Placed {
    /// Plain text.
    Text(String),
    /// A secret or a hidden item, put on the clipboard marked as private. Its text is not kept
    /// here: a field never takes it, so there is nothing to remember.
    Concealed,
    Picture,
    Files,
}

/// Why a pick only copies instead of going into the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyOnly {
    /// A picture, files, a secret, a hidden item, or items that can't be joined as text.
    NotText,
    /// The caller asked for no paste (some picks of a set are not text).
    Declined,
}

/// What a pick does with its text when the target is a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Landing {
    Insert(String),
    Copy(CopyOnly),
}

/// The landing of `placed`: text goes in, anything else copies only. `declined` for a set of
/// picks that are not all text.
pub(crate) fn landing(placed: Option<&Placed>, declined: bool) -> Landing {
    match placed {
        _ if declined => Landing::Copy(CopyOnly::Declined),
        Some(Placed::Text(text)) if !text.is_empty() => Landing::Insert(text.clone()),
        _ => Landing::Copy(CopyOnly::NotText),
    }
}

/// Where the cursor of a field ends up after `text` replaced the selection that starts at
/// `range`'s lower end: after the text. In characters, as egui counts.
pub(crate) fn cursor_after(range: &CCursorRange, text: &str) -> usize {
    sorted(range).0 + text.chars().count()
}

/// The ends of a cursor range, lower first, in characters.
fn sorted(range: &CCursorRange) -> (usize, usize) {
    let r = range.as_sorted_char_range();
    (r.start.into(), r.end.into())
}

/// The cursor `back` characters before the end of the inserted text (a snippet's `{cursor}`).
pub(crate) fn cursor_back(after: usize, back: usize, start: usize) -> usize {
    after.saturating_sub(back).max(start)
}

/// How many frames to wait for the window to take its full size back before writing anyway.
const RESTORE_FRAMES: u8 = 20;

/// Is the window back at its full size? `None` for a size not known (a run without a window).
pub(crate) fn window_restored(
    now: Option<egui::Vec2>,
    want: Option<egui::Vec2>,
    waited: u8,
) -> bool {
    match (now, want) {
        (Some(n), Some(w)) => (n - w).abs().max_elem() <= 6.0 || waited >= RESTORE_FRAMES,
        _ => waited >= 1,
    }
}

/// What is left to do for the field once the window is back.
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    field: Field,
    /// The text to put in, and how many characters before its end the cursor goes (`{cursor}`).
    insert: Option<(String, usize)>,
    /// The snippet had `{selection}`, which is empty here: the notice says so.
    selection_note: bool,
    stage: Stage,
    /// The full window's content size to wait for.
    want: Option<egui::Vec2>,
}

#[derive(Clone, Debug)]
enum Stage {
    /// Waiting for the window to take its size back (frames waited).
    Waiting(u8),
    /// The paste went in this frame; the cursor should be here next frame (char index).
    Sent(usize),
}

impl Pending {
    pub(crate) fn new(
        field: Field,
        insert: Option<(String, usize)>,
        want: Option<egui::Vec2>,
    ) -> Self {
        Self {
            field,
            insert,
            selection_note: false,
            stage: Stage::Waiting(0),
            want,
        }
    }
}

/// The outcome of one frame of a [`Pending`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Wait,
    /// The text went in.
    Done,
    /// The field did not take it.
    Refused,
    /// Only the focus was given back.
    Focused,
}

impl ShelfApp {
    /// Is a pick from the open pop-up going into a field of ClipCraft?
    pub(crate) fn own_field_active(&self) -> bool {
        self.popup.open.is_some() && self.popup.own.is_some()
    }

    /// Remember the target as the pop-up opens from the window (not when it is already open).
    pub(crate) fn remember_own_field(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused == Some(true));
        self.popup.own = match choose_target(focused, focused_field(ctx)) {
            Target::OwnField(f) => Some(f),
            Target::PreviousApp => None,
        };
        self.popup.own_pending = None;
    }

    /// The pop-up is going away: a field it came from gets its focus (and the pick's text) back
    /// once the window is full again. `insert` is what a pick left for it.
    pub(crate) fn hand_back_to_field(&mut self, ctx: &egui::Context) {
        let field = self.popup.own.take();
        let insert = self.popup.own_insert.take();
        let Some(field) = field else {
            return;
        };
        let want = self
            .popup
            .saved_geom
            .map(|r| r.size().max(crate::popup::FULL_MIN));
        let mut pending = Pending::new(field, insert, want);
        pending.selection_note = std::mem::take(&mut self.popup.own_selection_note);
        self.popup.own_pending = Some(pending);
        ctx.request_repaint();
    }

    /// The pop-up closes without going to a field (the person clicked into another app).
    pub(crate) fn forget_own_field(&mut self) {
        self.popup.own = None;
        self.popup.own_insert = None;
        self.popup.own_selection_note = false;
    }

    /// "Paste one by one" from a pop-up that came from a field: the picked items go in together,
    /// joined as "Paste together" joins them, when all are plain text; otherwise they are only
    /// copied and a notice says why (the same for both, #382).
    pub(crate) fn queue_into_field(&mut self, ctx: &egui::Context, ids: &[u64]) {
        // The same path as "Paste together": `use_clips_joined_filled` marks a set that is not
        // all plain text as declined, so it only copies, with the notice.
        self.use_clips_joined(ctx, ids, crate::app::How::Paste);
    }

    /// Are all of `ids` plain text that may go into a field? A picture, copied files, a secret
    /// and a hidden item may not, and neither may an id that is not an item.
    pub(crate) fn all_plain_text(&self, ids: &[u64]) -> bool {
        let s = self.store.lock_or_recover();
        ids.iter().all(|id| {
            s.clips.iter().any(|c| {
                c.id == *id
                    && c.sensitive.is_none()
                    && c.secret_id().is_none()
                    && c.text().is_some()
            })
        })
    }

    /// Leave a pick's text for the field. Called by `after_use` once the clipboard holds it.
    /// Returns false when it only copies (a notice says why).
    pub(crate) fn queue_own_insert(&mut self, ctx: &egui::Context, back: usize) -> bool {
        match landing(
            self.clipboard.placed.as_ref(),
            std::mem::take(&mut self.popup.own_declined),
        ) {
            Landing::Insert(text) => {
                self.popup.own_insert = Some((text, back));
                true
            }
            Landing::Copy(_) => {
                self.toasts.info(ctx, crate::i18n::t(NOT_TEXT));
                false
            }
        }
    }

    /// One frame of putting the pick's text into the field it came from. Before the screens are
    /// drawn, so the field sees the focus and the paste in the same frame.
    pub(crate) fn own_paste_step(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.popup.own_pending.take() else {
            return;
        };
        let size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        match step(&mut p, ctx, size) {
            // Still waiting for the window, or the paste is checked in the next frame.
            Step::Wait => {
                self.popup.own_pending = Some(p);
                ctx.request_repaint();
            }
            Step::Done if p.selection_note => self.toasts.info(
                ctx,
                crate::i18n::t(
                    "Pasted. {selection} is empty here: ClipCraft doesn't read a selection from its own fields.",
                ),
            ),
            Step::Done => self.toasts.success(ctx, crate::i18n::t("Pasted")),
            Step::Refused => self.toasts.info(
                ctx,
                crate::i18n::t("Copied. That field didn't take the text."),
            ),
            Step::Focused => {}
        }
    }
}

/// Run one frame of `p`. `size` is the window's content size now.
fn step(p: &mut Pending, ctx: &egui::Context, size: Option<egui::Vec2>) -> Step {
    match p.stage {
        Stage::Waiting(waited) => {
            if !window_restored(size, p.want, waited) {
                p.stage = Stage::Waiting(waited + 1);
                return Step::Wait;
            }
            // Back in the field, where the cursor was.
            ctx.memory_mut(|m| m.request_focus(p.field.id));
            let mut state = egui::TextEdit::load_state(ctx, p.field.id).unwrap_or_default();
            state.cursor.set_char_range(Some(p.field.range));
            state.store(ctx, p.field.id);
            let Some((text, _)) = &p.insert else {
                return Step::Focused;
            };
            let expected = cursor_after(&p.field.range, text);
            let text = text.clone();
            ctx.input_mut(|i| i.events.push(egui::Event::Paste(text)));
            p.stage = Stage::Sent(expected);
            Step::Wait
        }
        Stage::Sent(expected) => {
            let at = egui::TextEdit::load_state(ctx, p.field.id)
                .and_then(|s| s.cursor.char_range())
                .map(|r| sorted(&r));
            let took = at == Some((expected, expected));
            if !took {
                return Step::Refused;
            }
            if let Some((_, back)) = &p.insert
                && *back > 0
                && let Some(mut state) = egui::TextEdit::load_state(ctx, p.field.id)
            {
                let to = cursor_back(expected, *back, sorted(&p.field.range).0);
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(to))));
                state.store(ctx, p.field.id);
            }
            Step::Done
        }
    }
}

#[cfg(test)]
mod tests;
