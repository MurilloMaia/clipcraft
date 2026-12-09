//! "Paste as ▸" for text (#224): the menu, the chooser a key opens, and what happens after a pick.
//!
//! The transforms themselves are in `transform.rs`. Here: which items can be pasted as another
//! text (text items and snippets; never a picture, a saved secret or a hidden item), the submenu in
//! More actions, the small chooser ⇧⌘A (Ctrl+Shift+A) opens where one letter picks, and the paste.
//! The item in History or the snippet is never changed.

#[cfg(test)]
use eframe::egui::Modifiers;
use eframe::egui::{self, Key};

use crate::app::{Format, How, Pick, ShelfApp};
use crate::icons::Icon;
use crate::sync::LockExt as _;
use crate::widgets::{self, MenuFlags};
use clipcraft_text::transform::{self, Transform};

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
    let (mut colour, mut text) = (None, None);
    egui::containers::menu::SubMenu::new().show(ui, &sub, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_width(200.0);
        if colours {
            for fmt in clipcraft_color::Format::ALL {
                if widgets::menu_item(ui, None, fmt.label(), None, MenuFlags::default()).clicked() {
                    colour = Some(fmt);
                    ui.close();
                }
            }
            widgets::menu_separator(ui);
        }
        for tr in transform::ordered(last) {
            let letter = tr.letter().to_string();
            if widgets::menu_item(ui, None, tr.label(), Some(&letter), MenuFlags::default())
                .clicked()
            {
                text = Some(tr);
                ui.close();
            }
        }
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
    /// they are; the last transform is remembered so it is offered first next time.
    pub(crate) fn use_transformed(&mut self, ctx: &egui::Context, target: &Target, tr: Transform) {
        match target {
            Target::Clips(ids) => self.use_clips_joined_as(ctx, ids, How::Paste, Some(tr)),
            Target::Snippets(ids) => {
                self.use_snippets_joined_as(ctx, ids, How::Paste, Some(tr), None);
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
            crate::snippets_ui::help_line(
                ui,
                t("Press the letter, or ⏎ for the first one. The item itself stays as it is."),
            );
            ui.spacing_mut().item_spacing.y = 0.0;
            for tr in transform::ordered(last) {
                let letter = tr.letter().to_string();
                if w::menu_item(ui, None, tr.label(), Some(&letter), MenuFlags::default()).clicked()
                {
                    chosen = Some(tr);
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::test_app;

    fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    fn add(app: &mut ShelfApp, text: &str) -> u64 {
        let mut s = app.store.lock_or_recover();
        s.add_text(text.to_string());
        s.clips[0].id
    }

    /// Run one frame with `input` through the key handler.
    fn frame(app: &mut ShelfApp, ctx: &egui::Context, input: egui::RawInput) {
        let mut out = ctx.run_ui(input, |ui| app.transform_keys(ui.ctx()));
        out.textures_delta.clear();
    }

    /// The text goes to the clipboard changed and the item is as it was.
    #[test]
    fn a_transformed_paste_leaves_the_item_alone() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = add(&mut app, "  Olá\n\nmundo  ");
        app.clipboard.last_text = None;
        app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::OneLine);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("Olá mundo"));
        let s = app.store.lock_or_recover();
        assert_eq!(s.clips[0].text(), Some("  Olá\n\nmundo  "));
        assert_eq!(s.settings.last_transform, Some(Transform::OneLine));
    }

    /// Several items are joined first, and the transform acts on the joined text.
    #[test]
    fn several_items_are_joined_before_the_transform() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let a = add(&mut app, "primeira");
        let b = add(&mut app, "segunda");
        app.clipboard.last_text = None;
        app.use_transformed(&ctx, &Target::Clips(vec![a, b]), Transform::Quoted);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("> primeira\n> segunda")
        );
    }

    /// A hidden item is left out; when nothing is left nothing is pasted.
    #[test]
    fn hidden_items_are_not_pasted_as_anything() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = add(&mut app, "segredo");
        app.store.lock_or_recover().set_clip_temporary(id, true);
        assert!(!app.can_paste_as(&Target::Clips(vec![id])));
        app.clipboard.last_text = None;
        app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::Upper);
        assert_eq!(app.clipboard.last_text, None);
        app.open_transform_chooser(&ctx, Target::Clips(vec![id]));
        assert_eq!(app.dialogs.transform, None);
    }

    /// Snippets: the text is changed and the snippet is as it was.
    #[test]
    fn a_snippet_is_pasted_as_another_text() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = {
            let mut s = app.store.lock_or_recover();
            let fid = s.new_id();
            let sid = s.new_id();
            s.folders.push(crate::store::Folder {
                id: fid,
                name: "F".into(),
                enabled: true,
                snippets: vec![crate::store::Snippet {
                    id: sid,
                    title: "t".into(),
                    content: "straße\nmaria".into(),
                    ..Default::default()
                }],
                ..Default::default()
            });
            sid
        };
        assert!(app.can_paste_as(&Target::Snippets(vec![id])));
        app.clipboard.last_text = None;
        app.use_transformed(&ctx, &Target::Snippets(vec![id]), Transform::Upper);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("STRASSE\nMARIA"));
        let s = app.store.lock_or_recover();
        assert_eq!(s.snippet(id).unwrap().1.content, "straße\nmaria");
    }

    /// With the chooser open a letter chooses, Enter takes the first (the last one used), and Esc
    /// closes; the keys never get through to anything else.
    #[test]
    fn the_chooser_is_driven_by_letters() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = add(&mut app, "Hello World");
        let target = Target::Clips(vec![id]);

        app.dialogs.transform = Some(target.clone());
        app.clipboard.last_text = None;
        frame(&mut app, &ctx, key(Key::U, Modifiers::NONE));
        assert_eq!(app.dialogs.transform, None);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("HELLO WORLD"));

        // Upper was used last: it is first now, and Enter takes it.
        app.dialogs.transform = Some(target.clone());
        app.clipboard.last_text = None;
        frame(&mut app, &ctx, key(Key::Enter, Modifiers::NONE));
        assert_eq!(app.clipboard.last_text.as_deref(), Some("HELLO WORLD"));

        app.dialogs.transform = Some(target.clone());
        app.clipboard.last_text = None;
        frame(&mut app, &ctx, key(Key::Escape, Modifiers::NONE));
        assert_eq!(app.dialogs.transform, None);
        assert_eq!(app.clipboard.last_text, None);

        // A letter that is not a transform leaves it open.
        app.dialogs.transform = Some(target);
        frame(&mut app, &ctx, key(Key::Z, Modifiers::NONE));
        assert!(app.dialogs.transform.is_some());
    }

    /// ⇧⌘A opens the chooser for the selected History item.
    #[test]
    fn the_key_opens_the_chooser_for_the_selection() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = add(&mut app, "abc");
        app.tab = crate::app::Tab::History;
        app.history.selected = Some(id);
        let both = Modifiers::SHIFT | Modifiers::COMMAND;
        frame(&mut app, &ctx, key(Key::A, both));
        assert_eq!(app.dialogs.transform, Some(Target::Clips(vec![id])));
    }

    #[test]
    fn letters_are_one_per_transform_and_are_keys() {
        let mut seen = std::collections::HashSet::new();
        for t in Transform::ALL {
            assert!(seen.insert(t.letter()), "{t:?} shares its letter");
            // Each letter is a key egui knows by name.
            assert!(egui::Key::from_name(&t.letter().to_string()).is_some());
        }
    }
}

