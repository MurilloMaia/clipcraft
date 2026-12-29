//! Settings → Pasting: what happens when an item is chosen (paste automatically, hiding the window),
//! the formatting, several items at once and snippets.

use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::tf;
use crate::store;
use crate::views::paste_permission_row;
use crate::widgets::checkbox;
use eframe::egui;

impl ShelfApp {
    pub(super) fn pasting(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        group(ui, "After choosing an item");
        // An edition that cannot paste has nothing to switch on (#475).
        if crate::platform::PASTES {
            checkbox(
                ui,
                &mut st.auto_paste,
                "Paste automatically after choosing an item",
                None,
            );
            if cfg!(target_os = "macos") && st.auto_paste {
                nested(ui, true, paste_permission_row);
            }
        }
        checkbox(
            ui,
            &mut st.hide_after_use,
            "Hide the window after choosing",
            None,
        );

        formatting(ui, st);

        group(ui, "Several items at once");
        row(ui, "Between items pasted together", |ui| {
            let opts: Vec<(clipcraft_selection::JoinSeparator, &str)> =
                clipcraft_selection::JoinSeparator::ALL
                    .iter()
                    .map(|s| (*s, s.label()))
                    .collect();
            pick(ui, &mut st.join_separator, &opts, 180.0);
            note(
                ui,
                "When you pick several history items or snippets with Shift-click or ⌘-click (Ctrl-click), they are pasted in the order you picked them, with this between them.",
            );
        });

        group(ui, "Snippets");
        if crate::platform::PASTES {
            checkbox(
                ui,
                &mut st.snippet_cursor,
                "Move the cursor to {cursor} after pasting a snippet",
                Some(
                    "After the paste, ClipCraft presses the left arrow to put the cursor back where the snippet has {cursor}. It needs the same permission as pasting for you, and a few apps ignore it. Off: the cursor stays at the end.",
                ),
            );
        }
        // No selection is read in the store edition (#475).
        if !cfg!(feature = "app-store") {
            checkbox(
                ui,
                &mut st.snippet_selection_copy,
                "For {selection}, press copy in the app when it shares no selection",
                Some(
                    "Off: {selection} uses only what the system shares with ClipCraft (Accessibility on macOS, UI Automation on Windows, the primary selection on Linux), and no key is pressed. On: when that finds nothing, ClipCraft steps aside, presses ⌘C (Ctrl+C) in the app in front, reads the copy and puts your clipboard back. It uses the clipboard for a moment, and does not run while a picture or files are on it. On Windows and Linux, Ctrl+C in a terminal can stop the running command instead of copying.",
                ),
            );
        }
    }
}

/// Pasting → Formatting: the formatting kept beside the text (#220), and whether Enter pastes it.
pub(super) fn formatting(ui: &mut egui::Ui, st: &mut store::Settings) {
    group(ui, "Formatting");
    checkbox(
        ui,
        &mut st.keep_formatting,
        "Keep the formatting of copied text (bold, links, tables)",
        None,
    );
    ui.add_enabled_ui(st.keep_formatting, |ui| {
        checkbox(
            ui,
            &mut st.paste_formatting,
            "Paste with the formatting",
            None,
        );
    });
    note(
        ui,
        "It is kept beside the plain text, which is what the list and the search use, and only put back on the clipboard: ClipCraft never shows it or loads anything it points to. Temporary items never keep it.",
    );
    if st.shift_paste_deletes {
        note_text(
            ui,
            &tf(
                "With this off, Enter pastes the text only. “Paste as plain text” and “Paste with formatting” in More actions, or P and F after “Paste as…”, always do what they say. {} pastes and deletes while that is on in Shortcuts.",
                &[&crate::keymap::key_or_none("history.paste_delete")],
            ),
        );
    } else {
        note_text(
            ui,
            &tf(
                "With this off, Enter pastes the text only. “Paste as plain text” ({}) and “Paste with formatting” in More actions always do what they say.",
                &[&crate::keymap::key_or_none("history.paste_plain")],
            ),
        );
    }
}
