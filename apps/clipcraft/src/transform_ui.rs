//! "Paste as ▸" for text (#224): the menu, the chooser a key opens, and what happens after a pick.
//!
//! The transforms themselves are in `clipcraft-text`. Here: which items can be pasted as another
//! text (text items and snippets; never a picture, a saved secret or a hidden item), the submenu in
//! More actions, the small chooser ⇧⌘A (Ctrl+Shift+A) opens where one letter picks, and the paste.
//! The list has two headings, "Change" and "Convert" (#426). "Search and replace…" (#425) opens a
//! small form (`replace_form`) before it pastes; a decode that fails pastes nothing and says so.
//! The item in History or the snippet is never changed.

mod replace_form;

#[cfg(test)]
use eframe::egui::Modifiers;
use eframe::egui::{self, Key};

use crate::app::{Format, How, Pick, ShelfApp};
use crate::icons::Icon;
use crate::sync::LockExt as _;
use crate::widgets::{self, MenuFlags};
use clipcraft_text::transform::{self, Row, Transform, TransformError};

pub(crate) use replace_form::ReplaceForm;

/// What a "Paste as" works on: the History items or the snippets picked, in the order they will
/// be joined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Clips(Vec<u64>),
    Snippets(Vec<u64>),
}

/// Was ⇧⌘A (Ctrl+Shift+A) pressed (consumed if so)? Whether anything can be pasted as another
/// text is for the caller (`ShelfApp::open_transform_chooser`).
pub fn take_transform_key(ctx: &egui::Context) -> bool {
    ctx.input_mut(transform_key_in)
}

/// `take_transform_key` for code that already holds the input.
pub fn transform_key_in(i: &mut egui::InputState) -> bool {
    crate::keymap::take_in(i, "paste.as", false)
}

/// The "Paste as" submenu item of a More actions menu, with the transforms in it: the colour
/// spellings first when `colours` (the item is one colour), then the text transforms, the last one
/// used on top. Returns what was chosen.
pub(crate) fn paste_as_menu(
    ui: &mut egui::Ui,
    colours: bool,
    last: Option<Transform>,
) -> (Option<clipcraft_color::Format>, Option<Transform>) {
    let sub = widgets::menu_item(
        ui,
        Some(Icon::Paste),
        "Paste as",
        crate::keymap::shown("paste.as").as_deref(),
        MenuFlags {
            submenu: true,
            ..Default::default()
        },
    );
    crate::detail::open_submenu_for_picture(ui, &sub, crate::detail::MoreHook::PasteAs);
    let (mut colour, mut text) = (None, None);
    egui::containers::menu::SubMenu::new().show(ui, &sub, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_width(220.0);
        // Longer than a small window is high: it scrolls instead of running off the screen.
        let room = (ui.ctx().content_rect().height() - 72.0).max(160.0);
        egui::ScrollArea::vertical()
            .max_height(room)
            .auto_shrink([true, true])
            .show(ui, |ui| {
                if colours {
                    for fmt in clipcraft_color::Format::ALL {
                        if widgets::menu_item(ui, None, fmt.label(), None, MenuFlags::default())
                            .clicked()
                        {
                            colour = Some(fmt);
                            ui.close();
                        }
                    }
                    widgets::menu_separator(ui);
                }
                for row in transform::rows(last) {
                    match row {
                        Row::Heading(group) => widgets::menu_header(ui, group.label()),
                        Row::Item(tr) => {
                            let letter = tr.letter().to_string();
                            if widgets::menu_item(
                                ui,
                                None,
                                tr.label(),
                                Some(&letter),
                                MenuFlags::default(),
                            )
                            .clicked()
                            {
                                text = Some(tr);
                                ui.close();
                            }
                        }
                    }
                }
            });
    });
    (colour, text)
}

impl ShelfApp {
    /// Can anything in `target` be pasted as another text? Text items that are not hidden, or
    /// snippets that are text.
    pub(crate) fn can_paste_as(&self, target: &Target) -> bool {
        let s = self.store.lock_or_recover();
        match target {
            Target::Clips(ids) => ids.iter().any(|id| {
                s.clips
                    .iter()
                    .any(|c| c.id == *id && c.text().is_some() && c.sensitive.is_none())
            }),
            Target::Snippets(ids) => ids
                .iter()
                .any(|id| s.snippet(*id).is_some_and(|(_, sn)| sn.image.is_none())),
        }
    }

    /// The one History item of `target` that kept formatting (#220): the chooser then also
    /// offers "Plain text" and "With formatting" for it. None for several items (they are joined
    /// as text), snippets, and an item without any.
    pub(crate) fn formatted_clip_of(&self, target: &Target) -> Option<u64> {
        let Target::Clips(ids) = target else {
            return None;
        };
        let [id] = ids.as_slice() else {
            return None;
        };
        let s = self.store.lock_or_recover();
        s.clips
            .iter()
            .find(|c| c.id == *id)
            .is_some_and(|c| c.is_formatted() && c.sensitive.is_none())
            .then_some(*id)
    }

