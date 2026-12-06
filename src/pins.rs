//! Pins you can name, edit and order (#228).
//!
//! A pinned text item can have a Title (the item's `name`, as a picture has its Name), shown in
//! the row, in the pop-up and in the tray menu, and searched. Pins keep the order the person gave
//! them (`Clip::pin_order`, saved with the item in history.db); pins nobody ordered keep the order
//! of Settings → "Sort history by". "Edit text…" changes a text item's text, with one Undo; the
//! new text passes the same rules as copied text again. Plain functions on the store, so the
//! rules are tested without drawing anything.

use crate::app::ShelfApp;
use crate::reorder::{MoveTo, move_block};
use crate::store::{Clip, ClipData, SensitiveAction, Store, hash_text, now_secs};
use crate::sync::LockExt;
use eframe::egui;

impl Clip {
    /// The title the person gave a pinned text item (None: no title, not pinned, not text). A
    /// title is kept when the item is unpinned, and shows again when it is pinned again.
    pub fn pin_title(&self) -> Option<&str> {
        if !self.pinned || self.text().is_none() {
            return None;
        }
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
    }

    /// Pin or unpin. A pin made now has no place yet (it goes after the ones put in order by
    /// hand), and an unpinned item forgets its place. Returns whether it changed.
    pub fn set_pinned(&mut self, on: bool) -> bool {
        if self.pinned == on {
            return false;
        }
        self.pinned = on;
        self.pin_order = 0;
        if on {
            self.expires_at = None; // pinned items stay
        }
        true
    }

    /// What names a pinned item in a toast or a drag: its title, or the start of its text.
    pub fn pin_label(&self) -> String {
        if let Some(t) = self.pin_title() {
            return t.to_string();
        }
        match &self.data {
            ClipData::Text(t) if self.sensitive.is_none() => t
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(40)
                .collect(),
            _ => self.display_name().unwrap_or_default(),
        }
    }
}

/// The places the pins had before a move, for Undo.
#[derive(Clone, Debug)]
pub struct MovedPins {
    before: Vec<(u64, u32)>,
    /// The first pin that moved (its title or the start of its text), and how many moved.
    pub title: String,
    pub count: usize,
    first: u64,
}

impl MovedPins {
    /// The first pin that moved (to select again after an Undo).
    pub fn first_id(&self) -> u64 {
        self.first
    }
}

/// A text item as it was before "Edit text…", for Undo.
#[derive(Clone, Debug)]
pub struct EditedClip {
    before: Clip,
    /// The new text looked like a password or a key: the item is now temporary.
    pub made_temporary: bool,
}

impl EditedClip {
    pub fn id(&self) -> u64 {
        self.before.id
    }
}

/// Why a text was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// The item is a picture or a saved secret: only text can be edited.
    NotText,
    /// Nothing but blanks: an item can't be empty (delete it instead).
    Empty,
    /// The new text is the value of a saved secret: it would sit in the history as plain text.
    SavedSecret,
    /// The new text looks like a password or a key and Settings → Privacy says never to keep
    /// those.
    NotKept,
}

impl Store {
    /// The ids of the pinned items in the order they are shown: put in order by hand first,
    /// then the others in the order of "Sort history by".
    pub fn pin_ids(&self) -> Vec<u64> {
        self.ordered()
            .into_iter()
            .filter(|c| c.pinned)
            .map(|c| c.id)
            .collect()
    }

    /// Move the pins `ids` (as one block, in their order) up, down, to the top or bottom, or
    /// to a place a drag chose (#228). Every pin gets its place then, so the order is kept as
    /// shown. `None` when nothing changed.
    pub fn move_pins(&mut self, ids: &[u64], to: MoveTo) -> Option<MovedPins> {
        let mut order = self.pin_ids();
        let before: Vec<(u64, u32)> = self
            .clips
            .iter()
            .filter(|c| c.pinned)
            .map(|c| (c.id, c.pin_order))
            .collect();
        let moving: Vec<u64> = order
            .iter()
            .copied()
            .filter(|id| ids.contains(id))
            .collect();
        let first = *moving.first()?;
        if !move_block(&mut order, ids, to) {
            return None;
        }
        for (n, id) in order.iter().enumerate() {
            if let Some(c) = self.clips.iter_mut().find(|c| c.id == *id) {
                c.pin_order = n as u32 + 1;
            }
        }
        let title = self
            .clips
            .iter()
            .find(|c| c.id == first)
            .map(Clip::pin_label)
            .unwrap_or_default();
        self.touch();
        Some(MovedPins {
            before,
            title,
            count: moving.len(),
            first,
        })
    }

    /// Put the pins' places back as they were before `m`. A pin unpinned since is left alone; a
    /// pin made since has no place and goes after the others.
    pub fn undo_move_pins(&mut self, m: MovedPins) -> bool {
        for (id, place) in m.before {
            if let Some(c) = self.clips.iter_mut().find(|c| c.id == id)
                && c.pinned
            {
                c.pin_order = place;
            }
        }
        self.touch();
        true
    }

