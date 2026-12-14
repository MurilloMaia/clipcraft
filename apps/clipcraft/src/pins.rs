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
        let found = self.sensitive_for(new_text);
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
            && self.history.chips.is_empty()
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
        use crate::theme::{self as th, Hint as _, tok};
        use crate::widgets::name_field;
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
            crate::detail::note(
                ui,
                &crate::i18n::tf(
                    "Save with {}. Undo brings the old text back for a few seconds.",
                    &[&crate::keymap::key_or_none("sheet.save")],
                ),
            );
            let b = w::dialog_buttons(ui, "Cancel", "Save", Kind::Primary, None);
            if b.cancel.hint_action("dialog.cancel").clicked() {
                keep_open = false;
            }
            let can = !d.text.trim().is_empty();
            let chord = ui.input_mut(|i| crate::keymap::take_in(i, "sheet.save", false));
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
mod tests;