    /// Open the chooser for `target`, or say why not.
    pub(crate) fn open_transform_chooser(&mut self, ctx: &egui::Context, target: Target) {
        if self.can_paste_as(&target) {
            self.dialogs.transform = Some(target);
        } else {
            self.toasts.info(
                ctx,
                crate::i18n::t(
                    "Only text can be pasted as another text: not pictures, secrets or hidden items.",
                )
                .to_string(),
            );
        }
    }

    /// Paste (or copy, if pasting is not possible) the target changed by `tr`. The items stay as
    /// they are; the last transform is remembered so it is offered first next time. "Search and
    /// replace…" first asks what to replace (`replace_form`), and pastes when that is answered.
    pub(crate) fn use_transformed(&mut self, ctx: &egui::Context, target: &Target, tr: Transform) {
        if tr == Transform::SearchReplace {
            self.open_replace_form(target.clone());
            return;
        }
        self.use_transformed_now(ctx, target, tr);
    }

    /// `use_transformed`, for a transform that needs nothing more to be asked.
    pub(crate) fn use_transformed_now(
        &mut self,
        ctx: &egui::Context,
        target: &Target,
        tr: Transform,
    ) {
        match target {
            Target::Clips(ids) => self.use_clips_joined_as(ctx, ids, How::Paste, Some(tr)),
            Target::Snippets(ids) => {
                self.use_snippets_joined_as(ctx, ids, How::Paste, Some(tr), None);
            }
        }
    }

    /// `text` changed by `tr`, and `tr` remembered as the one used last. None when it cannot be
    /// done (a decode of what is not encoded, a pattern that is not valid): the person is told
    /// why in a message, and the caller pastes nothing.
    pub(crate) fn transformed(
        &mut self,
        ctx: &egui::Context,
        tr: Transform,
        text: &str,
    ) -> Option<String> {
        let replace = {
            let s = self.store.lock_or_recover();
            s.settings.last_replace.clone().unwrap_or_default()
        };
        match tr.try_apply(text, &replace) {
            Ok(out) => {
                let mut s = self.store.lock_or_recover();
                s.settings.last_transform = Some(tr);
                s.touch();
                Some(out)
            }
            Err(e) => {
                let (msg, detail) = error_text(&e);
                self.toasts.error(ctx, msg, detail);
                None
            }
        }
    }

    /// The keys of "Paste as", read first in each frame so letters never reach a text field
    /// behind the chooser: with it open, a letter chooses, ⏎ takes the first of the list, Esc
    /// closes. With it closed, ⇧⌘A opens it for the selection of the screen in front (the
    /// pop-up reads the key itself).
    pub(crate) fn transform_keys(&mut self, ctx: &egui::Context) {
        let Some(target) = self.dialogs.transform.clone() else {
            if self.popup.open.is_none()
                && !self.dialog_open()
                && !self.ask_open()
                && self.recorder.key.is_none()
                && take_transform_key(ctx)
                && let Some(target) = self.window_transform_target()
            {
                self.open_transform_chooser(ctx, target);
            }
            return;
        };
        let last = self.store.lock_or_recover().settings.last_transform;
        let formatted = self.formatted_clip_of(&target);
        let (chosen, esc, form) = ctx.input_mut(|i| {
            // Typed letters belong to the chooser, not to a search box behind it.
            i.events
                .retain(|e| !matches!(e, egui::Event::Text(_) | egui::Event::Paste(_)));
            let mut chosen = None;
            for tr in Transform::ALL {
                if let Some(key) = Key::from_name(&tr.letter().to_string())
                    && crate::keymap::take_letter_in(i, key)
                {
                    chosen = Some(tr);
                }
            }
            if crate::keymap::take_in(i, "chooser.last", false) {
                chosen = transform::ordered(last).first().copied();
            }
            // P and F: the text only, or the text with its formatting (#220).
            let mut form = None;
            if formatted.is_some() {
                if crate::keymap::take_letter_in(i, Key::P) {
                    form = Some(Format::Plain);
                }
                if crate::keymap::take_letter_in(i, Key::F) {
                    form = Some(Format::Formatted);
                }
            }
            let esc = crate::keymap::take_in(i, "dialog.cancel", false);
            // The chooser is modal: no other plain key (j k h l with "Vim keys", ⌃N, arrows)
            // moves the list behind it (#231).
            i.events.retain(|e| {
                !matches!(e, egui::Event::Key { pressed: true, modifiers, .. }
                    if !modifiers.command && !modifiers.alt)
            });
            (chosen, esc, form)
        });
        if esc {
            self.dialogs.transform = None;
        } else if let (Some(f), Some(id)) = (form, formatted) {
            self.dialogs.transform = None;
            self.pick_as(ctx, Pick::Clip(id), How::Paste, f);
        } else if let Some(tr) = chosen {
            self.dialogs.transform = None;
            self.use_transformed(ctx, &target, tr);
        }
    }