    /// Replace a text item's text (#228). The new text passes the rules copied text passes: the
    /// value of a saved secret is refused, and text that looks like a password or a key makes
    /// the item temporary (or is refused, when Settings says never to keep those); an item that
    /// was temporary stays so. `Ok(None)`: the text is the same. The old text must not stay in
    /// history.db's log, so it is cleaned.
    pub fn edit_clip_text(
        &mut self,
        id: u64,
        new_text: &str,
    ) -> Result<Option<EditedClip>, EditError> {
        let Some(pos) = self.clips.iter().position(|c| c.id == id) else {
            return Err(EditError::NotText);
        };
        let Some(old) = self.clips[pos].text() else {
            return Err(EditError::NotText);
        };
        if new_text.trim().is_empty() {
            return Err(EditError::Empty);
        }
        if old == new_text {
            return Ok(None);
        }
        if self.recognize_secret(new_text).is_some() {
            return Err(EditError::SavedSecret);
        }
        let found = if self.settings.detect_sensitive {
            crate::store::detect_sensitive(new_text)
        } else {
            None
        };
        let was_private = self.clips[pos].sensitive.is_some();
        if found.is_some()
            && !was_private
            && self.settings.sensitive_action == SensitiveAction::Ignore
        {
            return Err(EditError::NotKept);
        }
        let ttl = self.settings.sensitive_ttl_secs as u64;
        let expire = self.settings.sensitive_action == SensitiveAction::Expire;
        let before = self.clips[pos].clone();
        let c = &mut self.clips[pos];
        c.data = ClipData::Text(new_text.to_string());
        c.hash = hash_text(new_text);
        let made_temporary = found.is_some() && !was_private;
        if made_temporary {
            c.sensitive = found;
            c.lang = None;
            // A pinned item stays; the others go after the time Settings gives.
            c.expires_at = (expire && !c.pinned).then(|| now_secs() + ttl);
        }
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
        Ok(Some(EditedClip {
            before,
            made_temporary,
        }))
    }

    /// Put an edited item back as it was. False when it is gone, or is no longer a text.
    pub fn undo_edit(&mut self, e: EditedClip) -> bool {
        let Some(c) = self.clips.iter_mut().find(|c| c.id == e.before.id) else {
            return false;
        };
        if c.text().is_none() {
            return false;
        }
        *c = e.before;
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
        true
    }
}

// ------------------------------------------------------------------ the screens

/// The "Edit text…" sheet: the item and the text as it is being edited.
pub(crate) struct EditSheet {
    pub id: u64,
    pub text: String,
    /// Why the last Save was refused.
    pub error: Option<String>,
    /// Put the focus in the text on the first frame.
    pub focus: bool,
}

/// Why reordering is off, said where the moves are.
pub const REORDER_REASON: &str = "Clear the search and show All or Pinned to reorder pins";

impl ShelfApp {
    /// Pins can be put in order while the list shows all of them in their own order: no search,
    /// and the All or Pinned filter. In another view the order shown is not the saved one.
    pub(crate) fn can_reorder_pins(&self) -> bool {
        self.history.search.trim().is_empty()
            && matches!(
                self.history.filter,
                crate::history_ui::Filter::All | crate::history_ui::Filter::Pinned
            )
    }

    /// The pins among `ids` (the item, or the picked ones), in the order they are shown.
    pub(crate) fn pins_among(&self, ids: &[u64]) -> Vec<u64> {
        self.store
            .lock_or_recover()
            .pin_ids()
            .into_iter()
            .filter(|id| ids.contains(id))
            .collect()
    }

    /// Move pins (a drag, ⌥↑ ⌥↓, or the right-click menu), with one Undo for the move (#228).
    /// Says "Moved to position 3 of 12" to a screen reader. Returns whether anything moved.
    pub(crate) fn reorder_pins(&mut self, ctx: &egui::Context, ids: &[u64], to: MoveTo) -> bool {
        let (moved, place) = {
            let mut s = self.store.lock_or_recover();
            let moved = s.move_pins(ids, to);
            let order = s.pin_ids();
            let place = order
                .iter()
                .position(|x| ids.contains(x))
                .map(|at| (at + 1, order.len()));
            (moved, place)
        };
        let Some(m) = moved else {
            return false;
        };
        self.offer_undo(ctx, crate::undo::Deleted::MovedPins(m));
        if let Some((at, of)) = place {
            crate::widgets::announce(
                ctx,
                crate::i18n::tf("Moved to position {} of {}", &[&at, &of]),
            );
        }
        true
    }

    /// ⌥↑ ⌥↓ (and the menu): move the selected pin, or the picked ones, one place. Says why
    /// when it can't be done.
    pub(crate) fn move_pins_by_key(&mut self, ctx: &egui::Context, ids: &[u64], to: MoveTo) {
        let t = crate::i18n::t;
        if !self.can_reorder_pins() {
            self.toasts.info(ctx, t(REORDER_REASON).to_string());
            return;
        }
        let pins = self.pins_among(ids);
        if pins.is_empty() {
            self.toasts.info(
                ctx,
                t("Only pinned items can be moved. Pin it first.").to_string(),
            );
            return;
        }
        if self.reorder_pins(ctx, &pins, to) {
            self.shell.scroll_to_sel = true;
        }
    }

