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
mod tests {
    use super::*;
    use crate::sync::LockExt;

    fn field(a: usize, b: usize) -> Field {
        Field {
            id: egui::Id::unique("f"),
            range: CCursorRange::two(CCursor::new(a), CCursor::new(b)),
        }
    }

    #[test]
    fn the_target_is_the_own_field_only_from_the_front_window() {
        let f = field(2, 2);
        // The window in front with a field focused: into the field.
        assert_eq!(
            choose_target(true, Some(f.clone())),
            Target::OwnField(f.clone())
        );
        // No field focused, or another app in front (a stale focus): the previous app.
        assert_eq!(choose_target(true, None), Target::PreviousApp);
        assert_eq!(choose_target(false, Some(f)), Target::PreviousApp);
        assert_eq!(choose_target(false, None), Target::PreviousApp);
    }

    #[test]
    fn only_plain_text_goes_into_a_field() {
        let text = |t: &str| Placed::Text(t.into());
        assert_eq!(
            landing(Some(&text("hi")), false),
            Landing::Insert("hi".into())
        );
        // Pictures, files, secrets and hidden items copy only; so does nothing known.
        for p in [
            Some(Placed::Picture),
            Some(Placed::Files),
            Some(Placed::Concealed),
            Some(text("")),
            None,
        ] {
            assert_eq!(landing(p.as_ref(), false), Landing::Copy(CopyOnly::NotText));
        }
        // A set that is not all text copies only, whatever was placed.
        assert_eq!(
            landing(Some(&text("hi")), true),
            Landing::Copy(CopyOnly::Declined)
        );
    }

    #[test]
    fn the_cursor_ends_after_the_text_in_characters() {
        // A selection from 3 to 1 (dragged backwards) is replaced from 1.
        let r = CCursorRange::two(CCursor::new(3), CCursor::new(1));
        assert_eq!(cursor_after(&r, "héllo→✓"), 1 + 7);
        assert_eq!(cursor_after(&CCursorRange::one(CCursor::new(4)), "ab"), 6);
        // `{cursor}` steps back, never before where the text started.
        assert_eq!(cursor_back(8, 3, 1), 5);
        assert_eq!(cursor_back(8, 99, 1), 1);
    }

    #[test]
    fn the_window_is_restored_by_size_or_by_waiting() {
        let want = Some(egui::vec2(900.0, 600.0));
        assert!(window_restored(Some(egui::vec2(902.0, 598.0)), want, 0));
        assert!(!window_restored(Some(egui::vec2(380.0, 480.0)), want, 3));
        // It never waits forever for a window the system did not resize.
        assert!(window_restored(
            Some(egui::vec2(380.0, 480.0)),
            want,
            RESTORE_FRAMES
        ));
        // No size to compare (no window): one frame is enough.
        assert!(!window_restored(None, None, 0));
        assert!(window_restored(None, None, 1));
    }

