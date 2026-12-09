//! Settings → Menu bar (Tray menu outside macOS), with the menu-bar mark drop-down.

use super::controls::*;
use crate::i18n::t;
use crate::store::{self, TrayIconMark};
use crate::theme as th;
use crate::widgets::{self as w, StatusKind, checkbox};
use eframe::egui::{self, vec2};

/// Settings → Menu bar (Tray menu outside macOS).
pub(super) fn menu(ui: &mut egui::Ui, st: &mut store::Settings, tray_error: Option<&str>) {
    anchored(ui, crate::tours::SettingKey::TrayIcon, |ui| {
        group(ui, "Icon");
        checkbox(
            ui,
            &mut st.show_tray,
            "Show the icon with a quick menu",
            None,
        );
        ui.add_enabled_ui(st.show_tray, |ui| {
            row(ui, "Style", |ui| {
                let mut mark = st.effective_tray_icon_mark(crate::tray::default_mark());
                if tray_icon_picker(ui, &mut mark) {
                    st.set_tray_icon_mark(mark, crate::tray::default_mark());
                }
            });
        });
    });
    if let Some(e) = tray_error {
        w::status(ui, StatusKind::Danger, e);
    }

    group(ui, "When a copy is saved");
    ui.add_enabled_ui(st.show_tray, |ui| {
        checkbox(
            ui,
            &mut st.blink_on_copy,
            "Blink the icon when a copy is saved",
            None,
        );
    });
    checkbox(
        ui,
        &mut st.sound_on_copy,
        "Play a sound when a copy is saved",
        None,
    );
    note(
        ui,
        "Both are off by default. A copy that is left out (an excluded app, a pattern, saving paused) dims the icon instead and plays no sound. Nothing appears on screen. With Reduce motion the blink is one short, steady change.",
    );

    anchored(ui, crate::tours::SettingKey::TrayItems, |ui| {
        group(ui, "Items");
        row(ui, "Items shown at the top level", |ui| {
            number(ui, &mut st.tray_inline, 0..=50, "items");
            note(
                ui,
                "The rest is grouped into folders. Set to 0 to group everything into folders.",
            );
        });
        row(ui, "Items per folder", |ui| {
            number(ui, &mut st.group_size, 5..=100, "items");
        });
    });
    row(ui, "Characters shown per item", |ui| {
        number(ui, &mut st.title_length, 10..=200, "");
    });

    group(ui, "Menu items");
    checkbox(
        ui,
        &mut st.tray_show_icons,
        "Show icons for pinned and temporary items",
        None,
    );
    checkbox(ui, &mut st.show_numbers, "Number the items", None);
    nested(ui, st.show_numbers, |ui| {
        checkbox(ui, &mut st.numbers_from_zero, "Start numbering at 0", None)
    });
    checkbox(
        ui,
        &mut st.tray_number_shortcuts,
        th::per_os(
            "Use number keys as shortcuts (⌘ + number)",
            "Use number keys as shortcuts (Ctrl + number)",
        ),
        None,
    );
    anchored(ui, crate::tours::SettingKey::TraySnippets, |ui| {
        checkbox(ui, &mut st.tray_show_snippets, "Show snippet folders", None);
        nested(ui, st.tray_show_snippets, |ui| {
            checkbox(
                ui,
                &mut st.snippets_above_history,
                "Show snippets above the history",
                None,
            )
        })
    });
    note(ui, "Secrets always show with a lock and their name only.");

    group(ui, "Clear history");
    checkbox(
        ui,
        &mut st.tray_clear_item,
        "Add a menu item to clear the history",
        None,
    );
    checkbox(
        ui,
        &mut st.confirm_clear,
        "Ask before clearing the history",
        None,
    );

    group(ui, "Previews");
    checkbox(ui, &mut st.tray_show_images, "Show pictures", None);
    ui.add_enabled_ui(st.tray_show_images, |ui| {
        row(ui, "Picture size", |ui| {
            ui.horizontal(|ui| {
                th::field_scope(ui, |ui| {
                    ui.spacing_mut().interact_size.x = 64.0;
                    w::name_control(
                        ui.add(
                            egui::DragValue::new(&mut st.tray_image_w)
                                .range(16..=300)
                                .suffix(" px"),
                        ),
                        Some(t("Picture width")),
                    );
                    unit_label(ui, "×");
                    w::name_control(
                        ui.add(
                            egui::DragValue::new(&mut st.tray_image_h)
                                .range(8..=200)
                                .suffix(" px"),
                        ),
                        Some(t("Picture height")),
                    );
                });
            });
            if cfg!(target_os = "macos") {
                note(ui, "macOS shows menu pictures at most 18 points tall.");
            }
        });
    });
    checkbox(
        ui,
        &mut st.tray_color_preview,
        "Show a color swatch for color codes like #4078FF",
        None,
    );
}

/// The menu-bar mark drop-down (#344): every choice shows its mark beside its name, with a tick
/// on the chosen one (as the other drop-downs), so the choice isn't shown by colour alone.
pub(super) fn tray_icon_picker(ui: &mut egui::Ui, mark: &mut TrayIconMark) -> bool {
    let mut changed = false;
    let options = TrayIconMark::ALL;
    let pal = th::pal(ui.ctx());
    // The monochrome marks are masks the picker tints with the text colour; the colour app
    // icon is drawn as it is.
    let tint = |mark: TrayIconMark| {
        if mark == TrayIconMark::AppIcon {
            egui::Color32::WHITE
        } else {
            pal.text_primary
        }
    };
    let selected_texture = crate::tray::mark_texture(ui.ctx(), *mark);
    let selected = (
        egui::Image::new((selected_texture.id(), vec2(20.0, 20.0))).tint(tint(*mark)),
        t(tray_icon_mark_name(*mark)).to_string(),
    );
    th::field_scope(ui, |ui| {
        if crate::hooks::is_set("CLIPCRAFT_OPEN_TRAY_ICON_STYLE") {
            let picker_id = ui.make_persistent_id(egui::IdSalt::new("tray-icon-style"));
            egui::Popup::open_id(ui.ctx(), picker_id.with("popup"));
        }
        let picker = egui::ComboBox::from_id_salt("tray-icon-style")
            .selected_text(selected)
            .width(ui.available_width())
            .height(320.0)
            .icon(w::select_chevron)
            .show_ui(ui, |ui| {
                for option in options {
                    let texture = crate::tray::mark_texture(ui.ctx(), option);
                    let flags = w::MenuFlags {
                        checked: Some(*mark == option),
                        ..Default::default()
                    };
                    let name = tray_icon_mark_name(option);
                    let item = w::menu_item_image(ui, texture.id(), tint(option), name, flags);
                    if item.clicked() {
                        changed = *mark != option;
                        *mark = option;
                        ui.close();
                    }
                }
            });
        w::name_control(picker.response, Some(t("Style")))
    });
    changed
}

pub(crate) fn tray_icon_mark_name(mark: TrayIconMark) -> &'static str {
    match mark {
        TrayIconMark::AppIcon => "ClipCraft icon",
        TrayIconMark::AppMark => "ClipCraft icon (monochrome)",
        TrayIconMark::ClipboardLines => "Lined clipboard",
        TrayIconMark::ClipboardPlain => "Detailed clipboard",
        TrayIconMark::ClipboardCheck => "Checked clipboard",
        TrayIconMark::Stack => "Page stack",
        TrayIconMark::Bookmark => "Bookmark",
        TrayIconMark::PaperClip => "Paper clip",
        TrayIconMark::Scissors => "Scissors",
        TrayIconMark::TabsFilled => "Filled page stack",
    }
}