    /// What ⇧⌘A works on in the window: the picked History items or the selected one, or the
    /// picked or selected snippets.
    fn window_transform_target(&self) -> Option<Target> {
        use crate::app::Tab;
        match self.tab {
            Tab::History => {
                let ids = crate::history_pick::acting_ids(
                    &self.history.picks,
                    &self.history.visible,
                    self.history.selected,
                );
                (!ids.is_empty()).then_some(Target::Clips(ids))
            }
            Tab::Snippets => {
                let ids = if self.snippets.picks.is_multi() {
                    self.snippets.picks.ids().to_vec()
                } else {
                    self.snippets.sel_snippet.into_iter().collect()
                };
                (!ids.is_empty()).then_some(Target::Snippets(ids))
            }
            _ => None,
        }
    }

    /// The chooser: the transforms in a small dialog, each with its letter, the last one used on
    /// top. Drawn over the window or the pop-up; its keys are read in `transform_keys`.
    pub(crate) fn transform_chooser(&mut self, ctx: &egui::Context) {
        use crate::i18n::t;
        use crate::theme::{self as th, Hint as _, tok};
        use crate::widgets::{self as w, Kind};
        let Some(target) = self.dialogs.transform.clone() else {
            return;
        };
        let last = self.store.lock_or_recover().settings.last_transform;
        let formatted = self.formatted_clip_of(&target);
        let mut form = None;
        let mut chosen = None;
        let mut close = false;
        let resp = th::dialog(ctx, egui::Id::unique("paste-as-chooser")).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM.min(300.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            th::dialog_title(ui, t("Paste as"));
            crate::detail::note(
                ui,
                t("Press the letter, or ⏎ for the first one. The item itself stays as it is."),
            );
            ui.spacing_mut().item_spacing.y = 0.0;
            // The list is taller than a small window: it scrolls, and the letters still work.
            let room = (ctx.content_rect().height() - 190.0).clamp(120.0, 520.0);
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for row in transform::rows(last) {
                        match row {
                            Row::Heading(group) => w::menu_header(ui, group.label()),
                            Row::Item(tr) => {
                                let letter = tr.letter().to_string();
                                if w::menu_item(
                                    ui,
                                    None,
                                    tr.label(),
                                    Some(&letter),
                                    MenuFlags::default(),
                                )
                                .clicked()
                                {
                                    chosen = Some(tr);
                                }
                            }
                        }
                    }
                });
            // The item kept its formatting (#220): paste it without or with it.
            if formatted.is_some() {
                w::menu_separator(ui);
                if w::menu_item(ui, None, "Plain text", Some("P"), MenuFlags::default()).clicked() {
                    form = Some(Format::Plain);
                }
                if w::menu_item(ui, None, "With formatting", Some("F"), MenuFlags::default())
                    .clicked()
                {
                    form = Some(Format::Formatted);
                }
            }
            ui.spacing_mut().item_spacing.y = 6.0;
            if w::button(ui, Kind::Secondary, "Cancel")
                .hint_action("dialog.cancel")
                .clicked()
            {
                close = true;
            }
        });
        if resp.should_close() {
            close = true;
        }
        if let (Some(f), Some(id)) = (form, formatted) {
            self.dialogs.transform = None;
            self.pick_as(ctx, Pick::Clip(id), How::Paste, f);
        } else if let Some(tr) = chosen {
            self.dialogs.transform = None;
            self.use_transformed(ctx, &target, tr);
        } else if close {
            self.dialogs.transform = None;
        }
    }
}

/// What a failed transform says, in the person's language: the message, and the library's own
/// words about it when they help (a pattern's mistake). Nothing was pasted, and it says so.
pub(crate) fn error_text(e: &TransformError) -> (String, Option<String>) {
    use crate::i18n::t;
    match e {
        TransformError::InvalidPattern { reason } => (
            t("That is not a valid regular expression.").to_string(),
            Some(reason.clone()),
        ),
        TransformError::InvalidBase64 => (
            t("That text is not valid Base64, so nothing was pasted.").to_string(),
            None,
        ),
        TransformError::InvalidPercent => (
            t("That text has a % that is not followed by two hexadecimal digits, so nothing was pasted.")
                .to_string(),
            None,
        ),
        TransformError::NotText => (
            t("The decoded bytes are not text, so nothing was pasted.").to_string(),
            None,
        ),
    }
}

#[cfg(test)]
mod tests;
