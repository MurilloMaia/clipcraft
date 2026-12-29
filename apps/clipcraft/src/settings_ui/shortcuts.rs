//! Settings → Shortcuts.

use super::controls::*;
use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::store;
use crate::theme::{self as th, Step, tok};
use crate::tour_ui::TourAnchor;
use crate::widgets::checkbox;
use eframe::egui::{self, RichText};

impl ShelfApp {
    /// The box that records one of the six shortcuts that work from any app (Settings → General
    /// has "Open ClipCraft"). Keys that another shortcut already has are not taken here: the
    /// question for a clash is on the Shortcuts page.
    pub(super) fn shortcut_field(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut store::Settings,
        action: HotAction,
    ) {
        let mut value = action.setting(st).clone();
        let recorded = ui.scope(|ui| {
            self.recorder.record_field(
                ui,
                crate::shortcuts::RecKey::Action(action),
                &mut value,
                230.0,
            )
        });
        let _ = recorded
            .response
            .tour_anchor(crate::tour_ui::Anchor::ShortcutField(action));
        if recorded.inner {
            let km = crate::keymap::build(st);
            let id = match action {
                HotAction::History => "global.history",
                HotAction::Snippets => "global.snippets",
                HotAction::Secrets => "global.secrets",
                HotAction::Clear => "global.clear",
                HotAction::Settings => "global.settings",
                HotAction::QueueNext => "global.queue_next",
            };
            let taken = clipcraft_keymap::Chord::parse(&value, km.os())
                .map(|c| (km.uses(id, &c), c))
                .filter(|(report, c)| {
                    !report.clashes.is_empty() && km.chords(id).first() != Some(c)
                });
            if let Some((report, chord)) = taken {
                self.keys.editor.general_clash =
                    Some(super::keymap_page::clash_sentence(&report, &chord, km.os()));
                return;
            }
            self.keys.editor.general_clash = None;
            *action.setting(st) = value;
            self.tours
                .observe(crate::tours::TourEvent::ShortcutRecorded(
                    crate::shortcuts::RecKey::Action(action),
                ));
        }
    }

