//! Settings → Pop-up.

use super::controls::*;
use crate::i18n::{t, tf};
use crate::store;
use crate::theme as th;
use crate::widgets::{self as w, Kind, checkbox, segmented};
use eframe::egui;

/// Picture sizes in the pop-up list (height in points), by name instead of a pixel field.
pub(super) const PICTURE_HEIGHTS: [(u32, &str); 3] = [(28, "Small"), (40, "Medium"), (72, "Large")];

/// Settings → Pop-up. Returns true when "Show keyboard shortcuts" was pressed.
pub(super) fn popup_settings(ui: &mut egui::Ui, st: &mut store::Settings) -> bool {
    use store::{Highlight, PopupPosition};
    anchored(ui, crate::tours::SettingKey::PopupPosition, |ui| {
        group(ui, "Position");
        named(ui, "Position", |ui| {
            pick(
                ui,
                &mut st.popup_position,
                &[
                    (PopupPosition::Cursor, "At the pointer"),
                    (
                        PopupPosition::MenuIcon,
                        th::per_os("Under the menu-bar icon", "Under the tray icon"),
                    ),
                    (PopupPosition::ScreenCenter, "In the middle of the screen"),
                    (PopupPosition::LastPosition, "Where it was last time"),
                ],
                240.0,
            )
        });
    });
    note(
        ui,
        "The middle of the screen means the screen the pointer is on.",
    );
    note(
        ui,
        "Whether the shortcut opens the pop-up or the full window, and how search works, are set in General.",
    );

    group(ui, "Items");
    row(ui, "Highlight matches", |ui| {
        segmented(
            ui,
            &mut st.highlight,
            &[
                (Highlight::Color, "Color"),
                (Highlight::Underline, "Underline"),
                (Highlight::Off, "Off"),
            ],
        );
    });
    row(ui, "Pictures in the list", |ui| {
        // A height set before the sizes had names stays as it is until another is picked.
        let custom = tf("Custom ({} px)", &[&st.popup_image_height]);
        let mut opts: Vec<(u32, &str)> = PICTURE_HEIGHTS.to_vec();
        if !PICTURE_HEIGHTS
            .iter()
            .any(|(h, _)| *h == st.popup_image_height)
        {
            opts.push((st.popup_image_height, &custom));
        }
        segmented(ui, &mut st.popup_image_height, &opts);
    });
    checkbox(
        ui,
        &mut st.popup_app_icons,
        "The icon of the app each item came from, in the pop-up and in History",
        None,
    );
    checkbox(
        ui,
        &mut st.popup_color_swatch,
        "A color swatch for color codes like #4078FF",
        None,
    );

    anchored(ui, crate::tours::SettingKey::PopupShow, |ui| {
        group(ui, "Show");
        // The key that toggles it is the keymap's (it can be changed in Shortcuts).
        let preview_keys =
            crate::keymap::shown("popup.preview").map(|k| crate::i18n::tf("Shortcut: {}", &[&k]));
        checkbox(
            ui,
            &mut st.popup_preview,
            "Preview panel with details",
            preview_keys.as_deref(),
        );
        checkbox(
            ui,
            &mut st.popup_show_search,
            "Search field (when off, just start typing)",
            None,
        );
        checkbox(
            ui,
            &mut st.popup_show_footer,
            "Footer with Clear history and Settings",
            None,
        );
    });

    group(ui, "Snippet description");
    row(ui, "Open it beside the list after", |ui| {
        // A value from a hand-edited file shows as itself (kept until another is picked).
        let values = with_current(&[0u32, 1, 2, 3, 5], st.popup_desc_secs);
        let labels: Vec<(u32, String)> = values
            .into_iter()
            .map(|n| {
                (
                    n,
                    if n == 0 {
                        t("Never").to_string()
                    } else {
                        tf("{} s", &[&n])
                    },
                )
            })
            .collect();
        let opts: Vec<(u32, &str)> = labels.iter().map(|(n, s)| (*n, s.as_str())).collect();
        pick(ui, &mut st.popup_desc_secs, &opts, 120.0);
        note(
            ui,
            "When you rest on a snippet that has a description, a side panel opens with it and closes again when you move on. With the preview panel on, the description is there right away.",
        );
    });

    // The pop-up's keys are in the one list under Shortcuts (#32), with Enter as Paste or Copy
    // by "Paste automatically"; written once there rather than repeated here.
    group(ui, "Keys in the pop-up");
    let show = w::button_icon(
        ui,
        Kind::Secondary,
        Some(crate::icons::Icon::Keyboard),
        "Show keyboard shortcuts",
    )
    .clicked();
    note(
        ui,
        "Every key of the pop-up is in the keyboard shortcuts list.",
    );
    show
}
