//! What each settings tour puts back (§4.5): its fields, `put_back_fields`, and the
//! `putback:` screenshot hook.

use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::sync::LockExt;
use crate::tours::{SettingField, Tour, TourId};
use eframe::egui;

// ------------------------------------------------------------------ put-back lists (§4.5)

/// A put-back line over the stored fields `[a, b, …]` of `Settings`: changed when any of them
/// differs, restored by copying exactly those.
macro_rules! field {
    ($label:expr, [$($f:ident),+], $value:expr) => {
        SettingField {
            label: $label,
            value: $value,
            changed: |a, b| $(a.$f != b.$f)||+,
            restore: |to, from| {
                $(to.$f.clone_from(&from.$f);)+
            },
        }
    };
}

fn on_off(on: bool) -> String {
    if on {
        t("On").to_string()
    } else {
        t("Off").to_string()
    }
}

fn shortcut(keys: &str) -> String {
    if keys.is_empty() {
        t("None").to_string()
    } else {
        crate::views::hotkey_keys(keys).join(" ")
    }
}

pub(super) static APPEARANCE_FIELDS: [SettingField; 6] = [
    field!(|| t("Theme"), [theme, color_theme], |s| {
        crate::settings_ui::ThemeCard::of(s.theme, s.color_theme)
            .name()
            .to_string()
    }),
    field!(|| t("Accent color"), [accent], |s| s
        .accent
        .name()
        .to_string()),
    field!(|| t("Language"), [language], |s| s
        .language
        .label()
        .to_string()),
    field!(|| t("Interface size"), [ui_scale], |s| {
        let named = [
            (0.9, "Small"),
            (1.0, "Normal"),
            (1.15, "Large"),
            (1.3, "Larger"),
        ];
        named
            .iter()
            .find(|(v, _)| (s.ui_scale - v).abs() < 0.02)
            .map_or_else(
                || format!("{:.0} %", s.ui_scale * 100.0),
                |(_, name)| t(name).to_string(),
            )
    }),
    field!(|| t("Density"), [density], |s| {
        use crate::theme::Density;
        t(match s.density {
            Density::Compact => "Compact",
            Density::Comfortable => "Comfortable",
            Density::Spacious => "Spacious",
        })
        .to_string()
    }),
    field!(|| t("Reduce motion"), [reduce_motion], |s| on_off(
        s.reduce_motion
    )),
];

static SHORTCUTS_FIELDS: [SettingField; 6] = [
    field!(|| HotAction::History.label(), [hotkey_history], |s| {
        shortcut(&s.hotkey_history)
    }),
    field!(|| HotAction::Snippets.label(), [hotkey_snippets], |s| {
        shortcut(&s.hotkey_snippets)
    }),
    field!(|| HotAction::Secrets.label(), [hotkey_secrets], |s| {
        shortcut(&s.hotkey_secrets)
    }),
    field!(|| HotAction::Clear.label(), [hotkey_clear], |s| shortcut(
        &s.hotkey_clear
    )),
    field!(|| HotAction::Settings.label(), [hotkey_settings], |s| {
        shortcut(&s.hotkey_settings)
    }),
    field!(|| HotAction::QueueNext.label(), [hotkey_queue], |s| {
        shortcut(&s.hotkey_queue)
    }),
];