    pub(super) fn shortcuts(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        // Every shortcut that can be changed, with its clashes and its Undo (#366).
        self.keymap_editor(ui, st);
        note_text(
            ui,
            &tf(
                "“Paste next, one by one” works only while you paste items one by one ({} in History or the pop-up). The rest of the time its keys stay free for other apps.",
                &[&crate::keymap::key_or_none("queue.start")],
            ),
        );

        group(ui, "Moving through the list");
        if crate::keymap::os() == clipcraft_keymap::Os::Mac {
            note_text(
                ui,
                &tf(
                    "With the pop-up open, press the shortcut again to go to the next item. Add ⇧ to go back (⌥ if the shortcut already has ⇧). {} and {} move down and up in every list.",
                    &[
                        &crate::keymap::second_or_none("list.down"),
                        &crate::keymap::second_or_none("list.up"),
                    ],
                ),
            );
        } else {
            note(
                ui,
                "With the pop-up open, press the shortcut again to go to the next item. Add Shift to go back (Alt if the shortcut already has Shift).",
            );
        }
        checkbox(
            ui,
            &mut st.paste_on_release,
            "Paste when I let go of the shortcut keys",
            None,
        );
        note(
            ui,
            "Off by default. After the shortcut has moved to an item, letting go of its modifier keys pastes that item, so opening the pop-up with a quick tap never pastes. Needs a shortcut with ⌘, ⌃, ⌥ or ⇧. Does not work where the system doesn't tell which keys are down (Wayland).",
        );
        checkbox(ui, &mut st.vim_keys, "Vim keys in lists (j k h l)", None);
        note(
            ui,
            "Off by default. j and k move down and up, h and l go to the previous or next list. They only work while no text field has the keys: never in the search box, and in the pop-up with its search field hidden only while nothing is typed.",
        );

        // What ⌥ and ⇧ do while an item is chosen.
        group(ui, "While choosing an item");
        checkbox(
            ui,
            &mut st.alt_deletes,
            th::per_os(
                "Hold ⌥ Option to delete it from the history",
                "Hold Alt to delete it from the history",
            ),
            None,
        );
        checkbox(
            ui,
            &mut st.shift_paste_deletes,
            "Hold ⇧ Shift to paste it and then delete it",
            None,
        );
        note(
            ui,
            th::per_os(
                "Works with Return and clicks in the window (Shift with a double-click).",
                "Works with Enter and clicks in the window (Shift with a double-click).",
            ),
        );
        // ⇧⏎ was "Paste as plain text" (#220); say where that went (#326).
        if st.shift_paste_deletes {
            note_text(
                ui,
                &tf(
                    "{} then pastes and deletes, not as plain text. To paste as plain text, use More actions or {}, then P.",
                    &[
                        &crate::keymap::key_or_none("history.paste_delete"),
                        &crate::keymap::key_or_none("paste.as"),
                    ],
                ),
            );
        }

        group(ui, "Discover them");
        note(
            ui,
            th::per_os(
                "Hold ⌘ on any screen, in the pop-up or in a dialog:",
                "Hold Ctrl on any screen, in the pop-up or in a dialog:",
            ),
        );
        checkbox(
            ui,
            &mut st.shortcut_badges,
            "Show each action's shortcut as a badge on its button",
            None,
        );
        checkbox(
            ui,
            &mut st.shortcut_card,
            "Show a strip at the bottom listing the screen's shortcuts",
            None,
        );
        note(
            ui,
            "The strip is part of the window: it never opens over other windows or dialogs.",
        );

        // How an item is used, the same on every screen (`04-07`, FEATURES §5 and §14).
        group(ui, "Using an item");
        note(
            ui,
            th::per_os(
                "The same everywhere: window, pop-up, menu-bar menu, and a folder's or snippet's own shortcut.",
                "The same everywhere: window, pop-up, tray menu, and a folder's or snippet's own shortcut.",
            ),
        );
        ui.add_space(4.0);
        let keys_and_what = |ui: &mut egui::Ui, keys: &str, what: &str| {
            let pal = th::pal(ui.ctx());
            // Level with the label beside it, which `row` centres on a control's height.
            ui.add_space((tok::CONTROL_H - Step::Body.line_height()) / 2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(keys)
                        .font(body_font(ui))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            note(ui, what);
            ui.add_space(4.0);
        };
        row(
            ui,
            crate::app::enter_label(crate::app::pastes_on_choosing(st.auto_paste)),
            |ui| {
                keys_and_what(
                    ui,
                    &tf(
                        "{} · double-click · a click in the pop-up or the menu · {} · its own shortcut",
                        &[
                            &crate::keymap::key_or_none("list.use"),
                            &crate::keymap::quick_or_none(),
                        ],
                    ),
                    if crate::platform::PASTES {
                        "Copies, and pastes if “Paste automatically” is on. The Paste button always pastes."
                    } else {
                        "Copies. Press ⌘V to paste."
                    },
                );
            },
        );
        row(ui, "Copy only", |ui| {
            keys_and_what(
                ui,
                &tf(
                    "{} · the Copy only button · Copy only in the right-click menu",
                    &[&crate::keymap::key_or_none("list.copy_only")],
                ),
                "Copies without pasting.",
            );
        });
        row(ui, "Pick several items", |ui| {
            keys_and_what(
                ui,
                &tf(
                    th::per_os(
                        "⇧-click · ⌘-click · {} · {}",
                        "Shift-click · Ctrl-click · {} · {}",
                    ),
                    &[
                        &crate::keymap::pair_or_none("list.range_up", "list.range_down"),
                        &crate::keymap::key_or_none("list.toggle"),
                    ],
                ),
                "Picks history items or snippets to paste together, in the order you pick them. Esc clears the picks.",
            );
        });
        row(ui, "Open a folder", |ui| {
            keys_and_what(
                ui,
                t("the folder's shortcut"),
                "Opens what “Shortcut opens” says (pop-up or window), on that folder.",
            );
        });
        row(ui, "While choosing", |ui| {
            keys_and_what(
                ui,
                t(th::per_os(
                    "hold ⌥ Option · hold ⇧ Shift",
                    "hold Alt · hold Shift",
                )),
                "In the window, the first deletes the item from the history; the second pastes it and then deletes it. Turn them on under “While choosing an item”, above.",
            );
        });

        // The read-only "Keyboard shortcuts" list (every key in the window and the pop-up).
        ui.add_space(16.0);
        note(
            ui,
            "Every key in ClipCraft as it is now, by screen. The ones that can be changed are in the list above.",
        );
        crate::keys::shortcut_reference(
            ui,
            crate::app::pastes_on_choosing(st.auto_paste),
            st.shift_paste_deletes,
        );
    }
}