    /// One frame with a single-line field `text`, the pending paste stepped before it is drawn.
    fn run(
        id: egui::Id,
        ctx: &egui::Context,
        text: &mut String,
        pending: &mut Option<Pending>,
        editable: bool,
        time: f64,
    ) -> Option<Step> {
        let mut input = crate::theme::a11y_check::input(vec![]);
        input.time = Some(time);
        let mut out = None;
        let mut frame = ctx.run_ui(input, |ui| {
            if let Some(mut p) = pending.take() {
                let s = step(&mut p, ui.ctx(), None);
                if s == Step::Wait {
                    *pending = Some(p);
                }
                out = Some(s);
            }
            ui.add_enabled_ui(true, |ui| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .interactive(editable),
                );
            });
        });
        frame.textures_delta.clear();
        out
    }

    /// The field takes the text at the cursor, replacing a selection, with multi-byte text, and
    /// a field that refuses it (not interactive) is told apart from one that took it.
    #[test]
    fn the_text_goes_in_at_the_cursor_and_a_refusing_field_is_noticed() {
        let ctx = egui::Context::default();
        let mut text = "añb→cd".to_string();
        let mut pending = None;
        // A first frame so the field exists, focused with a selection of "b→".
        let id = egui::Id::unique("f");
        ctx.memory_mut(|m| m.request_focus(id));
        run(id, &ctx, &mut text, &mut pending, true, 0.0);
        let sel = Field {
            id,
            range: CCursorRange::two(CCursor::new(2), CCursor::new(4)),
        };
        pending = Some(Pending::new(sel.clone(), Some(("é✓".into(), 0)), None));
        let mut steps = Vec::new();
        for n in 1..6 {
            if let Some(s) = run(id, &ctx, &mut text, &mut pending, true, f64::from(n)) {
                steps.push(s);
            }
        }
        assert_eq!(steps.last(), Some(&Step::Done), "{steps:?}");
        assert_eq!(text, "añé✓cd");

        // The same into a field that does not take input: refused, text unchanged.
        let mut text = "añb→cd".to_string();
        pending = Some(Pending::new(sel, Some(("é✓".into(), 0)), None));
        let mut steps = Vec::new();
        for n in 10..16 {
            if let Some(s) = run(id, &ctx, &mut text, &mut pending, false, f64::from(n)) {
                steps.push(s);
            }
        }
        assert_eq!(steps.last(), Some(&Step::Refused), "{steps:?}");
        assert_eq!(text, "añb→cd");
    }

    /// The window as the app draws it: `own_paste_step` runs before the screens, as in `logic`.
    fn frame(ctx: &egui::Context, app: &mut ShelfApp, events: Vec<egui::Event>) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1100.0, 680.0),
            )),
            events,
            ..Default::default()
        };
        if let Some(v) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            v.focused = Some(true);
        }
        let mut host = eframe::Frame::_new_kittest();
        let mut out = ctx.run_ui(input, |ui| {
            app.own_paste_step(ui.ctx());
            eframe::App::ui(app, ui, &mut host);
        });
        out.textures_delta.clear();
    }

    /// History with "zz" typed in its search box, the window in front.
    fn typing_in_search() -> (egui::Context, ShelfApp) {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::test_app(&ctx);
        for _ in 0..2 {
            frame(&ctx, &mut app, vec![]);
        }
        frame(&ctx, &mut app, vec![egui::Event::Text("zz".into())]);
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.history.search, "zz");
        (ctx, app)
    }

    fn first_clip(app: &ShelfApp, want: impl Fn(&crate::store::Clip) -> bool) -> u64 {
        let s = app.store.lock_or_recover();
        s.clips
            .iter()
            .find(|c| want(c))
            .map(|c| c.id)
            .expect("the sample data has one")
    }

    fn toast(app: &ShelfApp) -> String {
        app.toasts
            .current
            .as_ref()
            .map(|t| t.msg.clone())
            .unwrap_or_default()
    }

    /// #382: the pop-up opened with a field of the window focused puts a text item into that
    /// field at its cursor, without hiding the window or pressing a key in another app.
    #[test]
    fn a_text_pick_goes_into_the_field_the_pop_up_came_from() {
        let (ctx, mut app) = typing_in_search();
        let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
        let text = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.text().map(str::to_string))
            .unwrap_or_default();
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        assert!(app.own_field_active(), "the search box was the target");
        frame(&ctx, &mut app, vec![]);
        app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
        // The pop-up is gone and the window was not hidden: the field is waiting for its text.
        assert!(app.popup.open.is_none());
        assert!(app.popup.own_pending.is_some());
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.history.search, format!("zz{text}"));
        assert!(app.popup.own_pending.is_none());
        assert_eq!(toast(&app), "Pasted");
        assert!(ctx.text_edit_focused(), "the field has the focus again");
    }

    /// #382: a picture only copies, with a notice, and the field is left as it was.
    #[test]
    fn a_picture_pick_only_copies_and_says_so() {
        let (ctx, mut app) = typing_in_search();
        let id = first_clip(&app, crate::store::Clip::is_image);
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        frame(&ctx, &mut app, vec![]);
        app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
        assert_eq!(toast(&app), NOT_TEXT);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.history.search, "zz");
        assert!(app.popup.own_pending.is_none());
        assert_eq!(app.clipboard.placed, Some(Placed::Picture));
    }

    /// #382: with no field of the window focused, the pick goes to the previous app as before.
    #[test]
    fn without_a_focused_field_the_previous_app_is_the_target() {
        let (ctx, mut app) = typing_in_search();
        ctx.memory_mut(|m| m.surrender_focus(crate::history_ui::history_search_id()));
        frame(&ctx, &mut app, vec![]);
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        assert!(!app.own_field_active());
        let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
        app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
        assert!(app.popup.own_pending.is_none() && app.popup.own_insert.is_none());
        assert_eq!(app.history.search, "zz");
    }

    /// #382: Esc in that pop-up goes back to the field and pastes nothing.
    #[test]
    fn closing_the_pop_up_gives_the_field_its_focus_back() {
        let (ctx, mut app) = typing_in_search();
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        frame(&ctx, &mut app, vec![]);
        app.restore_full_layout(&ctx);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.history.search, "zz");
        assert!(ctx.memory(|m| m.has_focus(crate::history_ui::history_search_id())));
    }

    /// #382: "Paste together" and "Paste one by one" agree: text and a picture in one set is only
    /// copied, with the notice, in both; all text goes in together in both.
    #[test]
    fn paste_together_and_one_by_one_do_the_same_for_a_mixed_set() {
        use crate::app::How;
        let texts = |app: &ShelfApp| -> Vec<u64> {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .filter(|c| c.sensitive.is_none() && c.secret_id().is_none())
                .filter(|c| c.text().is_some())
                .map(|c| c.id)
                .take(2)
                .collect()
        };
        for together in [true, false] {
            let run = |app: &mut ShelfApp, ctx: &egui::Context, ids: &[u64]| {
                if together {
                    app.use_clips_joined(ctx, ids, How::Paste);
                } else {
                    app.queue_into_field(ctx, ids);
                }
            };
            // Mixed: nothing goes in, and the notice says why.
            let (ctx, mut app) = typing_in_search();
            let ids = texts(&app);
            let pic = first_clip(&app, crate::store::Clip::is_image);
            app.open_popup(&ctx, crate::popup::PopupTab::History);
            run(&mut app, &ctx, &[ids[0], pic]);
            assert!(
                app.popup
                    .own_pending
                    .as_ref()
                    .is_some_and(|p| p.insert.is_none()),
                "together={together}: nothing is inserted"
            );
            assert_eq!(toast(&app), NOT_TEXT, "together={together}");
            assert!(!app.popup.own_declined, "taken");
            // All text: inserted, and the notice is not shown.
            let (ctx, mut app) = typing_in_search();
            app.open_popup(&ctx, crate::popup::PopupTab::History);
            run(&mut app, &ctx, &ids);
            assert!(
                app.popup
                    .own_pending
                    .as_ref()
                    .is_some_and(|p| p.insert.is_some()),
                "together={together}: the text goes in"
            );
        }
    }

    /// #382: something else asking to hide the window while the pop-up is open (a close request
    /// in "keep running when closed", a hotkey) dismisses the pop-up and forgets the field,
    /// instead of being ignored; a pick into the field still never hides the window.
    #[test]
    fn a_hide_request_while_the_pop_up_is_open_dismisses_it_and_forgets_the_field() {
        let (ctx, mut app) = typing_in_search();
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        assert!(app.own_field_active());
        app.hide_window(&ctx);
        assert!(!app.own_field_active(), "the field is forgotten");
        assert!(app.popup.own.is_none() && app.popup.own_insert.is_none());
        // Closing the pop-up now hands nothing back to the field.
        app.restore_full_layout(&ctx);
        assert!(app.popup.own_pending.is_none());
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.history.search, "zz");

        // A pick into the field is not a hide request: the field still gets the text.
        let (ctx, mut app) = typing_in_search();
        let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        frame(&ctx, &mut app, vec![]);
        app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
        assert!(
            app.popup
                .own_pending
                .as_ref()
                .is_some_and(|p| p.insert.is_some())
        );
    }

    /// #382 and the queue: "Paste next" while the pop-up from a field is open closes the pop-up
    /// and forgets the field, so closing it later (Esc) inserts nothing into the field.
    #[test]
    fn paste_next_closes_the_own_field_pop_up_and_nothing_is_inserted_later() {
        let (ctx, mut app) = typing_in_search();
        let ids: Vec<u64> = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .filter(|c| c.sensitive.is_none() && c.secret_id().is_none() && c.text().is_some())
            .map(|c| c.id)
            .take(2)
            .collect();
        app.start_queue(&ctx, &ids);
        assert!(app.queue.active());
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        assert!(app.own_field_active());
        app.queue_next(&ctx, true);
        assert!(!app.own_field_active());
        assert!(app.popup.own_insert.is_none() && app.popup.own_pending.is_none());
        app.restore_full_layout(&ctx);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.history.search, "zz", "nothing went into the field");
    }

    /// #382: a secret's text is not kept in what ClipCraft remembers it put on the clipboard.
    #[test]
    fn a_concealed_copy_keeps_no_text() {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::test_app(&ctx);
        assert!(app.set_clipboard_text("top-secret-value", true));
        assert_eq!(app.clipboard.placed, Some(Placed::Concealed));
        assert!(app.set_clipboard_text("plain", false));
        assert_eq!(app.clipboard.placed, Some(Placed::Text("plain".into())));
    }

    /// #382: "Paste one by one" from there goes in together when all are text, and only copies
    /// (with the notice) when one is not.
    #[test]
    fn paste_one_by_one_joins_text_and_copies_the_rest() {
        let (ctx, mut app) = typing_in_search();
        let texts: Vec<(u64, String)> = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .filter(|c| c.sensitive.is_none() && c.secret_id().is_none())
            .filter_map(|c| c.text().map(|t| (c.id, t.to_string())))
            .take(2)
            .collect();
        let ids: Vec<u64> = texts.iter().map(|(id, _)| *id).collect();
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        app.queue_into_field(&ctx, &ids);
        let joined = app
            .popup
            .own_pending
            .as_ref()
            .and_then(|p| p.insert.clone());
        let joined = joined.map(|(t, _)| t).unwrap_or_default();
        let at = |t: &str| joined.find(t);
        assert!(at(&texts[0].1) < at(&texts[1].1) && at(&texts[0].1).is_some());
        assert!(
            !app.queue.active(),
            "no queue: there is no other app to step through"
        );

        let (ctx, mut app) = typing_in_search();
        let pic = first_clip(&app, crate::store::Clip::is_image);
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        app.queue_into_field(&ctx, &[ids[0], pic]);
        assert!(
            app.popup
                .own_pending
                .as_ref()
                .is_some_and(|p| p.insert.is_none())
        );
        assert_eq!(toast(&app), NOT_TEXT);
    }
}