static POPUP_OPTIONS_FIELDS: [SettingField; 9] = [
    field!(|| t("Position"), [popup_position], |s| {
        use crate::store::PopupPosition;
        match s.popup_position {
            PopupPosition::Cursor => t("At the pointer"),
            PopupPosition::MenuIcon => t(crate::theme::per_os(
                "Under the menu-bar icon",
                "Under the tray icon",
            )),
            PopupPosition::ScreenCenter => t("In the middle of the screen"),
            PopupPosition::LastPosition => t("Where it was last time"),
        }
        .to_string()
    }),
    field!(|| t("Preview panel"), [popup_preview], |s| on_off(
        s.popup_preview
    )),
    field!(|| t("Search field"), [popup_show_search], |s| {
        on_off(s.popup_show_search)
    }),
    field!(|| t("Footer"), [popup_show_footer], |s| on_off(
        s.popup_show_footer
    )),
    field!(|| t("App icons"), [popup_app_icons], |s| on_off(
        s.popup_app_icons
    )),
    field!(|| t("Color swatches"), [popup_color_swatch], |s| {
        on_off(s.popup_color_swatch)
    }),
    field!(|| t("Pictures in the list"), [popup_image_height], |s| {
        tf("{} px", &[&s.popup_image_height])
    }),
    field!(|| t("Snippet description"), [popup_desc_secs], |s| {
        if s.popup_desc_secs == 0 {
            t("Never").to_string()
        } else {
            tf("{} s", &[&s.popup_desc_secs])
        }
    }),
    field!(|| t("Shortcut opens"), [open_mode], |s| {
        t(match s.open_mode {
            crate::store::OpenMode::Popup => "The quick pop-up",
            crate::store::OpenMode::Window => "The full ClipCraft window",
        })
        .to_string()
    }),
];

static TYPES_FIELDS: [SettingField; 9] = [
    field!(|| t("Save text"), [save_text], |s| on_off(s.save_text)),
    field!(|| t("Save pictures"), [save_images], |s| on_off(
        s.save_images
    )),
    field!(|| t("Save files"), [save_files], |s| on_off(s.save_files)),
    field!(|| t("Marked confidential"), [confidential], |s| {
        use crate::store::ConfidentialAction;
        t(match s.confidential {
            ConfidentialAction::Temporary => "Keep it as temporary",
            ConfidentialAction::Ignore => "Don't save it",
            ConfidentialAction::Record => "Save it like anything else",
        })
        .to_string()
    }),
    field!(|| t("Copies from other devices"), [ignore_remote], |s| {
        if s.ignore_remote {
            t("Not saved").to_string()
        } else {
            t("Saved").to_string()
        }
    }),
    field!(|| t("Spot code"), [code_auto_detect], |s| on_off(
        s.code_auto_detect
    )),
    field!(|| t("Default language"), [code_default_lang], |s| {
        s.code_default_lang.map_or_else(
            || t("Detect automatically").to_string(),
            |l| l.name().to_string(),
        )
    }),
    field!(|| t("Indent with"), [code_indent], |s| tf(
        "{} spaces",
        &[&s.code_indent]
    )),
    field!(
        || t("Format automatically"),
        [code_format_on_convert],
        |s| { on_off(s.code_format_on_convert) }
    ),
];

static ORDER_FIELDS: [SettingField; 3] = [
    field!(|| t("Sort history by"), [sort_by], |s| {
        use crate::store::SortBy;
        t(match s.sort_by {
            SortBy::LastUsed => "Last used",
            SortBy::Copied => "Time copied",
            SortBy::MostUsed => "Most used",
        })
        .to_string()
    }),
    field!(|| t("Save it again"), [save_duplicates], |s| on_off(
        s.save_duplicates
    )),
    field!(
        || t("Replace the previous entry"),
        [replace_duplicate],
        |s| { on_off(s.replace_duplicate) }
    ),
];