    /// A press on a pinned row that moves, or is held, lifts the row (or the picked pins as a
    /// block): `reorder::DragState` does the pointer, the lifted row, the drop line and the
    /// scrolling, as for snippets. Returns where a released drag asks the pins to go. Run once
    /// per frame, inside the list's scroll area, after the rows (#228).
    pub(crate) fn pin_drag_step(
        &mut self,
        ui: &mut egui::Ui,
        pin_ids: &[u64],
    ) -> Option<(Vec<u64>, MoveTo)> {
        use crate::reorder::{DragView, Dropped};
        let rows = std::mem::take(&mut self.history.row_rects);
        let moving: Vec<u64> = self
            .history
            .dnd
            .drag
            .as_ref()
            .map(|d| d.ids.clone())
            .unwrap_or_default();
        // The rows above the first one drawn that stay: a long list draws only what is in view.
        let skipped_above = rows
            .first()
            .and_then(|(id, _)| pin_ids.iter().position(|p| p == id))
            .map_or(0, |at| {
                pin_ids[..at].iter().filter(|p| !moving.contains(p)).count()
            });
        let store = self.store.clone();
        let title = move |id: u64| {
            store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == id)
                .map(Clip::pin_label)
                .unwrap_or_default()
        };
        let view = DragView {
            rows: &rows,
            skipped_above,
            can_reorder: self.can_reorder_pins(),
            reason: REORDER_REASON,
            targets: &[],
            title: &title,
            count_badge: true,
        };
        let (picks, sel) = (&mut self.history.picks, &mut self.history.selected);
        let mut ids_for = |id: u64| {
            if picks.is_multi() && picks.contains(id) {
                picks.in_list_order(pin_ids)
            } else {
                picks.collapse(id);
                *sel = Some(id);
                vec![id]
            }
        };
        match self.history.dnd.step(ui, &view, &mut ids_for)? {
            Dropped::Within(ids, index) => Some((ids, MoveTo::Index(index))),
            Dropped::OnTarget(..) => None,
        }
    }

    /// F2: the focus goes to the Title of a pinned text item (or the Name of a picture). An
    /// item that is not pinned has no title yet: the toast says to pin it.
    pub(crate) fn focus_title(&mut self, ctx: &egui::Context, id: u64) {
        let found = self
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .map(|c| (c.pinned, c.text().is_some(), c.is_image()));
        match found {
            Some((_, _, true)) => {
                ctx.memory_mut(|m| m.request_focus(crate::detail::picture_name_id(id)));
            }
            Some((true, true, _)) => {
                ctx.memory_mut(|m| m.request_focus(crate::detail::pin_title_id(id)));
            }
            Some((false, true, _)) => self.toasts.info(
                ctx,
                crate::i18n::t("Pin it first to give it a title.").to_string(),
            ),
            _ => {}
        }
    }

    /// Open "Edit text…" for a text item. Not for a hidden item (show it first), a picture or a
    /// saved secret.
    pub(crate) fn open_edit_text(&mut self, ctx: &egui::Context, id: u64) {
        let found = {
            let s = self.store.lock_or_recover();
            s.clips.iter().find(|c| c.id == id).and_then(|c| {
                let hidden = c.sensitive.is_some()
                    && s.settings.mask_sensitive
                    && !self.history.reveal.contains_key(&id);
                c.text().map(|t| (t.to_string(), hidden))
            })
        };
        match found {
            Some((_, true)) => self.toasts.info(
                ctx,
                crate::i18n::t("Show the text first to edit it.").to_string(),
            ),
            Some((text, false)) => {
                self.history.edit = Some(EditSheet {
                    id,
                    text,
                    error: None,
                    focus: true,
                });
            }
            None => {}
        }
    }

    /// The "Edit text" sheet: the text in a box, Save and Cancel. The new text passes the
    /// sensitive-text rules again (`Store::edit_clip_text`); a refusal is said in the sheet and
    /// nothing typed is lost. ⌘Enter saves.
    pub(crate) fn edit_text_dialog(&mut self, ctx: &egui::Context) {
        use crate::i18n::t;
        use crate::snippets_ui::{help_line, name_field};
        use crate::theme::{self as th, Hint as _, tok};
        use crate::widgets::{self as w, Kind};
        let Some(mut d) = self.history.edit.take() else {
            return;
        };
        let mut keep_open = true;
        let mut save = false;
        let resp = th::dialog(ctx, egui::Id::unique("edit-text")).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(ui, t("Edit text"));
            crate::settings_ui::dialog_body(
                ui,
                t("Change the text of this item. It is checked like text you copy: if it looks like a password or a key, the item becomes temporary."),
            );
            let r = egui::ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        th::field(egui::TextEdit::multiline(&mut d.text))
                            .align(egui::Align2::LEFT_TOP)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    )
                })
                .inner;
            name_field(&r, t("Text"));
            if d.focus {
                r.request_focus();
                d.focus = false;
            }
            if let Some(why) = &d.error {
                w::status(ui, w::StatusKind::Danger, why);
            }
            help_line(
                ui,
                t(th::per_os(
                    "Save with ⌘⏎. Undo brings the old text back for a few seconds.",
                    "Save with Ctrl+Enter. Undo brings the old text back for a few seconds.",
                )),
            );
            let b = w::dialog_buttons(ui, "Cancel", "Save", Kind::Primary, None);
            if b.cancel.hint("", "esc").clicked() {
                keep_open = false;
            }
            let can = !d.text.trim().is_empty();
            let chord = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
            if can && (b.confirm.clicked() || chord) {
                save = true;
            }
        });
        if resp.should_close() {
            keep_open = false;
        }
        if save {
            keep_open = !self.save_edited_text(ctx, &mut d);
        }
        if keep_open {
            self.history.edit = Some(d);
        }
    }

    /// Save what the sheet holds. True when the sheet is done (saved, or nothing to save).
    fn save_edited_text(&mut self, ctx: &egui::Context, d: &mut EditSheet) -> bool {
        use crate::i18n::t;
        let result = self.store.lock_or_recover().edit_clip_text(d.id, &d.text);
        match result {
            Ok(Some(e)) => {
                self.history.selected = Some(d.id);
                self.offer_undo(ctx, crate::undo::Deleted::Edited(e));
                true
            }
            Ok(None) => {
                self.toasts.info(ctx, t("Nothing changed").to_string());
                true
            }
            Err(EditError::NotText) => true,
            Err(EditError::Empty) => {
                d.error = Some(t("The text can't be empty. Delete the item instead.").to_string());
                false
            }
            Err(EditError::SavedSecret) => {
                d.error = Some(
                    t("That is the value of a saved secret. It can't be kept as plain text in History.")
                        .to_string(),
                );
                false
            }
            Err(EditError::NotKept) => {
                d.error = Some(
                    t("That looks like a password or a key, and Settings → Privacy & secrets says not to keep those.")
                        .to_string(),
                );
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(n: usize) -> Store {
        let mut s = Store::empty(None);
        s.settings.save_duplicates = false;
        for i in 0..n {
            s.add_text(format!("item {i}"));
        }
        s
    }

    fn pin(s: &mut Store, text: &str) -> u64 {
        let c = s
            .clips
            .iter_mut()
            .find(|c| c.text() == Some(text))
            .expect(text);
        c.set_pinned(true);
        c.id
    }

    fn texts(s: &Store) -> Vec<String> {
        s.ordered()
            .iter()
            .filter(|c| c.pinned)
            .map(|c| c.text().unwrap().to_string())
            .collect()
    }

    fn same(got: Vec<String>, want: &[&str]) {
        assert_eq!(
            got,
            want.iter().map(ToString::to_string).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_title_belongs_to_a_pinned_text_and_stays_when_unpinned() {
        let mut s = store(2);
        let a = pin(&mut s, "item 0");
        s.rename_clip(a, "  Wi-Fi  ");
        let c = s.clips.iter().find(|c| c.id == a).unwrap();
        assert_eq!(c.pin_title(), Some("Wi-Fi"));
        assert_eq!(c.pin_label(), "Wi-Fi");
        let c = s.clips.iter_mut().find(|c| c.id == a).unwrap();
        c.set_pinned(false);
        assert_eq!(c.pin_title(), None, "not pinned: no title shown");
        c.set_pinned(true);
        assert_eq!(c.pin_title(), Some("Wi-Fi"), "pinned again: it is back");
        // A blank title is no title; the label falls back to the text.
        s.rename_clip(a, "   ");
        let c = s.clips.iter().find(|c| c.id == a).unwrap();
        assert_eq!((c.pin_title(), c.pin_label().as_str()), (None, "item 0"));
        // A picture's name is its own: no pin title.
        s.add_image(2, 2, vec![0; 16], 9);
        let pic = s.clips.iter_mut().find(|c| c.is_image()).unwrap();
        pic.pinned = true;
        pic.name = Some("Logo".into());
        assert_eq!(pic.pin_title(), None);
        assert_eq!(pic.pin_label(), "Logo");
    }

    #[test]
    fn pins_keep_the_sort_order_until_put_in_order_by_hand() {
        let mut s = store(5);
        // Newest first: item 4, 3, 2, 1, 0.
        for t in ["item 1", "item 3", "item 0"] {
            pin(&mut s, t);
        }
        same(texts(&s), &["item 3", "item 1", "item 0"]);
        let ids = s.pin_ids();
        let m = s.move_pins(&[ids[2]], MoveTo::Top).unwrap();
        assert_eq!((m.title.as_str(), m.count), ("item 0", 1));
        same(texts(&s), &["item 0", "item 3", "item 1"]);
        // Every pin has its place now, so a new use of an item doesn't reorder them.
        s.mark_used(
            s.clips
                .iter()
                .find(|c| c.text() == Some("item 1"))
                .unwrap()
                .id,
        );
        same(texts(&s), &["item 0", "item 3", "item 1"]);
        // Another sort order doesn't either.
        s.settings.sort_by = crate::store::SortBy::MostUsed;
        same(texts(&s), &["item 0", "item 3", "item 1"]);
        // The unpinned items are not touched.
        assert_eq!(s.ordered().len(), 5);
    }

    #[test]
    fn a_pin_made_later_goes_after_the_ordered_ones_and_unpinning_forgets_the_place() {
        let mut s = store(4);
        for t in ["item 0", "item 1"] {
            pin(&mut s, t);
        }
        let ids = s.pin_ids();
        s.move_pins(&[ids[0]], MoveTo::Down).unwrap();
        let order = texts(&s);
        pin(&mut s, "item 3");
        assert_eq!(texts(&s)[..2], order[..], "the new pin is after them");
        assert_eq!(texts(&s)[2], "item 3");
        let c = s
            .clips
            .iter_mut()
            .find(|c| c.text() == Some("item 3"))
            .unwrap();
        c.set_pinned(false);
        assert_eq!(c.pin_order, 0);
    }

    #[test]
    fn moving_pins_one_place_a_block_and_past_the_ends() {
        let mut s = store(6);
        for t in ["item 0", "item 1", "item 2", "item 3"] {
            pin(&mut s, t);
        }
        // Sort order: item 3, 2, 1, 0.
        let ids = s.pin_ids();
        assert!(
            s.move_pins(&[ids[0]], MoveTo::Up).is_none(),
            "already first"
        );
        assert!(
            s.move_pins(&[ids[3]], MoveTo::Bottom).is_none(),
            "already last"
        );
        assert!(s.move_pins(&[999], MoveTo::Top).is_none(), "not a pin");
        assert!(s.move_pins(&[], MoveTo::Top).is_none());
        // An unpinned item is never moved in.
        let loose = s.clips.iter().find(|c| !c.pinned).unwrap().id;
        assert!(s.move_pins(&[loose], MoveTo::Top).is_none());
        s.move_pins(&[ids[1], ids[2]], MoveTo::Bottom).unwrap();
        same(texts(&s), &["item 3", "item 0", "item 2", "item 1"]);
    }

    #[test]
    fn an_undo_puts_the_places_back_even_from_never_ordered() {
        let mut s = store(4);
        for t in ["item 0", "item 1", "item 2"] {
            pin(&mut s, t);
        }
        let before = texts(&s);
        let ids = s.pin_ids();
        let m = s.move_pins(&[ids[0]], MoveTo::Bottom).unwrap();
        assert_ne!(texts(&s), before);
        assert!(s.undo_move_pins(m));
        assert_eq!(texts(&s), before);
        assert!(
            s.clips.iter().all(|c| c.pin_order == 0),
            "never ordered: back to the sort order"
        );
        // A pin unpinned after the move is not given a place back.
        let ids = s.pin_ids();
        let m = s.move_pins(&[ids[2]], MoveTo::Top).unwrap();
        let gone = ids[1];
        s.clips
            .iter_mut()
            .find(|c| c.id == gone)
            .unwrap()
            .set_pinned(false);
        assert!(s.undo_move_pins(m));
        assert_eq!(s.clips.iter().find(|c| c.id == gone).unwrap().pin_order, 0);
    }

    #[test]
    fn the_order_and_titles_survive_a_save_and_a_load() {
        let mut s = store(3);
        let a = pin(&mut s, "item 0");
        pin(&mut s, "item 1");
        s.rename_clip(a, "First");
        let ids = s.pin_ids();
        s.move_pins(&[ids[1]], MoveTo::Top).unwrap();
        let json = serde_json::to_string(&s.clips).unwrap();
        let back: Vec<Clip> = serde_json::from_str(&json).unwrap();
        let mut t = Store::empty(None);
        t.clips = back;
        assert_eq!(texts(&t), texts(&s));
        assert_eq!(
            t.clips.iter().find(|c| c.id == a).unwrap().pin_title(),
            Some("First")
        );
        // An item nobody ordered writes no new field: older readers and the saved bytes are as
        // they were.
        let plain = serde_json::to_string(&store(1).clips[0]).unwrap();
        assert!(!plain.contains("pin_order"), "{plain}");
    }

    /// Title, order and edits are in the export and the backup; an item without a title is
    /// written as it always was.
    #[test]
    fn titles_and_order_are_in_the_export_and_the_backup() {
        let mut s = store(3);
        let a = pin(&mut s, "item 0");
        pin(&mut s, "item 1");
        s.rename_clip(a, "First");
        let one = s
            .clips
            .iter()
            .find(|c| c.text() == Some("item 1"))
            .unwrap()
            .id;
        s.move_pins(&[a], MoveTo::Top).unwrap();
        s.edit_clip_text(one, "item 1, edited").unwrap();
        let export: serde_json::Value =
            serde_json::from_slice(&s.history_export().unwrap()).unwrap();
        let rows = export.as_array().unwrap();
        let text = |r: &serde_json::Value| r[1].as_str().unwrap().to_string();
        let pins: Vec<&serde_json::Value> = rows.iter().filter(|r| r[2] == true).collect();
        assert_eq!(text(pins[0]), "item 0", "the order given");
        assert_eq!(pins[0][3], "First", "a title is a fourth element");
        assert_eq!(text(pins[1]), "item 1, edited");
        assert_eq!(
            pins[1].as_array().unwrap().len(),
            3,
            "no title: as it always was"
        );
        let backup: serde_json::Value =
            serde_json::from_str(&crate::importer::backup_json(&s)).unwrap();
        let h = backup["history"].as_array().unwrap();
        let first = h.iter().find(|x| x["text"] == "item 0").unwrap();
        assert_eq!(first["title"], "First");
        assert_eq!(first["pin_order"], 1);
        let other = h.iter().find(|x| x["text"] == "item 2").unwrap();
        assert!(other.get("title").is_none() && other.get("pin_order").is_none());
        let idx = |t: &str| h.iter().position(|x| x["text"] == t).unwrap();
        assert!(idx("item 0") < idx("item 1, edited"), "pins in their order");
    }

    #[test]
    fn editing_a_text_changes_it_and_undo_brings_the_old_one_back() {
        let mut s = store(2);
        let id = pin(&mut s, "item 0");
        s.rename_clip(id, "Mine");
        s.clips.iter_mut().find(|c| c.id == id).unwrap().uses = 3;
        let old_hash = s.clips.iter().find(|c| c.id == id).unwrap().hash;
        let e = s.edit_clip_text(id, "a better text").unwrap().unwrap();
        assert!(!e.made_temporary);
        let c = s.clips.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.text(), Some("a better text"));
        assert_eq!(c.hash, hash_text("a better text"));
        assert_ne!(c.hash, old_hash);
        assert!(c.pinned && c.uses == 3 && c.pin_title() == Some("Mine"));
        assert!(s.undo_edit(e));
        let c = s.clips.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.text(), Some("item 0"));
        assert_eq!(c.hash, old_hash);
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
        // The same text: nothing to do.
        assert!(matches!(s.edit_clip_text(id, "item 0"), Ok(None)));
    }

    #[test]
    fn an_edit_that_is_blank_or_not_text_is_refused() {
        let mut s = store(1);
        let id = s.clips[0].id;
        assert_eq!(s.edit_clip_text(id, "  \n ").err(), Some(EditError::Empty));
        assert_eq!(s.edit_clip_text(999, "x").err(), Some(EditError::NotText));
        s.add_image(2, 2, vec![0; 16], 5);
        let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
        assert_eq!(s.edit_clip_text(pic, "x").err(), Some(EditError::NotText));
        s.add_secret_ref(7);
        let sec = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
        assert_eq!(s.edit_clip_text(sec, "x").err(), Some(EditError::NotText));
        assert_eq!(
            s.clips.iter().find(|c| c.id == id).unwrap().text(),
            Some("item 0")
        );
    }

    #[test]
    fn an_edit_passes_the_sensitive_text_rules_again() {
        let key = "AKIAIOSFODNN7EXAMPLE";
        assert!(
            crate::store::detect_sensitive(key).is_some(),
            "the test text must look private"
        );
        // Expire (the default): the item is temporary, unpinned items get their timer.
        let mut s = store(1);
        s.settings.detect_sensitive = true;
        s.settings.sensitive_action = SensitiveAction::Expire;
        let id = s.clips[0].id;
        let e = s.edit_clip_text(id, key).unwrap().unwrap();
        assert!(e.made_temporary);
        let c = s.clips.iter().find(|c| c.id == id).unwrap();
        assert!(c.sensitive.is_some() && c.expires_at.is_some());
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
        // It does not go to disk: the row is dropped by the next save.
        assert!(s.clips.iter().filter(|c| c.sensitive.is_none()).count() == 0);
        assert!(s.undo_edit(e));
        let c = s.clips.iter().find(|c| c.id == id).unwrap();
        assert!(c.sensitive.is_none() && c.expires_at.is_none());
        // A pinned item stays pinned and never expires.
        let mut s = store(1);
        let id = pin(&mut s, "item 0");
        s.edit_clip_text(id, key).unwrap();
        let c = s.clips.iter().find(|c| c.id == id).unwrap();
        assert!(c.pinned && c.sensitive.is_some() && c.expires_at.is_none());
        // Never keep such text: the edit is refused and nothing changes.
        let mut s = store(1);
        s.settings.sensitive_action = SensitiveAction::Ignore;
        let id = s.clips[0].id;
        assert_eq!(s.edit_clip_text(id, key).err(), Some(EditError::NotKept));
        assert_eq!(s.clips[0].text(), Some("item 0"));
        // Detection off: ordinary text.
        let mut s = store(1);
        s.settings.detect_sensitive = false;
        let id = s.clips[0].id;
        assert!(!s.edit_clip_text(id, key).unwrap().unwrap().made_temporary);
    }

    #[test]
    fn an_item_that_was_temporary_stays_so_and_a_secrets_value_is_refused() {
        let mut s = store(1);
        let id = s.clips[0].id;
        s.set_clip_temporary(id, true);
        let e = s.edit_clip_text(id, "plain words").unwrap().unwrap();
        assert!(!e.made_temporary);
        assert!(s.clips[0].sensitive.is_some(), "an edit never un-hides");
        // A saved secret's own value would be plain text in the history.
        let dir = crate::store::tests::test_dir("pins-secret");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(std::collections::HashMap::new());
        s.settings.detect_sensitive = false;
        s.add_text("item 0".into());
        s.add_secret("Bank", "correct horse battery 42").unwrap();
        let id = s.clips.iter().find(|c| c.text().is_some()).unwrap().id;
        assert_eq!(
            s.edit_clip_text(id, "correct horse battery 42").err(),
            Some(EditError::SavedSecret)
        );
        assert_eq!(
            s.clips.iter().find(|c| c.id == id).unwrap().text(),
            Some("item 0")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Headless checks of pinned items on the History screen: titles, order by keys, menu and drag,
/// "Edit text…", and the folded line (#228).
#[cfg(test)]
mod screen_tests {
    use crate::app::ShelfApp;
    use crate::history_pick::screen_tests::{five, frame_mods, key_with, press, row_center};
    use crate::snippets_ui::screen_tests::{self as st, Nodes, has};
    use crate::sync::LockExt;
    use eframe::egui::{self, Modifiers as M};

    /// The five texts alpha … echo with alpha, bravo and charlie pinned; returns the ids.
    fn pinned(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
        let (app, ids) = five(ctx);
        {
            let mut s = app.store.lock_or_recover();
            for id in &ids[..3] {
                s.clips
                    .iter_mut()
                    .find(|c| c.id == *id)
                    .unwrap()
                    .set_pinned(true);
            }
        }
        (app, ids)
    }

    /// The texts of the pinned items, in the order they are shown.
    fn order(app: &ShelfApp) -> Vec<String> {
        let s = app.store.lock_or_recover();
        s.ordered()
            .iter()
            .filter(|c| c.pinned)
            .map(|c| c.text().unwrap().to_string())
            .collect()
    }

    fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: M::NONE,
        }
    }

    /// Press on the row `from`, hold a moment, move through the heights `moves`, and let go there
    /// when `release`.
    fn drag_row(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: &mut f64,
        from: &str,
        moves: &[f32],
        release: bool,
    ) {
        *t += 0.1;
        let nodes = frame_mods(ctx, app, *t, M::NONE, vec![]);
        let a = row_center(&nodes, from);
        let mut go = |app: &mut ShelfApp, events: Vec<egui::Event>| {
            *t += 0.1;
            frame_mods(ctx, app, *t, M::NONE, events);
        };
        go(app, vec![egui::Event::PointerMoved(a), button(a, true)]);
        go(app, vec![]);
        let mut at = a;
        for y in moves {
            at = egui::pos2(a.x, *y);
            go(app, vec![egui::Event::PointerMoved(at)]);
            go(app, vec![]);
        }
        if release {
            go(app, vec![button(at, false)]);
            go(app, vec![]);
        }
    }

    fn top_of(nodes: &Nodes, label: &str) -> f32 {
        row_center(nodes, label).y - 15.0
    }

    /// ⌥↓ ⌥↑ move the selected pin one place; one Undo puts it back; a screen reader hears the
    /// place; the order is saved.
    #[test]
    fn option_arrows_move_the_selected_pin_and_undo_puts_it_back() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = pinned(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        app.history.selected = Some(ids[1]);
        app.store.lock_or_recover().dirty = false;
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::ALT);
        assert_eq!(order(&app), ["alpha", "charlie", "bravo"]);
        assert!(app.store.lock_or_recover().dirty, "the order is saved");
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Moved “bravo”"
        );
        assert_eq!(
            app.history.selected,
            Some(ids[1]),
            "the same item stays selected"
        );
        let nodes = frame_mods(&ctx, &mut app, t + 0.1, M::NONE, vec![]);
        assert!(
            has(&nodes, "Moved to position 3 of 3"),
            "{}",
            st::spoken(&nodes)
        );
        // At the end already: nothing more happens.
        t += 0.2;
        app.toasts.undo = None;
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::ALT);
        assert_eq!(order(&app), ["alpha", "charlie", "bravo"]);
        assert!(app.toasts.undo.is_none());
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
        assert_eq!(order(&app), ["bravo", "alpha", "charlie"]);
        app.undo_delete(&ctx);
        assert_eq!(
            order(&app),
            ["alpha", "bravo", "charlie"].map(String::from),
            "one Undo, one move"
        );
    }

    /// The moves say why they can't happen (an item that isn't pinned, a search) and change
    /// nothing; the pop-up and the tray use the same order.
    #[test]
    fn moves_are_refused_with_a_reason_outside_the_pins_and_while_searching() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = pinned(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        // An item that is not pinned.
        app.history.selected = Some(ids[3]);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
        let said = |app: &ShelfApp| app.toasts.current.as_ref().map(|t| t.msg.clone());
        assert_eq!(
            said(&app).as_deref(),
            Some("Only pinned items can be moved. Pin it first.")
        );
        // With something in the search box, or on the Text filter.
        app.history.selected = Some(ids[1]);
        app.history.search = "a".into();
        frame_mods(&ctx, &mut app, 3.0, M::NONE, vec![]);
        // The search box has the focus; ⌥↑ is its caret's while there is text in it. From a
        // row, the move says why it isn't done.
        ctx.memory_mut(|m| m.surrender_focus(crate::history_ui::history_search_id()));
        frame_mods(&ctx, &mut app, 3.1, M::NONE, vec![]);
        app.history.selected = Some(ids[1]);
        t = 4.0;
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
        assert_eq!(
            said(&app).as_deref(),
            Some("Clear the search and show All or Pinned to reorder pins")
        );
        assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
        app.history.search.clear();
        app.history.filter = crate::history_ui::Filter::Text;
        assert!(!app.can_reorder_pins());
        app.history.filter = crate::history_ui::Filter::Pinned;
        assert!(
            app.can_reorder_pins(),
            "the Pinned filter shows every pin in order"
        );
        assert!(app.toasts.undo.is_none());
    }

    /// Dragging a pinned row to another place among the pins moves it, with one Undo; dragging a
    /// row that is not pinned, or dragging while searching, moves nothing.
    #[test]
    fn dragging_a_pin_moves_it_and_one_undo_puts_it_back() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = pinned(&ctx);
        let mut t = 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        // charlie to just above alpha.
        let y = top_of(&nodes, "alpha") + 2.0;
        drag_row(
            &ctx,
            &mut app,
            &mut t,
            "charlie",
            &[row_center(&nodes, "bravo").y, y],
            true,
        );
        assert_eq!(order(&app), ["charlie", "alpha", "bravo"]);
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Moved “charlie”"
        );
        app.undo_delete(&ctx);
        assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
        // alpha to below charlie (the end of the pins).
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let y = row_center(&nodes, "charlie").y + 12.0;
        drag_row(&ctx, &mut app, &mut t, "alpha", &[y], true);
        assert_eq!(order(&app), ["bravo", "charlie", "alpha"]);
        app.undo_delete(&ctx);
        // A row that is not pinned doesn't move, and the click that ends no drag is a click.
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let y = top_of(&nodes, "alpha");
        app.toasts.undo = None;
        drag_row(&ctx, &mut app, &mut t, "delta", &[y], true);
        assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
        assert!(app.toasts.undo.is_none());
        // While searching, the order shown is not the saved one: nothing moves.
        app.history.search = "a".into();
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let y = top_of(&nodes, "alpha");
        drag_row(&ctx, &mut app, &mut t, "charlie", &[y], true);
        assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
        assert!(app.toasts.undo.is_none());
    }

    /// Esc while dragging cancels it; the row stays where it was.
    #[test]
    fn esc_cancels_the_drag_of_a_pin() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, _) = pinned(&ctx);
        let mut t = 1.0;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        let y = top_of(&nodes, "alpha") + 2.0;
        drag_row(&ctx, &mut app, &mut t, "charlie", &[y], false);
        assert!(app.history.dnd.dragging(), "the row is lifted");
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Escape, M::NONE)],
        );
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![button(egui::pos2(100.0, y), false)],
        );
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
        assert!(!app.history.dnd.dragging() && app.toasts.undo.is_none());
        assert!(!app.history.search.is_empty() || app.history.picks.ids().is_empty());
    }

    /// F2 puts the focus in the Title of a pinned item; typing there names the pin, which shows
    /// in the list, is found by the search, and is what a screen reader hears.
    #[test]
    fn a_title_is_typed_with_f2_shown_in_the_row_and_found_by_search() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = pinned(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        app.history.selected = Some(ids[1]);
        press(&ctx, &mut app, &mut t, egui::Key::F2, M::NONE);
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert!(
            ctx.memory(|m| m.has_focus(crate::detail::pin_title_id(ids[1]))),
            "the Title has the focus"
        );
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![egui::Event::Text("Wi-Fi password".into())],
        );
        let title = |app: &ShelfApp| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == ids[1])
                .and_then(|c| c.pin_title().map(str::to_string))
        };
        assert_eq!(title(&app).as_deref(), Some("Wi-Fi password"));
        // Leave the field, as Esc does; the row says the title and the start of the text.
        ctx.memory_mut(|m| m.surrender_focus(crate::detail::pin_title_id(ids[1])));
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert!(has(&nodes, "Wi-Fi password"), "{}", st::spoken(&nodes));
        // Found by the title; not found by a word it doesn't have.
        app.history.search = "wi-fi".into();
        t += 0.1;
        let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        assert!(has(&nodes, "Wi-Fi password"));
        assert!(!has(&nodes, "alpha") && !has(&nodes, "charlie"));
        // An item that is not pinned gets no title from F2, and says why.
        app.history.search.clear();
        app.history.selected = Some(ids[3]);
        press(&ctx, &mut app, &mut t, egui::Key::F2, M::NONE);
        assert_eq!(
            app.toasts.current.as_ref().map(|t| t.msg.as_str()),
            Some("Pin it first to give it a title.")
        );
    }

    /// ⇧⌘E opens the sheet with the text; Save (⌘Enter) changes it with one Undo; the text passes
    /// the sensitive rules again; an empty text is refused in the sheet.
    #[test]
    fn edit_text_saves_with_one_undo_and_applies_the_sensitive_rules() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = pinned(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        app.history.selected = Some(ids[1]);
        press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
        assert_eq!(
            app.history.edit.as_ref().map(|e| e.text.as_str()),
            Some("bravo"),
            "the sheet has the text"
        );
        assert!(app.dialog_open(), "the keys of the list wait");
        let text = |app: &ShelfApp, id: u64| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == id)
                .and_then(|c| c.text().map(str::to_string))
        };
        // Empty: refused, the sheet stays with what was typed.
        app.history.edit.as_mut().unwrap().text = "   ".into();
        press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
        assert!(app.history.edit.is_some());
        assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo"));
        // A new text.
        app.history.edit.as_mut().unwrap().text = "bravo, but better".into();
        press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
        assert!(app.history.edit.is_none(), "saved");
        assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo, but better"));
        assert_eq!(
            app.toasts.undo.as_ref().unwrap().deleted.label(),
            "Text changed"
        );
        app.undo_delete(&ctx);
        assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo"));
        // Text that looks like a key: the item becomes temporary, and the Undo says so.
        app.history.selected = Some(ids[3]);
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
        app.history.edit.as_mut().unwrap().text = "AKIAIOSFODNN7EXAMPLE".into();
        press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
        let temporary = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == ids[3])
            .is_some_and(|c| c.sensitive.is_some());
        assert!(temporary);
        assert!(
            app.toasts
                .undo
                .as_ref()
                .unwrap()
                .deleted
                .label()
                .contains("temporary")
        );
        app.undo_delete(&ctx);
        assert_eq!(text(&app, ids[3]).as_deref(), Some("delta"));
        // Esc closes the sheet and changes nothing.
        t += 0.1;
        frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
        press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
        assert!(app.history.edit.is_some());
        press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
        press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
        assert!(app.history.edit.is_none());
        assert_eq!(text(&app, ids[3]).as_deref(), Some("delta"));
    }

    /// With Settings folding the pins, History shows one line, "Pinned (3)", that opens them; a
    /// search and the Pinned filter show them anyway; the keys walk only what is shown.
    #[test]
    fn folded_pins_are_one_line_that_opens_them() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = pinned(&ctx);
        app.store.lock_or_recover().settings.collapse_pins = true;
        app.history.selected = Some(ids[3]);
        let nodes = frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
        assert!(has(&nodes, "Pinned (3)"), "{}", st::spoken(&nodes));
        assert!(!has(&nodes, "alpha") && has(&nodes, "delta"));
        assert_eq!(app.history.visible, [ids[3], ids[4]]);
        // A click on the line opens them.
        let at = nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Pinned (3)"))
            .and_then(|(_, n)| n.bounds())
            .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
            .unwrap();
        frame_mods(
            &ctx,
            &mut app,
            1.1,
            M::NONE,
            vec![
                egui::Event::PointerMoved(at),
                button(at, true),
                button(at, false),
            ],
        );
        let nodes = frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
        assert!(app.history.pins_open);
        assert!(has(&nodes, "alpha") && has(&nodes, "charlie"));
        assert_eq!(
            app.history.visible,
            [ids[0], ids[1], ids[2], ids[3], ids[4]]
        );
        // Folded again, a search shows the pins that match.
        app.history.pins_open = false;
        app.history.search = "alp".into();
        let nodes = frame_mods(&ctx, &mut app, 1.3, M::NONE, vec![]);
        assert!(has(&nodes, "alpha"));
        app.history.search.clear();
        app.history.filter = crate::history_ui::Filter::Pinned;
        let nodes = frame_mods(&ctx, &mut app, 1.4, M::NONE, vec![]);
        assert!(has(&nodes, "alpha") && has(&nodes, "bravo") && has(&nodes, "charlie"));
        // The setting off: the pins are listed at the top, as before.
        app.history.filter = crate::history_ui::Filter::All;
        app.store.lock_or_recover().settings.collapse_pins = false;
        let nodes = frame_mods(&ctx, &mut app, 1.5, M::NONE, vec![]);
        assert!(has(&nodes, "alpha") && !has(&nodes, "Pinned (3)"));
    }
}