#[cfg(test)]
mod rich_tests {
    use super::*;
    use crate::app::tests::test_app;
    use clipcraft_model::Rich;

    fn press(app: &mut ShelfApp, ctx: &egui::Context, k: Key) {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.transform_keys(ui.ctx()));
        out.textures_delta.clear();
    }

    /// In "Paste as", P pastes the text only and F with its formatting, for the one item that
    /// kept some; the keys do nothing for an item without, and Enter still takes a transform.
    #[test]
    fn the_chooser_offers_plain_text_and_formatting_for_a_formatted_item() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let (rich, plain) = {
            let mut s = app.store.lock_or_recover();
            s.add_text("no formatting".into());
            let plain = s.clips[0].id;
            s.add_text_rich(
                "Hi there".into(),
                false,
                Rich::new(Some("<b>Hi</b> there".into()), None),
            );
            (s.clips[0].id, plain)
        };
        assert_eq!(
            app.formatted_clip_of(&Target::Clips(vec![rich])),
            Some(rich)
        );
        assert_eq!(app.formatted_clip_of(&Target::Clips(vec![plain])), None);
        assert_eq!(
            app.formatted_clip_of(&Target::Clips(vec![rich, plain])),
            None
        );
        assert_eq!(app.formatted_clip_of(&Target::Snippets(vec![rich])), None);

        app.dialogs.transform = Some(Target::Clips(vec![rich]));
        app.clipboard.last_text = None;
        app.clipboard.last_rich = None;
        press(&mut app, &ctx, Key::P);
        assert_eq!(app.dialogs.transform, None);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi there"));
        assert!(app.clipboard.last_rich.is_none());

        app.dialogs.transform = Some(Target::Clips(vec![rich]));
        press(&mut app, &ctx, Key::F);
        assert!(app.clipboard.last_rich.is_some());

        // Not offered: the letters do nothing and the chooser stays open.
        app.dialogs.transform = Some(Target::Clips(vec![plain]));
        app.clipboard.last_text = None;
        press(&mut app, &ctx, Key::F);
        assert_eq!(app.clipboard.last_text, None);
        assert!(app.dialogs.transform.is_some());
    }
}