static MENU_FIELDS: [SettingField; 14] = [
    field!(|| t("Style"), [tray_icon_style, tray_icon_mark], |s| {
        let mark = s.effective_tray_icon_mark(crate::tray::default_mark());
        let name = crate::settings_ui::tray_icon_mark_name(mark);
        t(name).to_string()
    }),
    field!(|| t("Items shown at the top level"), [tray_inline], |s| {
        s.tray_inline.to_string()
    }),
    field!(|| t("Items per folder"), [group_size], |s| s
        .group_size
        .to_string()),
    field!(|| t("Characters shown per item"), [title_length], |s| {
        s.title_length.to_string()
    }),
    field!(|| t("Number the items"), [show_numbers], |s| on_off(
        s.show_numbers
    )),
    field!(|| t("Start numbering at 0"), [numbers_from_zero], |s| {
        on_off(s.numbers_from_zero)
    }),
    field!(
        || t("Number keys as shortcuts"),
        [tray_number_shortcuts],
        |s| { on_off(s.tray_number_shortcuts) }
    ),
    field!(|| t("Show snippet folders"), [tray_show_snippets], |s| {
        on_off(s.tray_show_snippets)
    }),
    field!(
        || t("Show snippets above the history"),
        [snippets_above_history],
        |s| { on_off(s.snippets_above_history) }
    ),
    field!(|| t("Clear history in the menu"), [tray_clear_item], |s| {
        on_off(s.tray_clear_item)
    }),
    field!(|| t("Icons in the menu"), [tray_show_icons], |s| on_off(
        s.tray_show_icons
    )),
    field!(|| t("Pictures in the menu"), [tray_show_images], |s| {
        on_off(s.tray_show_images)
    }),
    field!(|| t("Picture size"), [tray_image_w, tray_image_h], |s| {
        format!("{} × {}", s.tray_image_w, s.tray_image_h)
    }),
    field!(|| t("Color swatches"), [tray_color_preview], |s| {
        on_off(s.tray_color_preview)
    }),
];

/// The settings a tour's own steps can touch, which its last step offers to put back (§4.5):
/// none for a tour that changes no setting. Never `max_history`, `clear_on_quit`,
/// `clear_every`, `max_age_days` or anything else that already deleted data.
pub fn put_back_fields(id: TourId) -> &'static [SettingField] {
    match id {
        TourId::Appearance => &APPEARANCE_FIELDS,
        TourId::Shortcuts => &SHORTCUTS_FIELDS,
        TourId::PopupOptions => &POPUP_OPTIONS_FIELDS,
        TourId::Types => &TYPES_FIELDS,
        TourId::Order => &ORDER_FIELDS,
        TourId::Menu => &MENU_FIELDS,
        _ => &[],
    }
}

impl ShelfApp {
    /// `CLIPCRAFT_OPEN_TOUR=putback:<tour>` (§9.1): the tour's last step, with two of its own
    /// settings changed since it started, so the put-back card shows. Check pictures only: the
    /// store is the sample one.
    pub(crate) fn putback_hook(&mut self, ctx: &egui::Context, tour: &'static Tour) {
        if put_back_fields(tour.id).is_empty() {
            eprintln!(
                "CLIPCRAFT_OPEN_TOUR: \"{}\" changes no settings",
                tour.key()
            );
            return;
        }
        self.open_tour_at(ctx, tour, tour.steps.len() - 1, None);
        let mut s = self.real_store().lock_or_recover();
        let st = &mut s.settings;
        match tour.id {
            TourId::Appearance => {
                crate::settings_ui::ThemeCard::Forest.apply(st);
                st.reduce_motion = !st.reduce_motion;
            }
            TourId::Shortcuts => {
                st.hotkey_history = "Ctrl+Shift+H".into();
                st.hotkey_snippets = "Ctrl+Shift+J".into();
            }
            TourId::PopupOptions => {
                st.popup_preview = !st.popup_preview;
                st.open_mode = match st.open_mode {
                    crate::store::OpenMode::Popup => crate::store::OpenMode::Window,
                    crate::store::OpenMode::Window => crate::store::OpenMode::Popup,
                };
            }
            TourId::Types => {
                st.save_images = !st.save_images;
                st.code_auto_detect = !st.code_auto_detect;
            }
            TourId::Order => {
                st.sort_by = match st.sort_by {
                    crate::store::SortBy::MostUsed => crate::store::SortBy::Copied,
                    _ => crate::store::SortBy::MostUsed,
                };
                st.save_duplicates = !st.save_duplicates;
            }
            TourId::Menu => {
                st.tray_show_snippets = !st.tray_show_snippets;
                st.tray_inline += 5;
            }
            _ => {}
        }
    }
}
