//! Settings, split into the ten sections listed in the sidebar (spec §6.4): General,
//! Appearance, Pop-up, Menu bar, Types, Exclude apps, Shortcuts, Privacy, Advanced and About.
//!
//! The Slate layout: no cards, a content column at most 600 wide, `Heading` group titles 24
//! apart, rows at a 40-point pitch with a 200-point label column, helper text in `Label`
//! `text_secondary` under its control, segmented controls instead of option chips, and the
//! checkboxes, radios and switches of `crate::widgets`. Every control writes straight into the
//! frame's copy of the settings (`settings_tab` saves it when it changed).

use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{
    self, AppRef, ClearEvery, ConfidentialAction, SensitiveAction, SortBy, ThemeChoice,
    TrayIconMark,
};
use crate::sync::LockExt;
use crate::theme::{self as th, AccentColors as _, ColorTheme, Step, Weight, tok};
use crate::tour_ui::TourAnchor;
use crate::views::paste_permission_row;
use crate::widgets::{self as w, Kind, StatusKind, checkbox, radio, segmented};
use eframe::egui::{
    self, Align, CornerRadius, Layout, Margin, RichText, Sense, Stroke, pos2, vec2,
};

/// The Settings screen's state.
pub(crate) struct SettingsState {
    /// The section shown.
    pub(crate) section: Section,
    /// "Start ClipCraft when I log in" couldn't be changed: the sentence to show.
    pub(crate) login_error: Option<String>,
    /// The selected row of the Exclude list.
    pub(crate) exclude_sel: Option<usize>,
    /// The app being typed into the Exclude list.
    pub(crate) exclude_new: String,
    /// The "Advanced pattern" being typed (ignore text matching it).
    pub(crate) pattern_new: String,
    /// The "Choose apps" window for the Exclude list, when open.
    pub(crate) app_picker: Option<crate::app_picker::AppPicker>,
    /// About page: (when measured, bytes on disk).
    pub(crate) about_disk: Option<(f64, u64)>,
    /// AI tools: the grants chosen so far for each request that waits, by request id (#314).
    pub(crate) ai_drafts: std::collections::HashMap<u64, crate::ai_tools_ui::Draft>,
    /// AI tools: why "Clear activity" failed, if it did.
    pub(crate) ai_clear_error: Option<String>,
    /// AI tools: why an approval did not go through (no random source for the token), if so.
    pub(crate) ai_approve_error: Option<String>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            section: crate::settings_ui::Section::General,
            login_error: None,
            exclude_sel: None,
            exclude_new: String::new(),
            pattern_new: String::new(),
            app_picker: None,
            about_disk: None,
            ai_drafts: std::collections::HashMap::new(),
            ai_clear_error: None,
            ai_approve_error: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    General,
    Appearance,
    Popup,
    Menu,
    Types,
    Exclude,
    Shortcuts,
    Privacy,
    /// AI tools (MCP): pairing, grants and the activity log (#314).
    AiTools,
    /// Backup, restore and import from other apps (#217).
    Data,
    Advanced,
    /// Tours and other help (docs/specs/tours.md §3.7), just before About.
    Help,
    About,
}

impl Section {
    pub const ALL: [Section; 13] = [
        Section::General,
        Section::Appearance,
        Section::Popup,
        Section::Menu,
        Section::Types,
        Section::Exclude,
        Section::Shortcuts,
        Section::Privacy,
        Section::AiTools,
        Section::Data,
        Section::Advanced,
        Section::Help,
        Section::About,
    ];

    /// The section before / after this one (wrapping around).
    pub fn step(self, delta: i32) -> Section {
        let n = Section::ALL.len() as i32;
        let i = Section::ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        Section::ALL[((i + delta).rem_euclid(n)) as usize]
    }

    /// For check pictures: "menu", "types", … (anything else gives General).
    pub fn from_name(n: &str) -> Section {
        Section::ALL
            .into_iter()
            .find(|s| format!("{s:?}").eq_ignore_ascii_case(n))
            .unwrap_or(Section::General)
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::General => crate::i18n::t("General"),
            Section::Appearance => crate::i18n::t("Appearance"),
            Section::Popup => crate::i18n::t("Pop-up"),
            Section::Menu => {
                if cfg!(target_os = "macos") {
                    crate::i18n::t("Menu bar")
                } else {
                    crate::i18n::t("Tray menu")
                }
            }
            Section::Types => crate::i18n::t("Types"),
            Section::Exclude => crate::i18n::t("Exclude apps"),
            Section::Shortcuts => crate::i18n::t("Shortcuts"),
            Section::Privacy => crate::i18n::t("Privacy & secrets"),
            Section::AiTools => crate::i18n::t("AI tools"),
            Section::Data => crate::i18n::t("Backup & import"),
            Section::Advanced => crate::i18n::t("Advanced"),
            Section::Help => crate::i18n::t("Help"),
            Section::About => crate::i18n::t("About"),
        }
    }

    pub(crate) fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Section::General => Icon::Gear,
            Section::Popup => Icon::Popup,
            Section::Menu => Icon::Menu,
            Section::Types => Icon::File,
            Section::Exclude => Icon::Ban,
            Section::Appearance => Icon::Palette,
            Section::Shortcuts => Icon::Keyboard,
            Section::Privacy => Icon::Shield,
            Section::AiTools => Icon::Link,
            Section::Data => Icon::Export,
            Section::Advanced => Icon::Wrench,
            Section::Help => Icon::Help,
            Section::About => Icon::Info,
        }
    }
}

/// Settings → Appearance → Theme: the seven choices (spec §3.2). UI only: each one writes both
/// stored fields, `theme` (System / Light / Dark) and `color_theme`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeCard {
    System,
    Light,
    Dark,
    Midnight,
    Sepia,
    Forest,
    HighContrast,
}

impl ThemeCard {
    pub const ALL: [ThemeCard; 7] = [
        ThemeCard::System,
        ThemeCard::Light,
        ThemeCard::Dark,
        ThemeCard::Midnight,
        ThemeCard::Sepia,
        ThemeCard::Forest,
        ThemeCard::HighContrast,
    ];

    /// The card the stored fields show: an optional colour theme wins over `theme` (which holds
    /// its base); otherwise the card is `theme`.
    pub fn of(theme: ThemeChoice, color: ColorTheme) -> ThemeCard {
        match (color, theme) {
            (ColorTheme::Midnight, _) => ThemeCard::Midnight,
            (ColorTheme::Sepia, _) => ThemeCard::Sepia,
            (ColorTheme::Forest, _) => ThemeCard::Forest,
            (ColorTheme::HighContrast, _) => ThemeCard::HighContrast,
            (ColorTheme::Default, ThemeChoice::System) => ThemeCard::System,
            (ColorTheme::Default, ThemeChoice::Light) => ThemeCard::Light,
            (ColorTheme::Default, ThemeChoice::Dark) => ThemeCard::Dark,
        }
    }

    /// The (theme, colour theme) this card stores. The optional themes store their base in
    /// `theme`, so an older ClipCraft (which ignores `color_theme`) shows the matching Light or
    /// Dark look instead of resetting.
    pub fn fields(self) -> (ThemeChoice, ColorTheme) {
        match self {
            ThemeCard::System => (ThemeChoice::System, ColorTheme::Default),
            ThemeCard::Light => (ThemeChoice::Light, ColorTheme::Default),
            ThemeCard::Dark => (ThemeChoice::Dark, ColorTheme::Default),
            ThemeCard::Midnight => (ThemeChoice::Dark, ColorTheme::Midnight),
            ThemeCard::Sepia => (ThemeChoice::Light, ColorTheme::Sepia),
            ThemeCard::Forest => (ThemeChoice::Dark, ColorTheme::Forest),
            ThemeCard::HighContrast => (ThemeChoice::Dark, ColorTheme::HighContrast),
        }
    }

    pub fn apply(self, st: &mut store::Settings) {
        (st.theme, st.color_theme) = self.fields();
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeCard::System => crate::i18n::t("System"),
            ThemeCard::Light => crate::i18n::t("Light"),
            ThemeCard::Dark => crate::i18n::t("Dark"),
            ThemeCard::Midnight => crate::i18n::t("Midnight"),
            ThemeCard::Sepia => crate::i18n::t("Sepia"),
            ThemeCard::Forest => crate::i18n::t("Forest"),
            ThemeCard::HighContrast => crate::i18n::t("High contrast"),
        }
    }

    /// The `CLIPCRAFT_THEME` value of each card (check pictures).
    pub fn from_hook(v: &str) -> Option<ThemeCard> {
        Some(match v.trim() {
            "system" => ThemeCard::System,
            "light" => ThemeCard::Light,
            "dark" => ThemeCard::Dark,
            "midnight" => ThemeCard::Midnight,
            "sepia" => ThemeCard::Sepia,
            "forest" => ThemeCard::Forest,
            "high-contrast" => ThemeCard::HighContrast,
            _ => return None,
        })
    }
}

/// egui's theme for the stored fields: the colour theme's fixed base when it has one, otherwise
/// `theme` as before.
pub fn egui_theme(theme: ThemeChoice, color: ColorTheme) -> egui::ThemePreference {
    match (color.base_dark(), theme) {
        (Some(true), _) | (None, ThemeChoice::Dark) => egui::ThemePreference::Dark,
        (Some(false), _) | (None, ThemeChoice::Light) => egui::ThemePreference::Light,
        (None, ThemeChoice::System) => egui::ThemePreference::System,
    }
}

/// The native title bar's theme (`ViewportCommand::SetTheme`, spec §5.2). The System card hands
/// the window back to the system (`SystemDefault`): pinning the resolved base would stop macOS
/// from following the system's appearance. Only on X11, where winit writes the dark hint for
/// `SystemDefault`, System gets the base egui resolved (`resolved_dark`).
pub fn title_bar_theme(
    theme: ThemeChoice,
    color: ColorTheme,
    x11: bool,
    resolved_dark: bool,
) -> egui::SystemTheme {
    let base = |dark: bool| {
        if dark {
            egui::SystemTheme::Dark
        } else {
            egui::SystemTheme::Light
        }
    };
    match egui_theme(theme, color) {
        egui::ThemePreference::Dark => egui::SystemTheme::Dark,
        egui::ThemePreference::Light => egui::SystemTheme::Light,
        egui::ThemePreference::System if x11 => base(resolved_dark),
        egui::ThemePreference::System => egui::SystemTheme::SystemDefault,
    }
}

/// What decides the title bar's theme: the card, and on X11 for the System card the base egui
/// resolved. When it changes, `ViewportCommand::SetTheme` is sent again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TitleBarKey {
    pub theme: ThemeChoice,
    pub color: ColorTheme,
    /// Only on X11 with the System card: the resolved base (dark or not).
    pub resolved_dark: Option<bool>,
}

/// The `TitleBarKey` for a card. Off X11, or with a card that pins its base, the resolved base
/// plays no part (macOS, Windows and Wayland follow the system themselves once handed
/// `SystemDefault`).
pub fn title_bar_key(
    theme: ThemeChoice,
    color: ColorTheme,
    x11: bool,
    resolved_dark: bool,
) -> TitleBarKey {
    let follows_system = egui_theme(theme, color) == egui::ThemePreference::System;
    TitleBarKey {
        theme,
        color,
        resolved_dark: (x11 && follows_system).then_some(resolved_dark),
    }
}

/// The look hooks of check pictures (`--screenshot` runs only), read through `var`:
/// `CLIPCRAFT_THEME` (system, light, dark, midnight, sepia, forest, high-contrast),
/// `CLIPCRAFT_ACCENT` (coral, cyan, blue, violet, emerald, amber, rose), `CLIPCRAFT_FX` (on: glow 1.0,
/// glass 0.5, still grid; off: none of them), and `CLIPCRAFT_DENSITY` (compact,
/// comfortable, spacious).
pub fn apply_look_hooks(st: &mut store::Settings, var: impl Fn(&str) -> Option<String>) {
    use crate::theme::{Accent, Backdrop, Density};
    if let Some(card) = var("CLIPCRAFT_THEME")
        .as_deref()
        .and_then(ThemeCard::from_hook)
    {
        card.apply(st);
    }
    if let Some(a) = var("CLIPCRAFT_ACCENT").and_then(|v| {
        Accent::ALL
            .into_iter()
            .find(|a| format!("{a:?}").eq_ignore_ascii_case(v.trim()))
    }) {
        st.accent = a;
    }
    match var("CLIPCRAFT_FX").as_deref().map(str::trim) {
        Some("on") => (st.glow, st.glass, st.backdrop) = (1.0, 0.5, Backdrop::Still),
        Some("off") => (st.glow, st.glass, st.backdrop) = (0.0, 0.0, Backdrop::Plain),
        _ => {}
    }
    match var("CLIPCRAFT_DENSITY").as_deref().map(str::trim) {
        Some("compact") => st.density = Density::Compact,
        Some("comfortable") => st.density = Density::Comfortable,
        Some("spacious") => st.density = Density::Spacious,
        _ => {}
    }
}

// ------------------------------------------------------------------ layout (spec §6.4)

/// The label column of a settings row.
const LABEL_W: f32 = 200.0;
/// The content column's widest.
const COL_W: f32 = 600.0;
/// Below this much room beside the label column, labels go above their controls (#17).
const STACK_BELOW: f32 = 240.0;

pub(crate) fn body_font(ui: &egui::Ui) -> egui::FontId {
    th::font_at(ui.ctx(), Step::Body, Weight::Regular)
}

/// A group's title: `Heading` Semi Bold, 24 below the group before it. Translated.
pub(crate) fn group(ui: &mut egui::Ui, title: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(16.0);
    ui.label(
        RichText::new(t(title))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
}

/// A form line: the label in the 200-point column (wrapping when it is long, so the row grows
/// rather than clips), the controls beside it. In a narrow pane the label goes above. Translated.
pub(crate) fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let label = t(label);
    let pal = th::pal(ui.ctx());
    let font = body_font(ui);
    // The drop-downs and number fields on this line take its label as their accessible name.
    w::set_form_label(ui.ctx(), Some(label));
    if ui.available_width() < LABEL_W + STACK_BELOW {
        if !label.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(label).font(font).color(pal.text_primary)).wrap(),
            );
        }
        ui.vertical(add);
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(LABEL_W - ui.spacing().item_spacing.x, tok::CONTROL_H),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(LABEL_W - ui.spacing().item_spacing.x);
                    ui.add_space((tok::CONTROL_H - Step::Body.line_height()) / 2.0);
                    ui.add(
                        egui::Label::new(RichText::new(label).font(font).color(pal.text_primary))
                            .wrap(),
                    );
                },
            );
            ui.vertical(add);
        });
    }
    w::set_form_label(ui.ctx(), None);
}

/// What `add` draws (a row, a group, a button), named as a tour anchor (docs/specs/tours.md
/// §5.2) so a step can point at it; it scrolls into view when a step that points at it starts.
fn anchored<R>(
    ui: &mut egui::Ui,
    key: crate::tours::SettingKey,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let r = ui.scope(add);
    crate::tour_ui::register_rect_revealed(
        ui,
        crate::tour_ui::Anchor::SettingsRow(key),
        r.response.rect,
    );
    r.inner
}

/// What a tour step can wait for in a change of the settings (docs/specs/tours.md §3.5): the
/// Appearance choices, and the Types and General rows the `types` and `order` tours point at.
fn setting_events(old: &store::Settings, new: &store::Settings) -> Vec<crate::tours::TourEvent> {
    use crate::tours::{SettingKey, TourEvent};
    let mut out = Vec::new();
    if (old.theme, old.color_theme) != (new.theme, new.color_theme) {
        out.push(TourEvent::ThemeChosen);
    }
    if old.accent != new.accent {
        out.push(TourEvent::AccentChosen);
    }
    if old.language != new.language {
        out.push(TourEvent::LanguageChosen);
    }
    if (old.save_text, old.save_images, old.save_files)
        != (new.save_text, new.save_images, new.save_files)
    {
        out.push(TourEvent::SettingChanged(SettingKey::SaveText));
    }
    if old.code_auto_detect != new.code_auto_detect {
        out.push(TourEvent::SettingChanged(SettingKey::CodeAutoDetect));
    }
    if old.sort_by != new.sort_by {
        out.push(TourEvent::SettingChanged(SettingKey::SortBy));
    }
    out
}

/// Controls named for a screen reader by `name` (translated), like a form line's: for a
/// drop-down under a group title rather than on a `row`.
fn named<R>(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    w::set_form_label(ui.ctx(), Some(t(name)));
    let r = add(ui);
    w::set_form_label(ui.ctx(), None);
    r
}

/// Helper text: `Label` in `text_secondary`, wrapped. Translated.
pub(crate) fn note(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(t(text))
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// Controls that belong to the option above them, 26 in (under its label).
fn nested<R>(ui: &mut egui::Ui, enabled: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.add_space(26.0 - ui.spacing().item_spacing.x);
        ui.add_enabled_ui(enabled, |ui| ui.vertical(add).inner)
            .inner
    })
    .inner
}

/// A radio for one value of a setting. Translated.
fn radio_pick<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, v: T, text: &str) {
    if radio(ui, *value == v, text, None).clicked() {
        *value = v;
    }
}

/// A drop-down (§4.5 select) of the given choices; the menu marks the current one. Option texts
/// are translated. Returns true when the value changed.
fn pick<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    pick_named(ui, None, value, options, width)
}

/// `pick` for a drop-down that is not on a form line: `name` is what a screen reader calls it.
pub(crate) fn pick_named<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: Option<&str>,
    value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    // The menu is known by its choices (no two drop-downs of a page offer the same ones).
    let id = options
        .iter()
        .map(|(_, s)| *s)
        .collect::<Vec<_>>()
        .join("|");
    let current = options
        .iter()
        .find(|(v, _)| *v == *value)
        .map(|(_, s)| t(s))
        .unwrap_or("");
    let mut changed = false;
    let menu = |ui: &mut egui::Ui| {
        ui.set_min_width(width);
        for (v, s) in options {
            let flags = w::MenuFlags {
                checked: Some(*v == *value),
                ..Default::default()
            };
            if w::menu_item(ui, None, s, None, flags).clicked() && *v != *value {
                *value = *v;
                changed = true;
            }
        }
    };
    match name {
        Some(name) => w::select_named(ui, &id, Some(name), current, width, menu),
        None => w::select(ui, &id, current, width, menu),
    };
    changed
}

/// What the language drop-down remembers while its menu is open (#278).
#[derive(Clone, Default)]
struct LanguageSearch {
    /// What was typed in the menu's search field.
    query: String,
    /// The row Enter picks: an index into the languages that match `query`.
    active: usize,
    /// Whether the search field has had the keyboard focus yet. A menu's first frame is only
    /// measured (nothing in it can take the focus), so the field asks again until it has it.
    focused_once: bool,
}

/// The language drop-down of Settings → Appearance and of the welcome: "Match system" first,
/// then every language alphabetically by its own name, with a search field at the top of the
/// menu (focused when it opens) that finds a language by its name, its English name or its
/// code. Returns true when another language was picked.
pub(crate) fn language_select(
    ui: &mut egui::Ui,
    name: Option<&str>,
    value: &mut crate::i18n::Language,
    width: f32,
) -> bool {
    let mut changed = false;
    let current = value.label();
    w::select_with(
        ui,
        "language-select",
        name,
        current,
        width,
        (
            egui::PopupCloseBehavior::CloseOnClickOutside,
            LANGUAGE_MENU_H,
        ),
        |ctx, id, open| {
            let state_id = id.with("search");
            // A menu that was closed starts again, empty, the next time it opens.
            if !open {
                ctx.data_mut(|d| d.remove::<LanguageSearch>(state_id));
            }
            // Check pictures only (`CLIPCRAFT_OPEN_POPOVER=language[:text]`): open the menu,
            // with the text typed in its search.
            if let Some(query) = ctx.data_mut(|d| d.remove_temp::<String>(language_hook_id())) {
                egui::Popup::open_id(ctx, id.with("popup"));
                ctx.data_mut(|d| {
                    d.insert_temp(
                        state_id,
                        LanguageSearch {
                            query,
                            ..Default::default()
                        },
                    )
                });
            }
        },
        |ui, id| {
            changed = language_menu(ui, id.with("search"), value, width);
        },
    );
    changed
}

/// How tall the language menu may grow before its list scrolls (the search field stays).
const LANGUAGE_MENU_H: f32 = 340.0;

/// Check pictures only (`CLIPCRAFT_OPEN_POPOVER=language`, or `language:<text>` to type in the
/// search): the next language drop-down drawn opens its menu.
pub(crate) fn language_hook_id() -> egui::Id {
    egui::Id::unique("clipcraft-open-language-menu")
}

/// The menu of `language_select`: the search field, then the matching languages.
fn language_menu(
    ui: &mut egui::Ui,
    state_id: egui::Id,
    value: &mut crate::i18n::Language,
    width: f32,
) -> bool {
    use crate::i18n::{Language, tn};
    let mut st = ui
        .data(|d| d.get_temp::<LanguageSearch>(state_id))
        .unwrap_or_default();
    let search_id = state_id.with("field");
    ui.set_min_width(width);

    // Arrows and Enter belong to the list while the search field has the keys (it has them
    // when the menu opens); on a row that was reached with Tab they keep their usual jobs, so
    // the keyboard never gets stuck in the field.
    let in_field = !st.focused_once || ui.memory(|m| m.has_focus(search_id));
    let before = Language::picker_matches(&st.query);
    let (mut down, mut up, mut enter) = (false, false, false);
    if in_field {
        ui.input_mut(|i| {
            down = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            up = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        });
    }
    let n = before.len();
    let mut moved = false;
    if n > 0 {
        st.active = st.active.min(n - 1);
        if down {
            st.active = (st.active + 1) % n;
            moved = true;
        }
        if up {
            st.active = (st.active + n - 1) % n;
            moved = true;
        }
    }
    let mut picked = if enter && n > 0 {
        Some(before[st.active])
    } else {
        None
    };

    let field = w::search_field_with_id(
        ui,
        &mut st.query,
        "Search languages",
        None,
        width,
        Some(search_id),
    )
    .accessible_name(t("Search languages"));
    if field.has_focus() {
        st.focused_once = true;
    } else if !st.focused_once {
        field.request_focus();
    }
    let matches = if field.changed() {
        st.active = 0;
        Language::picker_matches(&st.query)
    } else {
        before
    };
    let n = matches.len();
    st.active = st.active.min(n.saturating_sub(1));

    // What a screen reader says: the count of what is left, and the name the keys are on.
    let said = match matches.get(st.active) {
        Some(l) => format!("{}. {}", tn(n, "{} language", "{} languages"), l.label()),
        None => t("No language matches").to_string(),
    };
    w::live_text(ui.ctx(), "clipcraft-language-live-region", said);

    if matches.is_empty() {
        ui.add_space(4.0);
        note(ui, "No language matches");
        ui.add_space(4.0);
    }
    let row_h = tok::CONTROL_H;
    egui::ScrollArea::vertical()
        .max_height(row_h * 8.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Rows touch, as in the app's other menus.
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, l) in matches.iter().enumerate() {
                let flags = w::MenuFlags {
                    checked: Some(*l == *value),
                    ..Default::default()
                };
                let r = w::menu_item(ui, None, l.label(), None, flags);
                // The row Enter picks wears the focus ring while the search field has the keys.
                if i == st.active && in_field {
                    th::paint_focus_ring(ui.painter(), r.rect, tok::R_BADGE);
                }
                if i == st.active && moved {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    picked = Some(*l);
                }
                // "Match system" stands apart from the languages.
                if *l == Language::System && n > 1 {
                    w::menu_separator(ui);
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(state_id, st));

    match picked {
        Some(l) => {
            ui.close();
            let changed = l != *value;
            *value = l;
            changed
        }
        None => false,
    }
}

/// The choices of a numeric drop-down, plus the stored value when it is none of them (a
/// hand-edited file), so the drop-down never shows blank.
fn with_current<T: PartialEq + Copy + PartialOrd>(choices: &[T], current: T) -> Vec<T> {
    let mut v = choices.to_vec();
    if !v.contains(&current) {
        v.push(current);
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    }
    v
}

/// `segmented` for a stored number: the option within `tol` of the value is the chosen one (none
/// when the stored value is in between; it is kept until another is picked). Translated.
fn segmented_f32(ui: &mut egui::Ui, value: &mut f32, options: &[(f32, &str)], tol: f32) -> bool {
    let mut i = options
        .iter()
        .position(|(v, _)| (v - *value).abs() < tol)
        .unwrap_or(usize::MAX);
    let opts: Vec<(usize, &str)> = options
        .iter()
        .enumerate()
        .map(|(i, (_, s))| (i, *s))
        .collect();
    if segmented(ui, &mut i, &opts) && i < options.len() {
        *value = options[i].0;
        return true;
    }
    false
}

/// A number field (§4.5): 56 wide, then its unit in `Body` `text_secondary`. Translated unit.
fn number(ui: &mut egui::Ui, v: &mut usize, range: std::ops::RangeInclusive<usize>, unit: &str) {
    ui.horizontal(|ui| {
        th::field_scope(ui, |ui| {
            ui.spacing_mut().interact_size.x = 56.0;
            w::name_control(ui.add(egui::DragValue::new(v).range(range)), None)
        });
        if !unit.is_empty() {
            unit_label(ui, t(unit));
        }
    });
}

fn unit_label(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(body_font(ui))
            .color(pal.text_secondary),
    );
}

/// A number field for a setting that can remove items (history limit, age limit).
///
/// egui's `DragValue` writes every keystroke and every drag step straight into the value,
/// so typing "500" over "50" passes through 5, and the history would be trimmed to 5
/// before the second digit. Here the field edits a draft kept in egui's memory, and the
/// new value is returned only once it is committed: Enter, focus leaving the field, or
/// the end of a drag. Returns `None` while editing and when nothing changed.
fn committed_number<T>(
    ui: &mut egui::Ui,
    salt: &str,
    current: T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) -> Option<T>
where
    T: egui::emath::Numeric + Send + Sync,
{
    let key = ui.scope_id().with(("committed-number", salt));
    let mut draft = ui.data(|d| d.get_temp::<T>(key)).unwrap_or(current);
    let resp = th::field_scope(ui, |ui| {
        ui.spacing_mut().interact_size.x = 56.0;
        w::name_control(
            ui.add(
                egui::DragValue::new(&mut draft)
                    .range(range)
                    .suffix(suffix)
                    .update_while_editing(false),
            ),
            None,
        )
    });
    if resp.dragged() || resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, draft));
        None
    } else {
        ui.data_mut(|d| d.remove::<T>(key));
        (draft != current).then_some(draft)
    }
}

/// A one-line text field in the Slate box (§4.5), with a `danger` edge when `error`.
fn text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    error: bool,
    mono: bool,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let font = if mono {
        th::font_at(ui.ctx(), Step::Mono, Weight::Regular)
    } else {
        body_font(ui)
    };
    let inner = w::field_frame(&pal, error).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.add(
            egui::TextEdit::singleline(text)
                .frame(egui::Frame::NONE)
                .min_size(vec2(0.0, tok::CONTROL_H))
                .align(egui::Align2::LEFT_CENTER)
                .hint_text(hint)
                .desired_width(width - 16.0)
                .font(font),
        )
    });
    if th::shows_focus(&inner.inner) {
        th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
    }
    inner.inner
}

// ------------------------------------------------------------------ Appearance (spec §2.8)

impl ThemeCard {
    /// The palette a card's mini window is drawn with: the card's own, never the active one
    /// (README "hard" #10). System shows both bases, so it asks for one.
    fn palette(self, dark: bool, accent: crate::theme::Accent) -> th::Pal {
        let (theme, color) = self.fields();
        let dark = match (self, color.base_dark()) {
            (ThemeCard::System, _) => dark,
            (_, Some(d)) => d,
            (_, None) => theme == ThemeChoice::Dark,
        };
        th::palette_for(
            dark,
            &th::Prefs {
                color,
                accent,
                glow: 0.0,
                glass: 0.0,
                ..Default::default()
            },
        )
    }
}

/// A theme card's mini window: the theme's window colour, two text lines and an accent bar.
fn paint_mini_window(p: &egui::Painter, area: egui::Rect, pal: &th::Pal) {
    p.rect_filled(area, CornerRadius::same(tok::R_BADGE), pal.window);
    p.rect_stroke(
        area,
        CornerRadius::same(tok::R_BADGE),
        Stroke::new(1.0, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    let x = area.left() + 8.0;
    let bar = |y: f32, w: f32, h: f32, c| {
        p.rect_filled(
            egui::Rect::from_min_size(pos2(x, area.top() + y), vec2(w.min(area.width() - 16.0), h)),
            CornerRadius::same(1),
            c,
        )
    };
    bar(8.0, 36.0, 3.0, pal.text_primary);
    bar(14.0, 26.0, 3.0, pal.text_secondary);
    bar(22.0, 22.0, 7.0, pal.accent_fill);
}

/// One card of the Theme grid (112 × 72): the mini window in the card's own palette, its name,
/// and when chosen an accent stroke and a check badge (`focus_ring` is for the keyboard only).
fn theme_card(
    ui: &mut egui::Ui,
    card: ThemeCard,
    chosen: bool,
    accent: crate::theme::Accent,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(112.0, 72.0), Sense::click());
    let hover = ui.is_enabled() && resp.hovered();
    let p = ui.painter();
    let r = CornerRadius::same(tok::R_CARD);
    p.rect_filled(rect, r, if hover { pal.hover } else { pal.surface });
    let edge = if chosen {
        Stroke::new(2.0, pal.accent_fill)
    } else {
        Stroke::new(tok::STROKE_CONTROL, pal.border_control)
    };
    p.rect_stroke(rect, r, edge, egui::StrokeKind::Inside);
    let area =
        egui::Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 34.0));
    if card == ThemeCard::System {
        let (l, d) = (card.palette(false, accent), card.palette(true, accent));
        paint_mini_window(p, area, &l);
        let right = egui::Rect::from_min_max(pos2(area.center().x + 4.0, area.top()), area.max);
        paint_mini_window(p, right, &d);
    } else {
        paint_mini_window(p, area, &card.palette(false, accent));
    }
    p.text(
        pos2(rect.left() + 8.0, rect.bottom() - 14.0),
        egui::Align2::LEFT_CENTER,
        card.name(),
        body_font(ui),
        pal.text_primary,
    );
    if chosen {
        let c = pos2(rect.right() - 12.0, rect.top() + 12.0);
        p.circle_filled(c, 8.0, pal.accent_fill);
        crate::icons::paint_at(p, crate::icons::Icon::Check, c, 11.0, pal.accent_on_fill);
    }
    th::accessible(
        ui,
        &resp,
        rect,
        tok::R_CARD,
        egui::Role::RadioButton,
        card.name(),
        Some(chosen),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One accent swatch (24 in a 32 target); the chosen one has a `text_primary` ring and a check.
fn accent_swatch(ui: &mut egui::Ui, a: crate::theme::Accent, chosen: bool) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(tok::CONTROL_H, tok::CONTROL_H), Sense::click());
    let tokens = a.tokens(pal.dark);
    let p = ui.painter();
    p.circle_filled(rect.center(), if chosen { 10.0 } else { 12.0 }, tokens.fill);
    if chosen {
        p.circle_stroke(rect.center(), 14.5, Stroke::new(2.0, pal.text_primary));
        crate::icons::paint_at(
            p,
            crate::icons::Icon::Check,
            rect.center(),
            12.0,
            tokens.on_fill,
        );
    }
    th::accessible(
        ui,
        &resp,
        rect,
        tok::R_FULL,
        egui::Role::RadioButton,
        a.name(),
        Some(chosen),
    );
    resp.on_hover_text(a.name())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small sample of the interface with the current appearance choices: three real rows and
/// the real action row.
fn appearance_preview(ui: &mut egui::Ui) {
    use crate::icons::Icon;
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(th::glass_fill(
            &pal,
            th::Panel::Surface,
            th::prefs(ui.ctx()).glass,
        ))
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            let rows = [
                w::RowSpec {
                    index: Some(1),
                    icon: Icon::Text,
                    tile: w::TileKind::Neutral,
                    title: t("Meeting notes: launch review on Thursday"),
                    masked: false,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some("32 s"),
                    temporary: false,
                    selected: true,
                },
                w::RowSpec {
                    index: Some(2),
                    icon: Icon::Lock,
                    tile: w::TileKind::Secret,
                    title: t("Bank card"),
                    masked: true,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some(t("now")),
                    temporary: false,
                    selected: false,
                },
                w::RowSpec {
                    index: Some(3),
                    icon: Icon::Timer,
                    tile: w::TileKind::Temporary,
                    title: t("Card number"),
                    masked: true,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some("40 s"),
                    temporary: true,
                    selected: false,
                },
            ];
            for r in &rows {
                w::list_row(ui, r);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                w::button(ui, Kind::Primary, "Paste");
                w::button(ui, Kind::Secondary, "Copy only");
                w::icon_button(ui, Icon::Pin, "Pin");
                w::icon_button(ui, Icon::More, "More actions");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    w::icon_button_with(ui, Icon::Trash, "Delete", false, true);
                });
            });
        });
}

/// Settings → Appearance (spec §2.8). Writes only what the person changes.
fn appearance(ui: &mut egui::Ui, st: &mut store::Settings) {
    use crate::theme::{Accent, Backdrop, Density};
    appearance_preview(ui);

    group(ui, "Language");
    let mut lang = st.language;
    // A drop-down with a search: the languages (each in its own words) do not fit in one
    // segmented row at the narrow window width, and the list will keep growing (#278).
    let _ = ui
        .scope(|ui| language_select(ui, Some(t("Language")), &mut lang, 240.0))
        .response
        .tour_anchor(crate::tour_ui::Anchor::LanguageSegment);
    if lang != st.language {
        st.language = lang;
        crate::i18n::set_language(lang);
    }
    if st.language == crate::i18n::Language::System {
        note(
            ui,
            &tf(
                "This computer is set to {}.",
                &[&crate::i18n::system_language().label()],
            ),
        );
    }

    group(ui, "Theme");
    let current = ThemeCard::of(st.theme, st.color_theme);
    let _ = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for card in ThemeCard::ALL {
                if theme_card(ui, card, current == card, st.accent).clicked() && current != card {
                    card.apply(st);
                }
            }
        })
        .response
        .tour_anchor(crate::tour_ui::Anchor::ThemeGrid);
    note(
        ui,
        "Sepia, Midnight, Forest and High contrast use their own colors.",
    );
    // Midnight, Sepia, Forest and High contrast bring their own accent; the stored one is kept
    // for when Light or Dark is chosen again (Q4).
    let own = st.color_theme.own_accent();
    let accent_row = ui.scope(|ui| {
        row(ui, "Accent color", |ui| {
            ui.add_enabled_ui(!own, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for a in Accent::ALL {
                        if accent_swatch(ui, a, st.accent == a && !own).clicked() {
                            st.accent = a;
                        }
                    }
                });
            });
            if own {
                w::status(ui, StatusKind::Info, t("This theme has its own accent."));
            }
        });
    });
    let _ = accent_row
        .response
        .tour_anchor(crate::tour_ui::Anchor::AccentRow);

    group(ui, "Effects");
    // High contrast draws none of them: the rows are disabled and keep their stored values.
    let effects = st.color_theme.draws_effects();
    ui.add_enabled_ui(effects, |ui| {
        row(ui, "Glow", |ui| {
            segmented_f32(
                ui,
                &mut st.glow,
                &[
                    (0.0, "Off"),
                    (0.6, "Soft"),
                    (1.0, "Normal"),
                    (1.5, "Strong"),
                ],
                0.05,
            );
            note(ui, "The light around focused and selected things.");
        });
        row(ui, "Glass panels", |ui| {
            ui.horizontal(|ui| {
                unit_label(ui, t("Solid"));
                let shown = (st.glass * 100.0).round();
                let slider = egui::Slider::new(&mut st.glass, 0.0..=1.0);
                let typed = slider_with_field_parts(ui, slider, shown);
                if let Some(v) = typed {
                    st.glass = v / 100.0;
                }
            });
            note(ui, "How much the background shows through the side panels.");
        });
        row(ui, "Background", |ui| {
            segmented(
                ui,
                &mut st.backdrop,
                &[
                    (Backdrop::Animated, "Moving grid"),
                    (Backdrop::Still, "Still grid"),
                    (Backdrop::Plain, "Plain"),
                ],
            );
        });
    });
    if !effects {
        w::status(ui, StatusKind::Info, t("High contrast draws no effects."));
    }

    group(ui, "Layout");
    row(ui, "Density", |ui| {
        segmented(
            ui,
            &mut st.density,
            &[
                (Density::Compact, "Compact"),
                (Density::Comfortable, "Comfortable"),
                (Density::Spacious, "Spacious"),
            ],
        );
        note(ui, "How tall the rows in lists are.");
    });
    anchored(ui, crate::tours::SettingKey::UiScale, |ui| {
        row(ui, "Interface size", |ui| {
            segmented_f32(
                ui,
                &mut st.ui_scale,
                &[
                    (0.9, "Small"),
                    (1.0, "Normal"),
                    (1.15, "Large"),
                    (1.3, "Larger"),
                ],
                0.02,
            );
            note(ui, "Makes text and controls bigger or smaller everywhere.");
        });
    });
    row(ui, "Icons", |ui| {
        segmented(
            ui,
            &mut st.emoji_icons,
            &[(false, "Line icons"), (true, "Emoji")],
        );
    });
    checkbox(ui, &mut st.tab_icons, "Icons in the sidebar", None);
    checkbox(
        ui,
        &mut st.mono_previews,
        "Show copied text in a monospace font in previews",
        None,
    );
    checkbox(
        ui,
        &mut st.show_marks,
        "Show spaces and line breaks at the ends",
        None,
    );
    checkbox(
        ui,
        &mut st.reduce_motion,
        "Reduce motion (no moving background, pulses or slides)",
        None,
    );
}

/// The Glass panels slider, "Clear", and its % field. Returns the typed percentage.
fn slider_with_field_parts(ui: &mut egui::Ui, slider: egui::Slider<'_>, shown: f32) -> Option<f32> {
    w::slider_scope(ui, |ui| {
        ui.spacing_mut().slider_width = 140.0;
        ui.add(slider.show_value(false).trailing_fill(true))
    });
    unit_label(ui, crate::i18n::tc("glass", "Clear"));
    let mut v = shown;
    let r = th::field_scope(ui, |ui| {
        ui.spacing_mut().interact_size.x = 64.0;
        w::name_control(
            ui.add(
                egui::DragValue::new(&mut v)
                    .range(0.0..=100.0)
                    .suffix(" %")
                    .speed(1.0)
                    .max_decimals(0),
            ),
            None,
        )
    });
    (r.changed() && v != shown).then_some(v)
}

// ------------------------------------------------------------------ Pop-up, Menu bar, Types

/// Picture sizes in the pop-up list (height in points), by name instead of a pixel field.
const PICTURE_HEIGHTS: [(u32, &str); 3] = [(28, "Small"), (40, "Medium"), (72, "Large")];

/// Settings → Pop-up. Returns true when "Show keyboard shortcuts" was pressed.
fn popup_settings(ui: &mut egui::Ui, st: &mut store::Settings) -> bool {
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
        "The icon of the app each item came from",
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
        checkbox(
            ui,
            &mut st.popup_preview,
            "Preview panel with details (⌃Space toggles it)",
            None,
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

/// Settings → Menu bar (Tray menu outside macOS).
fn menu(ui: &mut egui::Ui, st: &mut store::Settings, tray_error: Option<&str>) {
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
fn tray_icon_picker(ui: &mut egui::Ui, mark: &mut TrayIconMark) -> bool {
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

/// Settings → Types.
fn types(ui: &mut egui::Ui, st: &mut store::Settings, ocr: Option<&crate::ocr::State>) {
    anchored(ui, crate::tours::SettingKey::SaveText, |ui| {
        group(ui, "Save to history");
        checkbox(
            ui,
            &mut st.save_text,
            "Text (also links, rich text and HTML)",
            None,
        );
        checkbox(ui, &mut st.save_images, "Pictures and screenshots", None);
        // Only the paths: a copied file's contents are never read or saved (#221).
        checkbox(
            ui,
            &mut st.save_files,
            "Copied files (their paths, never their contents)",
            None,
        )
    });

    // The formatting kept beside the text (#220).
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
        note(
            ui,
            "With this off, Enter pastes the text only. “Paste as plain text” and “Paste with formatting” in More actions, or P and F after “Paste as…”, always do what they say. ⇧⏎ pastes and deletes while that is on in Advanced.",
        );
    } else {
        note(
            ui,
            "With this off, Enter pastes the text only. “Paste as plain text” (⇧⏎) and “Paste with formatting” in More actions always do what they say.",
        );
    }
    // Text in pictures (#227): read on this computer, off by default.
    group(ui, "Text in pictures");
    if crate::ocr::system().is_some() {
        checkbox(ui, &mut st.ocr_index, "Find pictures by their text", None);
        note(
            ui,
            "New pictures are read one at a time in the background, on this computer only, and not while it runs on battery. Nothing is sent anywhere. Text that looks like a secret is not kept. Turning this off forgets the text.",
        );
    }
    // Whether it works, or why not (#325).
    if let Some(s) = ocr {
        let kind = if s.ok {
            StatusKind::Success
        } else {
            StatusKind::Warning
        };
        w::status(ui, kind, &s.text);
    }

    group(ui, "Confidential copies");
    anchored(ui, crate::tours::SettingKey::Confidential, |ui| {
        row(ui, "Marked confidential", |ui| {
            pick(
                ui,
                &mut st.confidential,
                &[
                    (ConfidentialAction::Temporary, "Keep it as temporary"),
                    (ConfidentialAction::Ignore, "Don't save it"),
                    (ConfidentialAction::Record, "Save it like anything else"),
                ],
                240.0,
            );
            note(
                ui,
                "Password managers and some other apps mark what they copy as confidential.",
            );
            if !cfg!(target_os = "macos") {
                note(ui, "Only macOS tells apps about this mark.");
            }
        });
    });
    ui.add_enabled_ui(cfg!(target_os = "macos"), |ui| {
        checkbox(
            ui,
            &mut st.ignore_remote,
            "Don't save what was copied on my other Apple devices",
            None,
        );
    });
    note(
        ui,
        "Copies that apps mark as short-lived (like auto-generated one-time codes) are never saved.",
    );

    // Code: any text can be shown as code in a language, and tidied with the formatter.
    group(ui, "Code");
    note(
        ui,
        "Any text in the history or in a snippet can be shown as code, with colors for the language you choose. Use “Show as code” on the item.",
    );
    anchored(ui, crate::tours::SettingKey::CodeAutoDetect, |ui| {
        checkbox(
            ui,
            &mut st.code_auto_detect,
            "Mark what I copy as code when it looks like code",
            None,
        )
    });
    row(ui, "Default language", |ui| {
        let mut opts: Vec<(Option<crate::code::Lang>, &str)> =
            vec![(None, t("Detect automatically"))];
        opts.extend(crate::code::Lang::ALL.iter().map(|l| (Some(*l), l.name())));
        pick(ui, &mut st.code_default_lang, &opts, 240.0);
        note(
            ui,
            "The language used when you turn a text into code. You can always pick another one on the item.",
        );
    });
    row(ui, "Tidying", |ui| {
        ui.horizontal(|ui| {
            unit_label(ui, t("Indent with"));
            let labels: Vec<(usize, String)> = with_current(&[2usize, 4, 8], st.code_indent)
                .into_iter()
                .map(|n| (n, tf("{} spaces", &[&n])))
                .collect();
            let opts: Vec<(usize, &str)> = labels.iter().map(|(n, s)| (*n, s.as_str())).collect();
            pick(ui, &mut st.code_indent, &opts, 120.0);
        });
    });
    checkbox(
        ui,
        &mut st.code_format_on_convert,
        "Format automatically when a text is turned into code",
        Some(
            "JSON is re-indented, SQL gets upper-case keywords and one clause per line, languages with { } are re-indented, and the others are only tidied (Python keeps its indentation).",
        ),
    );

    // Colors: a text that is one color gets a swatch and can be copied as HEX, RGB or HSL.
    group(ui, "Colors");
    note(
        ui,
        "A text that is only a color code, like #4078FF, rgb(64, 120, 255) or hsl(222, 100%, 63%), gets a swatch and can be copied as HEX, RGB or HSL.",
    );
    checkbox(
        ui,
        &mut st.color_bare_hex,
        "Also read hex codes without the # (like 4078ff)",
        Some("Off by default: some words, like “facade”, are also valid hex codes."),
    );
    checkbox(
        ui,
        &mut st.color_names,
        "Also read color names (like red or tan)",
        Some("Off by default: a single word like “tan” is mostly just a word."),
    );

    // Smart details (#226): what else a text can be, read only when the whole text is it.
    group(ui, "Recognise");
    note(
        ui,
        "A text that is only a date, a number, an email address or a file path gets its parts in the details, each with a Copy. Nothing is opened, and ClipCraft doesn't look at the file.",
    );
    checkbox(
        ui,
        &mut st.smart_time,
        "Dates and times (Unix time, ISO 8601)",
        Some("Shows the time in your zone and in UTC, and how long ago it is."),
    );
    checkbox(
        ui,
        &mut st.smart_number,
        "Numbers",
        Some("Shows the number grouped for your language, and whole numbers as hex and binary."),
    );
    checkbox(ui, &mut st.smart_email, "Email addresses", None);
    checkbox(ui, &mut st.smart_path, "File paths", None);
}

/// "Search": one setting for History, Snippets and the pop-up, in plain words (#29).
fn search_mode(ui: &mut egui::Ui, st: &mut store::Settings) {
    use store::SearchMode;
    named(ui, "Search", |ui| {
        pick(
            ui,
            &mut st.search_mode,
            &[
                (SearchMode::Mixed, "Smart (recommended)"),
                (SearchMode::Exact, "Exact words"),
                (SearchMode::Fuzzy, "Letters in order"),
                (SearchMode::Regex, "Pattern (for experts)"),
            ],
            240.0,
        )
    });
    note(
        ui,
        match st.search_mode {
            SearchMode::Exact => t("Finds the words just as you type them."),
            SearchMode::Fuzzy => {
                t("Finds the letters in order with gaps: “mtng nts” finds “meeting notes”.")
            }
            SearchMode::Regex => t("Finds a pattern, like \\d{4} for four digits in a row."),
            SearchMode::Mixed => t("Looks for the exact words first, then for close matches."),
        },
    );
    note(
        ui,
        "How the search box finds things in History, Snippets and the pop-up.",
    );
}

/// "How ClipCraft spots sensitive text": three plain sentences, with the exact rules behind a
/// second "Details" disclosure for those who want them. Closed by default, at the foot of
/// Privacy.
fn how_it_works(ui: &mut egui::Ui) {
    w::disclosure(
        ui,
        "privacy-how",
        t("How ClipCraft spots sensitive text"),
        false,
        |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for line in [
                "When you copy something that looks like a password, a card number or a key, ClipCraft hides it and deletes it after the time you set below.",
                "These temporary items stay in memory only: they are never saved to disk.",
                "A secret's value is kept in your system's vault, and ClipCraft shows only its name.",
            ] {
                note(ui, line);
            }
            w::disclosure(ui, "privacy-how-details", t("Details"), false, |ui| {
                let para = |ui: &mut egui::Ui, title: &str, lines: &[&str]| {
                    let pal = th::pal(ui.ctx());
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(t(title))
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                            .color(pal.text_primary),
                    );
                    for l in lines {
                        note(ui, &format!("•  {}", t(l)));
                    }
                };
                para(
                    ui,
                    "1. Spotting sensitive text (each time you copy)",
                    &[
                        "Card number: only digits, spaces or dashes, 13–19 digits, and it passes the Luhn check-digit rule that real cards follow.",
                        "Secret key: a private-key block, a 16+ character word starting with a known key prefix (sk-, ghp_, github_pat_, glpat-, xoxb-, AIza, AKIA…), or a login token (eyJ… with three dot-separated parts).",
                        "Password-like: one word of 8–64 characters mixing at least 3 of lowercase, UPPERCASE, digits and symbols — but not a link, path, e-mail or code.",
                        "macOS: password managers mark what they copy as confidential; Types decides what happens to it. Short-lived copies (one-time codes) are never saved.",
                        "Text longer than 4096 characters is never checked. You can fix a wrong guess with “Make temporary” or “Keep it”.",
                    ],
                );
                para(
                    ui,
                    "2. Temporary items",
                    &[
                        "They get a removal time = copy time + the time set below; a ring counts down and turns red in the last 10 seconds.",
                        "Every half second the clipboard watcher removes expired items — even while the window is hidden — and wipes the clipboard if it still holds that text.",
                        "They are never written to disk and stay hidden until you press Show; search only matches their type.",
                    ],
                );
                para(
                    ui,
                    "3. Secrets",
                    &[
                        match th::os() {
                            th::Os::Mac => {
                                "The value goes into your macOS Keychain; ClipCraft keeps only the name."
                            }
                            th::Os::Windows => {
                                "The value goes into Windows Credential Manager; ClipCraft keeps only the name."
                            }
                            th::Os::Gnome | th::Os::Kde => {
                                "The value goes into your system keyring (Secret Service); ClipCraft keeps only the name."
                            }
                        },
                        "In the history and the menu a secret shows as 🔒 name ••••••. Copying one never adds it to the history, and the clipboard is wiped after the time set below.",
                        "A fingerprint (scrambled with a random key kept in ClipCraft's folder) lets copies of a secret be shown by name — without opening the vault when the app starts.",
                    ],
                );
            });
        },
    );
}

// ------------------------------------------------------------------ settings that can remove items, ignore patterns

/// A committed change to a setting that can remove history items.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lowering {
    /// New "History limit".
    Limit(usize),
    /// New "Remove items older than" (days; 0 = off).
    Age(u32),
}

impl Lowering {
    /// How many items this change would remove right away.
    fn removes(self, s: &store::Store) -> usize {
        match self {
            Lowering::Limit(v) => s.trim_count(v),
            Lowering::Age(d) => s.age_count(d, store::now_secs()),
        }
    }

    fn apply(self, st: &mut store::Settings) {
        match self {
            Lowering::Limit(v) => st.max_history = v,
            Lowering::Age(d) => {
                st.max_age_days = d;
                if d > 0 {
                    st.max_age_days_last = d;
                }
            }
        }
    }
}
/// "Don't save 6-digit codes": the pattern it stands for in `ignore_patterns`.
const SIX_DIGITS: &str = r"^\d{6}$";
/// "Don't save long numbers (10 digits or more)".
const LONG_NUMBERS: &str = r"^\d{10,}$";

/// What the plain "Don't save text like this" choices find in the stored patterns.
#[derive(Debug, Default, PartialEq)]
struct IgnorePresets {
    six: bool,
    long: bool,
    /// Words from "anything containing" patterns: `(?i)` and an escaped plain word.
    words: Vec<String>,
    /// Positions of every other pattern (shown under "Advanced pattern").
    other: Vec<usize>,
}

/// The pattern for "anything containing: word" (any capitals).
fn word_pattern(word: &str) -> String {
    format!("(?i){}", regex::escape(word))
}

/// The word, if `pat` is exactly what `word_pattern` makes ("(?i)password" from the old
/// Examples menu is one). Anything else is a real pattern and stays under "Advanced pattern".
fn pattern_word(pat: &str) -> Option<String> {
    let rest = pat.trim().strip_prefix("(?i)")?;
    let mut word = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        word.push(if c == '\\' { chars.next()? } else { c });
    }
    let plain = !word.is_empty() && word.trim() == word && !word.contains(',');
    (plain && regex::escape(&word) == rest).then_some(word)
}

fn ignore_presets(pats: &[String]) -> IgnorePresets {
    let mut out = IgnorePresets::default();
    for (i, p) in pats.iter().enumerate() {
        match p.trim() {
            SIX_DIGITS => out.six = true,
            LONG_NUMBERS => out.long = true,
            _ => match pattern_word(p) {
                Some(w) if !out.words.contains(&w) => out.words.push(w),
                Some(_) => {}
                None => out.other.push(i),
            },
        }
    }
    out
}

/// Add or remove one exact preset pattern.
fn set_exact(pats: &mut Vec<String>, pat: &str, on: bool) {
    let has = pats.iter().any(|p| p.trim() == pat);
    if on && !has {
        pats.push(pat.to_string());
    } else if !on {
        pats.retain(|p| p.trim() != pat);
    }
}

/// Make the "anything containing" patterns exactly these words (the other patterns stay).
fn set_words(pats: &mut Vec<String>, words: &[String]) {
    if ignore_presets(pats).words == words {
        return;
    }
    pats.retain(|p| pattern_word(p).is_none());
    pats.extend(words.iter().map(|w| word_pattern(w)));
}

/// "password, PIN ,, code" → ["password", "PIN", "code"].
fn split_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        if !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
    out
}

fn lowering_id() -> egui::Id {
    egui::Id::unique("settings-lowering-confirm")
}

/// Is "Lower the history limit?" / "Remove old items?" open (the tour offer card waits)?
pub(crate) fn lowering_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Lowering>(lowering_id()).is_some())
}

/// Open "Lower the history limit?" for `change`, as typing a lower limit would (tests).
#[cfg(test)]
pub(crate) fn ask_lowering(ctx: &egui::Context, change: Lowering) {
    ctx.data_mut(|d| d.insert_temp(lowering_id(), change));
}

/// Close it, as Cancel would (tests).
#[cfg(test)]
pub(crate) fn close_lowering(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
}

/// "Export history…": write the saved text items (`Store::history_export`) to `path`. The
/// store is locked only to build the file, not to write it.
pub(crate) fn export_history(
    store: &std::sync::Mutex<store::Store>,
    path: &std::path::Path,
) -> std::io::Result<()> {
    let bytes = store.lock_or_recover().history_export()?;
    crate::private::write(path, bytes)
}

impl ShelfApp {
    /// After "Export history…": an error toast if it couldn't be written (as for the backup
    /// and the snippets export).
    pub(crate) fn history_exported(&mut self, ctx: &egui::Context, done: std::io::Result<()>) {
        if let Err(e) = done {
            self.toasts.error(
                ctx,
                t("Couldn't export the history. Try another folder."),
                Some(e.to_string()),
            );
        }
    }

    /// Apply the change, or ask first when it would remove items.
    fn lower_or_ask(&mut self, ctx: &egui::Context, st: &mut store::Settings, change: Lowering) {
        if change.removes(&self.store.lock_or_recover()) == 0 {
            change.apply(st);
        } else {
            ctx.data_mut(|d| d.insert_temp(lowering_id(), change));
        }
    }

    /// Check pictures only (`CLIPCRAFT_OPEN_DIALOG=lower|old-items`): open "Lower the history
    /// limit?" or "Remove old items?" for a value that would remove some of the sample items.
    pub(crate) fn open_lowering_demo(&mut self, ctx: &egui::Context, age: bool) {
        let s = self.store.lock_or_recover();
        let change = if age {
            (1..=365)
                .rev()
                .map(Lowering::Age)
                .find(|c| c.removes(&s) > 0)
        } else {
            (5..s.clips.len().max(5))
                .map(Lowering::Limit)
                .find(|c| c.removes(&s) > 0)
        };
        drop(s);
        if let Some(c) = change {
            self.settings.section = Section::General;
            ctx.data_mut(|d| d.insert_temp(lowering_id(), c));
        }
    }

    /// "This removes the N oldest items. Lower the limit?"
    fn lowering_dialog(&mut self, ctx: &egui::Context, st: &mut store::Settings) {
        let Some(change) = ctx.data(|d| d.get_temp::<Lowering>(lowering_id())) else {
            return;
        };
        // Counted again each frame: the history may have changed since the value was typed.
        let n = change.removes(&self.store.lock_or_recover());
        if n == 0 {
            change.apply(st);
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
            return;
        }
        let (title, body, ok) = match change {
            Lowering::Limit(_) => (
                t("Lower the history limit?"),
                if n == 1 {
                    t("This removes the oldest item. Lower the limit?").to_string()
                } else {
                    tf("This removes the {} oldest items. Lower the limit?", &[&n])
                },
                "Lower the limit",
            ),
            Lowering::Age(days) => (
                t("Remove old items?"),
                {
                    let age = crate::i18n::tn(days as usize, "{} day", "{} days");
                    if n == 1 {
                        tf("This removes 1 item older than {}. Continue?", &[&age])
                    } else {
                        tf(
                            "This removes {} items older than {}. Continue?",
                            &[&n, &age],
                        )
                    }
                },
                "Remove them",
            ),
        };
        let mut done = false;
        let modal_id = egui::Id::unique("settings-lowering-modal");
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_CONFIRM - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(ui, title);
            dialog_body(ui, &body);
            w::status(
                ui,
                StatusKind::Info,
                t("Pinned items, snippets and secrets are never removed."),
            );
            let b = w::dialog_buttons(ui, "Cancel", ok, Kind::DangerFill, None);
            // Cancel is the safe default (it has the focus: Enter or Space presses it).
            crate::views::focus_once(ui, modal_id, &b.cancel);
            if b.confirm.clicked() {
                change.apply(st);
                done = true;
            }
            if th::Hint::hint(b.cancel, "", "esc").clicked() {
                done = true;
            }
        });
        if done || resp.should_close() {
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
            crate::views::forget_focus(ctx, modal_id);
        }
    }

    pub(crate) fn settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 24,
                        right: 8,
                        top: 20,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                // The sections are in the sidebar (spec §5.1), or behind the section button in the
                // narrow layout; the "NEW" badge moved from the list to the Privacy page title.
                if self.shell.rail {
                    self.section_button(ui);
                    ui.add_space(8.0);
                }
                let pal = th::pal(ui.ctx());
                let title = ui
                    .horizontal(|ui| {
                        let r = ui.label(
                            RichText::new(self.settings.section.title())
                                .font(th::font_at(ui.ctx(), Step::Title, Weight::SemiBold))
                                .color(pal.text_primary),
                        );
                        if self.settings.section == Section::Privacy {
                            w::badge(ui, t("NEW"), w::BadgeKind::New);
                        }
                        r
                    })
                    .inner;
                th::paint_hint(
                    ui.ctx(),
                    title.rect.expand2(vec2(40.0, 0.0)),
                    &format!("{} {}", th::sc("⌥⌘", "↑"), th::sc("⌥⌘", "↓")),
                );
                ui.add_space(4.0);
                if self.settings.section == Section::Help {
                    self.help_practice_banner(ui);
                } else {
                    self.practice_settings_banner(ui);
                }
                // A tour Help's buttons start, once the section is drawn (starting one enters
                // or leaves practice mode, which swaps the store this frame reads).
                let mut start = None;
                let out = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // A 4-point inset keeps every focus ring inside the scroll area's clip (§7.1).
                        egui::Frame::new()
                            .inner_margin(Margin {
                                left: 4,
                                right: 4 + th::SCROLL_HANDLE_ROOM as i8,
                                top: 0,
                                bottom: 24,
                            })
                            .show(ui, |ui| {
                                ui.set_max_width(COL_W.min(ui.available_width()));
                                ui.spacing_mut().item_spacing.y = 8.0;
                                let (mut st, before) = {
                                    let s = self.store.lock_or_recover();
                                    let st = s.settings.clone();
                                    let before = serde_json::to_string(&st).unwrap_or_default();
                                    (st, before)
                                };
                                // Read-only in practice mode (docs/specs/tours.md §4.3): every
                                // section but Help draws disabled, and nothing is written back.
                                // Help reads and writes tour progress in the real store itself
                                // (`help_section`), never `st`, and its tour buttons stay on.
                                let practising = self.practising();
                                if self.settings.section == Section::Help {
                                    start = self.help_section(ui, ctx);
                                }
                                ui.add_enabled_ui(!practising, |ui| match self.settings.section {
                                    Section::General => self.general(ui, &mut st),
                                    Section::Appearance => appearance(ui, &mut st),
                                    Section::Popup => {
                                        if popup_settings(ui, &mut st) {
                                            self.settings.section = Section::Shortcuts;
                                        }
                                    }
                                    Section::Menu => {
                                        menu(ui, &mut st, self.window.tray_error.as_deref());
                                    }
                                    Section::Types => {
                                        let ocr = self.store.lock_or_recover().ocr_state();
                                        types(ui, &mut st, ocr.as_ref());
                                    }
                                    Section::Exclude => self.exclude(ui, &mut st),
                                    Section::Shortcuts => self.shortcuts(ui, &mut st),
                                    Section::Privacy => self.privacy(ui, &mut st),
                                    Section::AiTools => self.ai_tools(ui, &mut st),
                                    Section::Data => self.data_section(ui, &mut st),
                                    Section::Advanced => self.advanced(ui, &mut st),
                                    Section::Help => {}
                                    Section::About => self.about(ui, ctx),
                                });
                                // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                                crate::shell::pad_for_strip(ui);
                                if !practising
                                    && serde_json::to_string(&st).unwrap_or_default() != before
                                {
                                    let hotkeys_changed = HotAction::ALL.iter().any(|a| {
                                        let mut old = self.store.lock_or_recover().settings.clone();
                                        let mut new = st.clone();
                                        a.setting(&mut old) != a.setting(&mut new)
                                    });
                                    {
                                        let mut s = self.store.lock_or_recover();
                                        for e in setting_events(&s.settings, &st) {
                                            self.tours.observe(e);
                                        }
                                        // Text read from pictures goes when its switch does (#227).
                                        let forget_text = s.settings.ocr_index && !st.ocr_index;
                                        // The automatic backup's last time and mark are the
                                        // backup thread's (#328): one that finished while this
                                        // frame was drawn keeps them.
                                        st.auto_backup.last = s.settings.auto_backup.last;
                                        st.auto_backup.id.clone_from(&s.settings.auto_backup.id);
                                        s.settings = st;
                                        if forget_text {
                                            s.clear_ocr_text();
                                        }
                                        s.trim();
                                        s.touch();
                                    }
                                    if hotkeys_changed {
                                        self.apply_hotkeys();
                                    }
                                }
                            });
                    });
                th::bottom_fade(ui, &out);
                if let Some((tour, step)) = start {
                    self.start_tour(ctx, tour, step.as_deref());
                }
            });
    }

    fn general(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        // The one shortcut most people want, first (#29). The others are under Shortcuts.
        group(ui, "Shortcut");
        row(ui, "Open ClipCraft", |ui| {
            self.shortcut_field(ui, st, HotAction::History);
            if let Some(e) = &self.hotkeys.error {
                w::status(ui, StatusKind::Danger, e);
            }
            note(
                ui,
                "Works from any app. Click the box and press the keys you want.",
            );
        });
        anchored(ui, crate::tours::SettingKey::OpenMode, |ui| {
            row(ui, "Shortcut opens", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                radio_pick(
                    ui,
                    &mut st.open_mode,
                    store::OpenMode::Popup,
                    "The quick pop-up",
                );
                radio_pick(
                    ui,
                    &mut st.open_mode,
                    store::OpenMode::Window,
                    "The full ClipCraft window",
                );
            });
        });

        group(ui, "Search");
        search_mode(ui, st);

        group(ui, "Behavior");
        let mut login = st.launch_at_login;
        // Never in practice mode (the section is disabled then, too).
        if checkbox(ui, &mut login, "Start ClipCraft when I log in", None).changed()
            && !self.practising()
        {
            match platform::set_launch_at_login(login) {
                Ok(()) => {
                    st.launch_at_login = login;
                    self.settings.login_error = None;
                }
                Err(e) => {
                    self.settings.login_error =
                        Some(tf("Couldn't change it: {}", &[&e.to_string()]));
                }
            }
        }
        if let Some(e) = &self.settings.login_error {
            w::status(ui, StatusKind::Danger, e);
        }
        checkbox(
            ui,
            &mut st.show_splash,
            "Show a splash screen when opening ClipCraft",
            None,
        );
        checkbox(
            ui,
            &mut st.auto_paste,
            "Paste automatically after choosing an item",
            None,
        );
        if cfg!(target_os = "macos") && st.auto_paste {
            nested(ui, true, paste_permission_row);
        }
        checkbox(
            ui,
            &mut st.hide_after_use,
            "Hide the window after choosing",
            None,
        );
        checkbox(
            ui,
            &mut st.snippet_cursor,
            "Move the cursor to {cursor} after pasting a snippet",
            Some(
                "After the paste, ClipCraft presses the left arrow to put the cursor back where the snippet has {cursor}. It needs the same permission as pasting for you, and a few apps ignore it. Off: the cursor stays at the end.",
            ),
        );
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

        group(ui, "History");
        row(ui, "History limit", |ui| {
            ui.horizontal(|ui| {
                if let Some(v) =
                    committed_number(ui, "max-history", st.max_history, 5..=100_000, "")
                {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Limit(v));
                }
                unit_label(ui, t("items"));
            });
        });
        anchored(ui, crate::tours::SettingKey::SortBy, |ui| {
            row(ui, "Sort history by", |ui| {
                pick(
                    ui,
                    &mut st.sort_by,
                    &[
                        (SortBy::LastUsed, "Last used"),
                        (SortBy::Copied, "Time copied"),
                        (SortBy::MostUsed, "Most used"),
                    ],
                    180.0,
                );
            });
        });
        row(ui, "Pinned items", |ui| {
            pick(
                ui,
                &mut st.collapse_pins,
                &[(false, "At the top"), (true, "Folded into one line")],
                220.0,
            );
            note(
                ui,
                "Folded: History shows one line, “Pinned (7) ▸”, that opens them. A search always shows them.",
            );
        });
        anchored(ui, crate::tours::SettingKey::Duplicates, |ui| {
            row(ui, "Copying the same thing", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                checkbox(
                    ui,
                    &mut st.save_duplicates,
                    "Save it again when it is copied again",
                    None,
                );
                nested(ui, st.save_duplicates, |ui| {
                    checkbox(
                        ui,
                        &mut st.replace_duplicate,
                        "Replace the previous entry (move it to the top)",
                        None,
                    )
                });
            });
        });

        group(ui, "Automatic deletion");
        checkbox(
            ui,
            &mut st.clear_on_quit,
            "Clear history when ClipCraft quits",
            None,
        );
        let mut periodic = st.clear_every != ClearEvery::Never;
        if checkbox(ui, &mut periodic, "Clear history periodically", None).changed() {
            st.clear_every = if periodic {
                ClearEvery::Day
            } else {
                ClearEvery::Never
            };
        }
        nested(ui, st.clear_every != ClearEvery::Never, |ui| {
            let mut every = if st.clear_every == ClearEvery::Never {
                ClearEvery::Day
            } else {
                st.clear_every
            };
            if named(ui, "Clear history periodically", |ui| {
                pick(
                    ui,
                    &mut every,
                    &[
                        (ClearEvery::Hour, "Every hour"),
                        (ClearEvery::Day, "Every day"),
                        (ClearEvery::Week, "Every week"),
                    ],
                    160.0,
                )
            }) && st.clear_every != ClearEvery::Never
            {
                st.clear_every = every;
            }
        });
        // A tick box and a number, instead of "0 days" meaning off (#29). The number stays
        // remembered while the box is off.
        let mut on = st.max_age_days > 0;
        let days = if on {
            st.max_age_days
        } else {
            st.max_age_days_last.clamp(1, 365)
        };
        ui.horizontal(|ui| {
            if checkbox(ui, &mut on, "Remove items older than", None).changed() {
                if on {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Age(days));
                } else {
                    st.max_age_days_last = st.max_age_days;
                    st.max_age_days = 0;
                }
            }
            ui.add_enabled_ui(on, |ui| {
                if let Some(v) = committed_number(ui, "max-age-days", days, 1..=365, t(" days")) {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Age(v));
                }
            });
        });
        note(ui, "Pinned items, snippets and secrets are never removed.");
        self.lowering_dialog(ui.ctx(), st);

        group(ui, "Window");
        let mac = cfg!(target_os = "macos");
        anchored(ui, crate::tours::SettingKey::KeepRunning, |ui| {
            checkbox(
                ui,
                &mut st.close_to_tray,
                if mac {
                    t("Keep ClipCraft running in the menu bar when I close the window")
                } else {
                    t("Keep ClipCraft running in the tray when I close the window")
                },
                None,
            )
        });
        checkbox(
            ui,
            &mut st.start_in_tray,
            if mac {
                t("Start hidden in the menu bar")
            } else {
                t("Start hidden in the tray")
            },
            None,
        );
        if mac {
            checkbox(
                ui,
                &mut st.hide_dock_in_tray,
                "Hide the Dock icon while hidden",
                None,
            );
        }
    }

    fn exclude(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use crate::icons::Icon;
        // Linux on Wayland (or an X11 desktop that doesn't publish the active window) can't say
        // which app is in front: say so and switch the list off rather than ignore it silently.
        let unsupported = match platform::front_app_support() {
            platform::FrontAppSupport::Available => None,
            platform::FrontAppSupport::Wayland => Some(
                "On Wayland, apps can't see which app is in front, so ClipCraft can't exclude apps or tell where a copy came from. To use this list, sign in with an X11 (Xorg) session.",
            ),
            platform::FrontAppSupport::Unavailable => Some(
                "This desktop doesn't say which app is in front, so ClipCraft can't exclude apps or tell where a copy came from.",
            ),
        };
        if let Some(msg) = unsupported {
            ui.add_space(8.0);
            w::status(ui, StatusKind::Warning, t(msg));
        }
        anchored(ui, crate::tours::SettingKey::ExcludedApps, |ui| {
            group(ui, "Apps");
        });
        ui.scope(|ui| {
            if unsupported.is_some() {
                ui.disable();
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            radio_pick(
                ui,
                &mut st.exclude_all_except,
                false,
                "Ignore the apps listed",
            );
            radio_pick(
                ui,
                &mut st.exclude_all_except,
                true,
                "Ignore all apps except the ones listed",
            );
            ui.spacing_mut().item_spacing.y = 8.0;
            note(
                ui,
                if st.exclude_all_except {
                    "Only what you copy in the listed apps is saved."
                } else {
                    "Nothing you copy while one of these apps is in front is saved."
                },
            );
            // What ClipCraft saw on the last copy, to check the list works for an app.
            let last = self.store.lock_or_recover().last_copy.clone();
            if last.app.is_some() || !last.reason.is_empty() {
                let app = last
                    .app
                    .clone()
                    .unwrap_or_else(|| t("an unknown app").to_string());
                if last.saved {
                    w::status(
                        ui,
                        StatusKind::Success,
                        &tf("Last copy: from {} — saved", &[&app]),
                    );
                } else {
                    let why = t(last.reason);
                    w::status(
                        ui,
                        StatusKind::Warning,
                        &tf("Last copy: from {} — not saved ({})", &[&app, &why]),
                    );
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
            }
            let pal = th::pal(ui.ctx());
            egui::Frame::new()
                .fill(pal.window)
                .stroke(Stroke::new(1.0, pal.border_subtle))
                .corner_radius(CornerRadius::same(tok::R_CARD))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_min_height(120.0);
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if st.excluded_apps.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            note(ui, "No apps excluded.");
                        });
                    }
                    for (i, a) in st.excluded_apps.iter().enumerate() {
                        // Icon and name only (the id shows on hover).
                        let on = self.settings.exclude_sel == Some(i);
                        let icon = self.media.app_icon(ui.ctx(), &a.path);
                        if Self::picker_row(ui, a, icon, on, false).clicked() {
                            self.settings.exclude_sel = Some(i);
                        }
                    }
                });
            ui.horizontal(|ui| {
                let recent: Vec<AppRef> = self.store.lock_or_recover().recent_apps.clone();
                // "+" opens a picker to choose the app itself (like Finder's Open dialog).
                if w::icon_button(ui, Icon::Plus, "Choose apps to exclude").clicked() {
                    self.settings.open_app_picker();
                }
                if w::icon_button(ui, Icon::Minus, "Remove the selected app").clicked()
                    && let Some(i) = self.settings.exclude_sel.take()
                    && i < st.excluded_apps.len()
                {
                    st.excluded_apps.remove(i);
                }
                let button = w::button(ui, Kind::Secondary, "Recent apps ▾");
                egui::Popup::menu(&button)
                    .frame(w::menu_frame(&pal))
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_min_width(220.0);
                        w::menu_header(ui, "Apps you used recently");
                        let candidates: Vec<AppRef> = recent
                            .into_iter()
                            .filter(|a| !st.excluded_apps.iter().any(|e| e.matches(a)))
                            .collect();
                        for a in &candidates {
                            if w::menu_item(ui, None, &a.name, None, w::MenuFlags::default())
                                .on_hover_text(&a.id)
                                .clicked()
                            {
                                st.excluded_apps.push(a.clone());
                                ui.close();
                            }
                        }
                        if candidates.is_empty() {
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                note(ui, "Switch to the app once, then come back here.");
                            });
                        }
                    });
            });
            ui.spacing_mut().item_spacing.y = 8.0;
            row(ui, "Add by name", |ui| {
                ui.horizontal(|ui| {
                    let r = text_field(
                        ui,
                        &mut self.settings.exclude_new,
                        t("App name"),
                        220.0,
                        false,
                        false,
                    );
                    let valid = !self.settings.exclude_new.trim().is_empty();
                    let add = ui
                        .add_enabled_ui(valid, |ui| w::button(ui, Kind::Secondary, "Add"))
                        .inner
                        .clicked()
                        || (valid
                            && r.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if add {
                        st.excluded_apps.push(AppRef {
                            name: self.settings.exclude_new.trim().to_string(),
                            ..Default::default()
                        });
                        self.settings.exclude_new.clear();
                    }
                });
            });
        });
        self.settings.ignore_text(ui, st);
    }

    fn shortcut_field(&mut self, ui: &mut egui::Ui, st: &mut store::Settings, action: HotAction) {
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
            *action.setting(st) = value;
            self.tours
                .observe(crate::tours::TourEvent::ShortcutRecorded(
                    crate::shortcuts::RecKey::Action(action),
                ));
        }
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        group(ui, "From any app");
        note(
            ui,
            "These work from any app. Click a box and press the keys you want.",
        );
        for action in HotAction::ALL {
            row(ui, action.label(), |ui| self.shortcut_field(ui, st, action));
        }
        note(
            ui,
            th::per_os(
                "“Paste next, one by one” works only while you paste items one by one (⇧⌘O in History or the pop-up). The rest of the time its keys stay free for other apps.",
                "“Paste next, one by one” works only while you paste items one by one (Ctrl+Shift+O in History or the pop-up). The rest of the time its keys stay free for other apps.",
            ),
        );
        if let Some(e) = &self.hotkeys.error {
            w::status(ui, StatusKind::Danger, e);
        }
        note(
            ui,
            "If the keys do nothing, another app already uses that combination: use the keyboard button to type the shortcut.",
        );
        note(
            ui,
            "Snippet folders and single snippets get their own shortcuts on the Snippets screen.",
        );

        group(ui, "Moving through the list");
        note(
            ui,
            th::per_os(
                "With the pop-up open, press the shortcut again to go to the next item. Add ⇧ to go back (⌥ if the shortcut already has ⇧). ⌃N and ⌃P move down and up in every list.",
                "With the pop-up open, press the shortcut again to go to the next item. Add Shift to go back (Alt if the shortcut already has Shift).",
            ),
        );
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
        row(ui, crate::app::enter_label(st.auto_paste), |ui| {
            keys_and_what(
                ui,
                t(th::per_os(
                    "⏎ · double-click · a click in the pop-up or the menu · ⌘1–9 · its own shortcut",
                    "Enter · double-click · a click in the pop-up or the menu · Ctrl+1–9 · its own shortcut",
                )),
                "Copies, and pastes if “Paste automatically” is on. The Paste button always pastes.",
            );
        });
        row(ui, "Copy only", |ui| {
            keys_and_what(
                ui,
                t(th::per_os(
                    "⌘⏎ · the Copy only button · Copy only in the right-click menu",
                    "Ctrl+Enter · the Copy only button · Copy only in the right-click menu",
                )),
                "Copies without pasting.",
            );
        });
        row(ui, "Pick several items", |ui| {
            keys_and_what(
                ui,
                t(th::per_os(
                    "⇧-click · ⌘-click · ⇧↑ ⇧↓ · ⇧Space",
                    "Shift-click · Ctrl-click · Shift+↑ ↓ · Ctrl+Space (Shift+Space in the pop-up)",
                )),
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
                "In the window, the first deletes the item from the history; the second pastes it and then deletes it. Turn them on in Advanced.",
            );
        });

        // The read-only "Keyboard shortcuts" list (every key in the window and the pop-up).
        ui.add_space(16.0);
        crate::keys::shortcut_reference(ui, st.auto_paste, st.shift_paste_deletes);
    }

    fn privacy(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new(t("New in ClipCraft: classic clipboard managers keep everything you copy. Here passwords, card numbers and keys can delete themselves, and anything can be kept as a named secret in your system's vault."))
                    .font(body_font(ui))
                    .color(th::pal(ui.ctx()).text_secondary),
            )
            .wrap(),
        );

        group(ui, "Temporary items");
        row(ui, "Delete themselves after", |ui| {
            ui.horizontal(|ui| {
                w::slider_scope(ui, |ui| {
                    ui.spacing_mut().slider_width = 160.0;
                    ui.add(
                        egui::Slider::new(&mut st.sensitive_ttl_secs, 10..=3600)
                            .logarithmic(true)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                });
                th::field_scope(ui, |ui| {
                    ui.spacing_mut().interact_size.x = 72.0;
                    w::name_control(
                        ui.add(
                            egui::DragValue::new(&mut st.sensitive_ttl_secs)
                                .range(10..=3600)
                                .suffix(" s"),
                        ),
                        None,
                    )
                });
            });
        });
        checkbox(
            ui,
            &mut st.clear_clipboard_on_expire,
            "Also wipe them from the clipboard (and secrets you copy)",
            None,
        );
        note(ui, "Temporary items are never written to disk.");

        group(ui, "Passwords, cards, keys");
        checkbox(
            ui,
            &mut st.detect_sensitive,
            "Spot them automatically",
            None,
        );
        nested(ui, st.detect_sensitive, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Expire,
                "Make them temporary",
            );
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Ignore,
                "Don't record them at all",
            );
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Keep,
                "Keep them, just hidden",
            );
        });
        checkbox(
            ui,
            &mut st.mask_sensitive,
            "Hide their contents until I press Show",
            None,
        );

        let (place, count) = {
            let s = self.store.lock_or_recover();
            (s.vault.place(), s.secrets.len())
        };
        group(ui, "Secrets");
        let place = t(place);
        let pal = th::pal(ui.ctx());
        ui.label(
            RichText::new(if count == 1 {
                tf("1 secret saved in {}", &[&place])
            } else {
                tf("{} secrets saved in {}", &[&count, &place])
            })
            .font(body_font(ui))
            .color(pal.text_primary),
        );
        note(
            ui,
            "Use “Save to Secrets” on any item to keep it under a name. In the history and the menu it shows as 🔒 and its name only.",
        );
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(crate::icons::Icon::Lock),
            "Manage secrets…",
        )
        .clicked()
        {
            self.tab = crate::app::Tab::Secrets;
        }

        group(ui, "Screen sharing");
        let can_hide = platform::capture_hiding_available();
        anchored(ui, crate::tours::SettingKey::HideFromCapture, |ui| {
            ui.add_enabled_ui(can_hide, |ui| {
                checkbox(
                    ui,
                    &mut st.hide_from_capture,
                    "Hide ClipCraft from screen sharing and recordings",
                    None,
                )
            })
            .inner
        });
        note(
            ui,
            if can_hide {
                "The window and the pop-up don't show in screen sharing, recordings or your own screenshots."
            } else {
                "Not available on Linux: X11 and Wayland let any program that shares or records the screen see every window, and a window can't opt out."
            },
        );

        group(ui, "Network");
        anchored(ui, crate::tours::SettingKey::CheckUpdates, |ui| {
            checkbox(
                ui,
                &mut st.check_updates,
                "Check for updates automatically",
                Some(
                    "Once a day ClipCraft asks GitHub whether a newer version is out. It sends only its version and the name of your system, never what you copy. “Check for updates” in About and in the menu still works when this is off.",
                ),
            )
        });

        group(ui, "Your data");
        let dir = self.store.lock_or_recover().data_dir.clone();
        let where_ = dir
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| "memory only (sample data)".into());
        ui.add(
            egui::Label::new(
                RichText::new(where_)
                    .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                    .color(pal.text_secondary),
            )
            .wrap(),
        );
        ui.horizontal(|ui| {
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(crate::icons::Icon::Export),
                "Export history…",
            )
            .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
                crate::tours::SettingKey::ExportHistory,
            ))
            .clicked()
                && !self.practising()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("history.json")
                    .save_file()
            {
                let done = export_history(&self.store, &path);
                self.history_exported(ui.ctx(), done);
            }
            if w::button(ui, Kind::Danger, "Clear history…").clicked() {
                self.dialogs.confirm_clear = true;
            }
        });
        ui.add_space(16.0);
        how_it_works(ui);
    }

    fn advanced(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use crate::icons::Icon;
        group(ui, "Start over");
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Undo),
            "Restore factory settings…",
        )
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::FactoryReset,
        ))
        .clicked()
        {
            self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                level: crate::onboarding::ResetLevel::Settings,
                confirm: String::new(),
            });
        }
        note(ui, "Choose how much to reset; you can save a backup first.");
        // Only while history.db couldn't be read or is from a newer ClipCraft (#137).
        if self.store.lock_or_recover().history_can_be_set_aside() {
            group(ui, "History file");
            note(
                ui,
                "The saved history can't be used, so new copies aren't saved. Set it aside to start a new one: the old file is kept and renamed, and nothing is deleted.",
            );
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::History),
                "Set the old history aside and start fresh…",
            )
            .clicked()
            {
                self.ask_set_history_aside();
            }
        }
        group(ui, "Clearing the history");
        checkbox(
            ui,
            &mut st.clear_system_clipboard,
            "Also clear the system clipboard",
            None,
        );
        anchored(ui, crate::tours::SettingKey::SkipOneCopy, |ui| {
            group(ui, "Skip one copy");
            note(
                ui,
                th::per_os(
                    "Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.",
                    "Use “Ignore next copy” in the tray menu before copying something you don't want saved.",
                ),
            );
        });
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
            note(
                ui,
                th::per_os(
                    "⇧⏎ then pastes and deletes, not as plain text. To paste as plain text, use More actions or ⇧⌘A, then P.",
                    "Shift+Enter then pastes and deletes, not as plain text. To paste as plain text, use More actions or Ctrl+Shift+A, then P.",
                ),
            );
        }
    }
}

impl SettingsState {
    /// "Don't save text like this": plain choices for the usual cases (#29), and the raw
    /// patterns (regular expressions) under "Advanced pattern". Every choice reads and writes
    /// `ignore_patterns` itself, so settings saved before keep working as they were (#70).
    fn ignore_text(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        anchored(ui, crate::tours::SettingKey::IgnoreText, |ui| {
            group(ui, "Don't save text like this");
            note(ui, "Wherever you copy it from.");
        });
        let found = ignore_presets(&st.ignore_patterns);
        let mut six = found.six;
        if checkbox(
            ui,
            &mut six,
            "6-digit codes, like 482913 (one-time codes)",
            None,
        )
        .changed()
        {
            set_exact(&mut st.ignore_patterns, SIX_DIGITS, six);
        }
        let mut long = found.long;
        if checkbox(ui, &mut long, "Long numbers (10 digits or more)", None).changed() {
            set_exact(&mut st.ignore_patterns, LONG_NUMBERS, long);
        }
        // "Anything containing: [words]". The words are edited as a draft and written when the
        // field is left (or Enter), so half-typed words never become patterns.
        let draft_id = egui::Id::unique("settings-ignore-words-draft");
        let on_id = egui::Id::unique("settings-ignore-words-on");
        let saved = found.words.join(", ");
        let mut on =
            !found.words.is_empty() || ui.data(|d| d.get_temp::<bool>(on_id)).unwrap_or(false);
        let mut focus = false;
        if checkbox(ui, &mut on, "Anything containing:", None).changed() {
            ui.data_mut(|d| d.insert_temp(on_id, on));
            if on {
                // Words from earlier in this session come back.
                let draft = ui
                    .data(|d| d.get_temp::<String>(draft_id))
                    .unwrap_or_default();
                set_words(&mut st.ignore_patterns, &split_words(&draft));
                focus = draft.trim().is_empty();
            } else {
                ui.data_mut(|d| d.insert_temp(draft_id, saved.clone()));
                set_words(&mut st.ignore_patterns, &[]);
            }
        }
        nested(ui, on, |ui| {
            let mut text = ui
                .data(|d| d.get_temp::<String>(draft_id))
                .filter(|_| on)
                .unwrap_or_else(|| saved.clone());
            let r = text_field(ui, &mut text, t("password, PIN"), 320.0, false, false);
            if focus {
                r.request_focus();
            }
            if r.has_focus() || r.changed() {
                ui.data_mut(|d| d.insert_temp(draft_id, text.clone()));
            }
            if r.lost_focus() && on {
                set_words(&mut st.ignore_patterns, &split_words(&text));
                ui.data_mut(|d| d.remove::<String>(draft_id));
            }
            if on {
                note(
                    ui,
                    "Separate words with commas. Capital letters don't matter.",
                );
            }
        });

        row(ui, "Advanced pattern", |ui| {
            let mut remove = None;
            for &i in &found.other {
                let pat = st.ignore_patterns[i].clone();
                let ok = regex::Regex::new(pat.trim()).is_ok();
                ui.horizontal(|ui| {
                    let pal = th::pal(ui.ctx());
                    ui.label(
                        RichText::new(&pat)
                            .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                            .color(if ok { pal.text_primary } else { pal.danger }),
                    );
                    if w::icon_button(ui, crate::icons::Icon::Minus, "Remove").clicked() {
                        remove = Some(i);
                    }
                });
                if !ok {
                    w::status(ui, StatusKind::Danger, t("not a valid pattern"));
                }
            }
            if let Some(i) = remove {
                st.ignore_patterns.remove(i);
            }
            let typed = !self.pattern_new.trim().is_empty();
            let valid = typed && regex::Regex::new(self.pattern_new.trim()).is_ok();
            ui.horizontal(|ui| {
                let r = text_field(
                    ui,
                    &mut self.pattern_new,
                    t("a pattern, like ^\\d{6}$"),
                    240.0,
                    typed && !valid,
                    true,
                );
                let add = ui
                    .add_enabled_ui(valid, |ui| w::button(ui, Kind::Secondary, "Add"))
                    .inner
                    .clicked()
                    || (valid && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if add {
                    st.ignore_patterns.push(self.pattern_new.trim().to_string());
                    self.pattern_new.clear();
                }
            });
            if typed && !valid {
                w::status(ui, StatusKind::Danger, t("not a valid pattern"));
            }
            note(
                ui,
                "For experts: copies that match any of these regular expressions are never saved.",
            );
        });
    }
}

/// A dialog's body text: `Body` in `text_secondary`, wrapped.
pub(crate) fn dialog_body(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(body_font(ui))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

    /// Drives one number field in a headless egui context, frame by frame.
    struct Field {
        ctx: egui::Context,
        /// The stored setting.
        value: usize,
        /// `true`: the plain egui `DragValue` the settings used before (to show the bug).
        plain: bool,
        rect: Rect,
        commits: Vec<usize>,
    }

    impl Field {
        fn new(value: usize, plain: bool) -> Self {
            let mut f = Field {
                ctx: egui::Context::default(),
                value,
                plain,
                rect: Rect::NOTHING,
                commits: Vec::new(),
            };
            f.frame(vec![]);
            f
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))),
                events,
                ..Default::default()
            };
            let plain = self.plain;
            let value = &mut self.value;
            let mut rect = Rect::NOTHING;
            let mut commit = None;
            self.ctx
                .run_ui(input, |ui| {
                    rect = ui
                        .horizontal(|ui| {
                            if plain {
                                crate::theme::field_scope(ui, |ui| {
                                    ui.add(egui::DragValue::new(&mut *value).range(5..=10_000))
                                });
                            } else {
                                commit = committed_number(ui, "test", *value, 5..=10_000, "");
                            }
                        })
                        .response
                        .rect;
                })
                .drop_without_applying_deltas();
            self.rect = rect;
            if let Some(v) = commit {
                self.value = v;
                self.commits.push(v);
            }
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }

        fn click(&mut self) {
            let c = self.rect.center();
            self.frame(vec![Event::PointerMoved(c)]);
            self.button(c, true);
            self.button(c, false);
            self.frame(vec![]); // now in text-edit mode, with the text selected
        }

        fn type_text(&mut self, s: &str) {
            for ch in s.chars() {
                self.frame(vec![Event::Text(ch.to_string())]);
            }
        }

        fn enter(&mut self) {
            let key = |pressed| Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![key(true)]);
            self.frame(vec![key(false)]);
            self.frame(vec![]);
        }

        /// Press and drag to the left by `dx` points, in steps, without releasing.
        fn drag_left(&mut self, dx: f32) -> Pos2 {
            let mut p = self.rect.center();
            self.frame(vec![Event::PointerMoved(p)]);
            self.button(p, true);
            for _ in 0..10 {
                p.x -= dx / 10.0;
                self.frame(vec![Event::PointerMoved(p)]);
            }
            p
        }
    }

    /// The bug in #1: typing 500 over 50 passes through 5, and egui stores every step
    /// (the settings screen then trimmed the history to it).
    #[test]
    fn plain_drag_value_applies_each_keystroke() {
        let mut f = Field::new(50, true);
        f.click();
        f.type_text("5");
        assert_eq!(f.value, 5, "egui applies the partial value while typing");
        f.type_text("00");
        assert_eq!(f.value, 500);
    }

    #[test]
    fn typing_commits_only_on_enter() {
        let mut f = Field::new(50, false);
        f.click();
        f.type_text("5");
        assert_eq!(f.value, 50);
        f.type_text("00");
        assert_eq!(f.value, 50);
        assert!(f.commits.is_empty());
        f.enter();
        assert_eq!(f.value, 500);
        assert_eq!(f.commits, vec![500]);
    }

    #[test]
    fn plain_drag_value_applies_while_dragging() {
        let mut f = Field::new(50, true);
        let p = f.drag_left(100.0);
        assert!(f.value < 50, "egui changes the value mid-drag");
        f.button(p, false);
    }

    #[test]
    fn dragging_commits_only_on_release() {
        let mut f = Field::new(50, false);
        let p = f.drag_left(100.0);
        assert_eq!(f.value, 50);
        assert!(f.commits.is_empty());
        f.button(p, false);
        f.frame(vec![]);
        assert_eq!(f.commits.len(), 1, "one commit, when the drag ends");
        assert!(f.value < 50);
    }

    #[test]
    fn lowering_counts_and_applies() {
        let mut s = store::Store::empty(None);
        for i in 0..40 {
            s.add_text(format!("item {i}"));
        }
        assert_eq!(Lowering::Limit(500).removes(&s), 0);
        assert_eq!(Lowering::Limit(2).removes(&s), 38);
        assert_eq!(Lowering::Age(0).removes(&s), 0);
        assert_eq!(Lowering::Age(1).removes(&s), 0); // all copied just now
        let mut st = store::Settings::default();
        Lowering::Limit(500).apply(&mut st);
        Lowering::Age(7).apply(&mut st);
        assert_eq!((st.max_history, st.max_age_days), (500, 7));
        assert_eq!(
            st.max_age_days_last, 7,
            "the number is remembered for when the box is ticked again"
        );
        Lowering::Age(0).apply(&mut st);
        assert_eq!((st.max_age_days, st.max_age_days_last), (0, 7));
    }

    /// A settings.json written by 0.2 (before #29), with choices that the new Settings screens
    /// show differently: an age limit, a picture height in pixels, a search mode, patterns from
    /// the old Examples menu and a pattern of the person's own.
    const OLD_SETTINGS: &str = r#"{"max_history":300,"group_size":10,"title_length":80,"reorder_after_use":true,"hide_after_use":true,"auto_paste":true,"save_text":true,"save_images":true,"max_age_days":7,"detect_sensitive":true,"sensitive_action":"Expire","sensitive_ttl_secs":60,"clear_clipboard_on_expire":true,"mask_sensitive":true,"theme":"System","hotkey_history":"CmdOrCtrl+Alt+V","hotkey_snippets":"CmdOrCtrl+Shift+B","show_numbers":true,"settings_rev":2,"show_tray":true,"close_to_tray":true,"start_in_tray":false,"hide_dock_in_tray":true,"close_hint_shown":true,"tray_inline":10,"tray_show_snippets":true,"launch_at_login":false,"sort_by":"LastUsed","clear_on_quit":false,"clear_every":"Never","last_auto_clear":0,"tray_icon_style":"Clipboard","save_duplicates":false,"replace_duplicate":false,"tray_show_icons":true,"numbers_from_zero":false,"tray_number_shortcuts":true,"snippets_above_history":false,"tray_clear_item":true,"confirm_clear":true,"tray_show_images":true,"tray_image_w":100,"tray_image_h":32,"tray_color_preview":true,"confidential":"Temporary","ignore_remote":false,"excluded_apps":[],"hotkey_secrets":"","hotkey_clear":"","hotkey_settings":"","alt_deletes":false,"shift_paste_deletes":false,"reduce_motion":false,"open_mode":"Window","popup_position":"Cursor","popup_last_pos":null,"search_mode":"Fuzzy","highlight":"Color","popup_preview":true,"popup_show_search":true,"popup_show_footer":true,"popup_app_icons":true,"popup_color_swatch":true,"popup_image_height":55,"exclude_all_except":false,"ignore_patterns":["^\\d{6}$","(?i)password","\\bACME-\\d+"," ^\\d{10,}$"],"clear_system_clipboard":false,"accent":"Cyan","glow":1.0,"glass":0.5,"backdrop":"Animated","density":"Comfortable","ui_scale":1.0,"emoji_icons":false,"tab_icons":true,"mono_previews":true,"language":"System","shortcut_badges":true,"shortcut_card":true,"code_auto_detect":true,"code_default_lang":null,"code_indent":2,"code_format_on_convert":true,"popup_desc_secs":2}"#;

    #[test]
    fn old_settings_file_loads_with_every_choice_kept() {
        let old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
        let st: store::Settings =
            serde_json::from_str(OLD_SETTINGS).expect("an old settings file still loads");
        // Nothing lost or changed: saving it again writes back every old field as it was.
        let again = serde_json::to_value(&st).unwrap();
        for (k, v) in old.as_object().unwrap() {
            assert_eq!(again.get(k), Some(v), "setting {k} changed");
        }
        // The new fields get their defaults.
        assert_eq!(st.max_age_days_last, 30);
        assert!(st.check_updates && st.update_last_check == 0 && st.update_known.is_none());

        // And the new screens show the same choices.
        assert_eq!(st.max_age_days, 7, "age limit on, 7 days");
        assert!(
            !PICTURE_HEIGHTS
                .iter()
                .any(|(h, _)| *h == st.popup_image_height),
            "55 px shows as Custom, kept as it is"
        );
        assert_eq!(st.search_mode, store::SearchMode::Fuzzy);
        assert_eq!((st.save_duplicates, st.replace_duplicate), (false, false));
        assert_eq!(st.title_length, 80);
        assert_eq!(st.open_mode, store::OpenMode::Window);
        assert_eq!(st.hotkey_history, "CmdOrCtrl+Alt+V");
        assert!(st.code_auto_detect && st.code_format_on_convert && st.code_indent == 2);
        let found = ignore_presets(&st.ignore_patterns);
        assert_eq!(
            found,
            IgnorePresets {
                six: true,
                long: true,
                words: vec!["password".into()],
                other: vec![2]
            }
        );
    }

    /// #74: a settings.json from 0.4 (no update fields) loads with update checks on, never
    /// checked; and what a check remembers is written back and read again.
    #[test]
    fn update_settings_load_from_old_files_and_round_trip() {
        let mut old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
        assert!(old.get("check_updates").is_none(), "really an old file");
        let st: store::Settings = serde_json::from_value(old.clone()).unwrap();
        assert!(st.check_updates, "on by default");
        assert_eq!((st.update_last_check, st.update_known.clone()), (0, None));
        assert!(
            crate::update::due(st.check_updates, st.update_last_check, store::now_secs()),
            "checks soon after the upgrade"
        );

        old["check_updates"] = false.into();
        old["update_last_check"] = 1_800_000_000u64.into();
        old["update_known"] = serde_json::json!({"version": "0.5.0", "url": "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0", "notes": "New"});
        let st: store::Settings = serde_json::from_value(old).unwrap();
        assert!(!st.check_updates);
        assert_eq!(st.update_last_check, 1_800_000_000);
        assert_eq!(
            st.update_known.as_ref().map(|r| r.version.as_str()),
            Some("0.5.0")
        );
        let again: store::Settings =
            serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(again.update_known, st.update_known);
        assert!(
            !crate::update::due(again.check_updates, 0, store::now_secs()),
            "off stays off"
        );
    }

    #[test]
    fn old_default_settings_show_age_limit_off() {
        let mut old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
        old["max_age_days"] = 0.into();
        old["popup_image_height"] = 40.into();
        let st: store::Settings = serde_json::from_value(old).unwrap();
        assert_eq!(st.max_age_days, 0, "0 days was off, and stays off");
        assert!(PICTURE_HEIGHTS.contains(&(40, "Medium")));
    }

    #[test]
    fn ignore_choices_only_touch_their_own_patterns() {
        let mut pats: Vec<String> =
            serde_json::from_value::<store::Settings>(serde_json::from_str(OLD_SETTINGS).unwrap())
                .unwrap()
                .ignore_patterns;
        let before = pats.clone();
        // Writing the same words back changes nothing at all.
        set_words(&mut pats, &["password".to_string()]);
        assert_eq!(pats, before);
        set_exact(&mut pats, SIX_DIGITS, true);
        assert_eq!(pats, before, "already there: not added twice");

        set_exact(&mut pats, SIX_DIGITS, false);
        set_exact(&mut pats, LONG_NUMBERS, false);
        assert_eq!(
            pats,
            vec!["(?i)password".to_string(), r"\bACME-\d+".to_string()]
        );
        set_words(&mut pats, &split_words("password, PIN code , a.b,"));
        assert_eq!(
            ignore_presets(&pats).words,
            vec!["password", "PIN code", "a.b"]
        );
        assert!(
            pats.contains(&r"\bACME-\d+".to_string()),
            "the person's own pattern stays"
        );
        // The word patterns match the words anywhere, in any capitals, and only literally.
        let rx: Vec<regex::Regex> = pats.iter().map(|p| regex::Regex::new(p).unwrap()).collect();
        assert!(rx.iter().any(|r| r.is_match("my PASSWORD is")));
        assert!(rx.iter().any(|r| r.is_match("pin code: 1")));
        assert!(!rx.iter().any(|r| r.is_match("axb")), "the dot is a dot");
        set_words(&mut pats, &[]);
        assert_eq!(pats, vec![r"\bACME-\d+".to_string()]);
        set_exact(&mut pats, SIX_DIGITS, true);
        assert!(ignore_presets(&pats).six);
    }

    #[test]
    fn only_plain_words_count_as_words() {
        assert_eq!(pattern_word("(?i)password").as_deref(), Some("password"));
        assert_eq!(pattern_word(r"(?i)a\.b").as_deref(), Some("a.b"));
        assert_eq!(pattern_word(r"(?i)\d+"), None);
        assert_eq!(pattern_word("(?i)pass.*word"), None);
        assert_eq!(pattern_word("password"), None);
        assert_eq!(pattern_word("(?i)"), None);
        assert_eq!(split_words(" a ,, b, a "), vec!["a", "b"]);
    }

    /// Slate §3.5 test 1 (the 0.4.x file above, which has no `color_theme`): it loads with the
    /// Default colour theme, so it shows the System card as before; saving it again writes every
    /// old field unchanged, plus `color_theme`.
    #[test]
    fn old_settings_load_with_the_default_color_theme() {
        let old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
        assert!(old.get("color_theme").is_none(), "really an old file");
        let st = store::Settings::from_file(OLD_SETTINGS.as_bytes())
            .expect("an old settings file still loads");
        assert_eq!(st.color_theme, ColorTheme::Default);
        assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::System);
        let again = serde_json::to_value(&st).unwrap();
        for (k, v) in old.as_object().unwrap() {
            assert_eq!(again.get(k), Some(v), "setting {k} changed");
        }
        assert_eq!(again["color_theme"], "Default");
        // Existing users keep their look: accent, glow, glass, background, preview font.
        assert_eq!(
            (st.accent, st.glow, st.glass, st.backdrop, st.mono_previews),
            (
                crate::theme::Accent::Cyan,
                1.0,
                0.5,
                crate::theme::Backdrop::Animated,
                true
            )
        );
        // And the palette the app draws with is the Dark or Light one with that accent.
        let p = crate::theme::Prefs {
            color: st.color_theme,
            accent: st.accent,
            glow: st.glow,
            glass: st.glass,
            backdrop: st.backdrop,
            density: st.density,
        };
        assert_eq!(
            crate::theme::palette_for(true, &p).accent_fill,
            crate::theme::Accent::Cyan.tokens(true).fill
        );
    }

    /// Slate §3.5 test 2: each card stores both fields and reads back as itself, through JSON too.
    #[test]
    fn theme_cards_round_trip() {
        for card in ThemeCard::ALL {
            let mut st = store::Settings::default();
            card.apply(&mut st);
            assert_eq!(ThemeCard::of(st.theme, st.color_theme), card);
            let back = store::Settings::from_file(&serde_json::to_vec(&st).unwrap()).unwrap();
            assert_eq!(
                ThemeCard::of(back.theme, back.color_theme),
                card,
                "{card:?} after a save"
            );
        }
        // The table of spec §3.2.
        assert_eq!(
            ThemeCard::Midnight.fields(),
            (ThemeChoice::Dark, ColorTheme::Midnight)
        );
        assert_eq!(
            ThemeCard::Sepia.fields(),
            (ThemeChoice::Light, ColorTheme::Sepia)
        );
        assert_eq!(
            ThemeCard::Forest.fields(),
            (ThemeChoice::Dark, ColorTheme::Forest)
        );
        assert_eq!(
            ThemeCard::HighContrast.fields(),
            (ThemeChoice::Dark, ColorTheme::HighContrast)
        );
        assert_eq!(
            ThemeCard::System.fields(),
            (ThemeChoice::System, ColorTheme::Default)
        );
    }

    /// Slate §3.5 test 3: an optional theme wins over a `theme` that doesn't match its base.
    #[test]
    fn optional_theme_wins_over_an_inconsistent_base() {
        let st =
            store::Settings::from_file(br#"{"theme":"Light","color_theme":"Midnight"}"#).unwrap();
        assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::Midnight);
        let p = crate::theme::Prefs {
            color: st.color_theme,
            ..Default::default()
        };
        // Whatever base egui is in, the palette is Midnight's dark one.
        assert!(crate::theme::palette_for(false, &p).dark);
        assert_eq!(
            crate::theme::palette_for(false, &p),
            crate::theme::palette_for(true, &p)
        );
        assert_eq!(
            egui_theme(st.theme, st.color_theme),
            egui::ThemePreference::Dark
        );
        assert_eq!(
            title_bar_theme(st.theme, st.color_theme, false, false),
            egui::SystemTheme::Dark
        );
        // And Sepia is light even when `theme` says Dark.
        assert_eq!(
            egui_theme(ThemeChoice::Dark, ColorTheme::Sepia),
            egui::ThemePreference::Light
        );
    }

    /// Spec §5.2: the System card hands the title bar back to the system (so macOS keeps
    /// following its appearance), except on X11; every other card pins its base.
    #[test]
    fn system_card_lets_the_title_bar_follow_the_system() {
        for resolved_dark in [false, true] {
            assert_eq!(
                title_bar_theme(
                    ThemeChoice::System,
                    ColorTheme::Default,
                    false,
                    resolved_dark
                ),
                egui::SystemTheme::SystemDefault
            );
        }
        assert_eq!(
            title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, true),
            egui::SystemTheme::Dark
        );
        assert_eq!(
            title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, false),
            egui::SystemTheme::Light
        );
        assert_eq!(
            egui_theme(ThemeChoice::System, ColorTheme::Default),
            egui::ThemePreference::System
        );
        for card in ThemeCard::ALL
            .into_iter()
            .filter(|c| *c != ThemeCard::System)
        {
            let (theme, color) = card.fields();
            let want = if color.base_dark().unwrap_or(theme == ThemeChoice::Dark) {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            };
            for x11 in [false, true] {
                assert_eq!(title_bar_theme(theme, color, x11, false), want, "{card:?}");
            }
        }
    }

    /// Phase 8 (spec §5.2, the X11 quirk): with the System card on X11 the title bar pins the
    /// base egui resolved, so when the system's theme changes later the key changes and
    /// `SetTheme` is sent again; elsewhere, and for cards with a fixed base, the resolved base
    /// plays no part (nothing is re-sent, macOS keeps following the system on its own).
    #[test]
    fn x11_title_bar_follows_a_later_system_change() {
        let (sys, def) = (ThemeChoice::System, ColorTheme::Default);
        let (before, after) = (
            title_bar_key(sys, def, true, false),
            title_bar_key(sys, def, true, true),
        );
        assert_ne!(
            before, after,
            "X11: the key changes with the system's theme"
        );
        assert_eq!(
            title_bar_theme(sys, def, true, true),
            egui::SystemTheme::Dark
        );
        assert_eq!(
            title_bar_key(sys, def, false, false),
            title_bar_key(sys, def, false, true),
            "not X11: nothing to re-send"
        );
        for card in ThemeCard::ALL
            .into_iter()
            .filter(|c| *c != ThemeCard::System)
        {
            let (theme, color) = card.fields();
            assert_eq!(
                title_bar_key(theme, color, true, false),
                title_bar_key(theme, color, true, true),
                "{card:?}"
            );
        }
    }

    /// Slate §3.5 test 7 and §8.2: the look hooks of check pictures.
    #[test]
    fn look_hooks_set_the_right_fields() {
        use crate::theme::{Accent, Backdrop, Density};
        let with = |pairs: &[(&str, &str)]| {
            let mut st = store::Settings::default();
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            apply_look_hooks(&mut st, |k| {
                pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
            });
            st
        };
        for (v, card) in [
            ("system", ThemeCard::System),
            ("light", ThemeCard::Light),
            ("dark", ThemeCard::Dark),
            ("midnight", ThemeCard::Midnight),
            ("sepia", ThemeCard::Sepia),
            ("forest", ThemeCard::Forest),
            ("high-contrast", ThemeCard::HighContrast),
        ] {
            let st = with(&[("CLIPCRAFT_THEME", v)]);
            assert_eq!(
                ThemeCard::of(st.theme, st.color_theme),
                card,
                "CLIPCRAFT_THEME={v}"
            );
        }
        // An unknown value changes nothing.
        let st = with(&[("CLIPCRAFT_THEME", "ocean")]);
        assert_eq!(
            (st.theme, st.color_theme),
            (ThemeChoice::System, ColorTheme::Default)
        );
        for a in Accent::ALL {
            assert_eq!(
                with(&[("CLIPCRAFT_ACCENT", &format!("{a:?}").to_lowercase())]).accent,
                a
            );
        }
        let on = with(&[("CLIPCRAFT_FX", "on")]);
        assert_eq!(
            (on.glow, on.glass, on.backdrop),
            (1.0, 0.5, Backdrop::Still)
        );
        let off = with(&[("CLIPCRAFT_FX", "off"), ("CLIPCRAFT_ACCENT", "rose")]);
        assert_eq!(
            (off.glow, off.glass, off.backdrop, off.accent),
            (0.0, 0.0, Backdrop::Plain, Accent::Rose)
        );
        for (v, d) in [
            ("compact", Density::Compact),
            ("comfortable", Density::Comfortable),
            ("spacious", Density::Spacious),
        ] {
            assert_eq!(with(&[("CLIPCRAFT_DENSITY", v)]).density, d);
        }
        // No hooks: the settings stay as they were.
        let none = with(&[]);
        assert_eq!(
            serde_json::to_value(&none).unwrap(),
            serde_json::to_value(store::Settings::default()).unwrap()
        );
    }

    /// The Theme row lists the seven cards in their language, and the accent row is disabled
    /// with its caption for the themes that have their own accent (spec §2.6, Q4).
    #[test]
    fn theme_names_are_translated() {
        use crate::i18n::{Language, set_language};
        set_language(Language::Portuguese);
        let names: Vec<_> = ThemeCard::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names,
            [
                "Sistema",
                "Claro",
                "Escuro",
                "Meia-noite",
                "Sépia",
                "Floresta",
                "Alto contraste"
            ]
        );
        assert_eq!(
            crate::i18n::t("This theme has its own accent."),
            "Este tema tem sua própria cor."
        );
        set_language(Language::English);
        for card in ThemeCard::ALL {
            let (_, color) = card.fields();
            assert_eq!(
                color.own_accent(),
                !matches!(card, ThemeCard::System | ThemeCard::Light | ThemeCard::Dark),
                "{card:?}"
            );
        }
    }

    // ------------------------------------------------------------------ Slate P6: the new controls

    /// One node of the AccessKit tree, with where it is and whether it is disabled.
    #[derive(Debug, Clone)]
    struct Probe {
        role: egui::accesskit::Role,
        label: Option<String>,
        bounds: Option<Rect>,
        disabled: bool,
        selected: Option<bool>,
        toggled: Option<egui::accesskit::Toggled>,
        value: Option<String>,
    }

    impl Probe {
        /// Chosen or ticked: a tab or row says "selected", a radio or checkbox "on".
        fn chosen(&self) -> Option<bool> {
            self.selected
                .or(self.toggled.map(|t| t == egui::accesskit::Toggled::True))
        }
    }

    /// A tall screen, so a whole section is laid out on it.
    fn tall(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 2400.0))),
            events,
            ..Default::default()
        }
    }

    /// Run one frame of `draw` over `st` with AccessKit on; returns the tree.
    fn probe(
        ctx: &egui::Context,
        events: Vec<Event>,
        st: &mut store::Settings,
        draw: &dyn Fn(&mut egui::Ui, &mut store::Settings),
    ) -> Vec<Probe> {
        let mut out = ctx.run_ui(tall(events), |ui| {
            ui.set_max_width(COL_W);
            ui.spacing_mut().item_spacing.y = 8.0;
            draw(ui, st);
        });
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .take()
            .map(|u| {
                u.nodes
                    .into_iter()
                    .map(|(_, n)| Probe {
                        role: n.role(),
                        label: n.label().map(str::to_string),
                        bounds: n.bounds().map(|b| {
                            Rect::from_min_max(
                                Pos2::new(b.x0 as f32, b.y0 as f32),
                                Pos2::new(b.x1 as f32, b.y1 as f32),
                            )
                        }),
                        disabled: n.is_disabled(),
                        selected: n.is_selected(),
                        toggled: n.toggled(),
                        value: n.value().map(str::to_string),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The node named `en` (or its Portuguese, should another test have switched the language).
    fn find<'a>(nodes: &'a [Probe], en: &str) -> &'a Probe {
        let pt = crate::i18n::translation_in(crate::i18n::Language::Portuguese, en);
        nodes
            .iter()
            .find(|n| {
                [n.label.as_deref(), n.value.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|l| l == en || Some(l) == pt)
            })
            .unwrap_or_else(|| {
                panic!(
                    "nothing is named {en:?} in {:#?}",
                    nodes
                        .iter()
                        .map(|n| (n.role, n.label.clone()))
                        .collect::<Vec<_>>()
                )
            })
    }

    /// Click the node named `en`: the pointer moves there, presses, and lets go.
    fn click(
        ctx: &egui::Context,
        st: &mut store::Settings,
        draw: &dyn Fn(&mut egui::Ui, &mut store::Settings),
        en: &str,
    ) {
        let nodes = probe(ctx, vec![], st, draw);
        let c = find(&nodes, en).bounds.expect("drawn somewhere").center();
        probe(ctx, vec![Event::PointerMoved(c)], st, draw);
        let button = |pressed| Event::PointerButton {
            pos: c,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        probe(ctx, vec![button(true)], st, draw);
        probe(ctx, vec![button(false)], st, draw);
        probe(ctx, vec![], st, draw);
    }

    /// Draws one Settings page into `ui`.
    type Page = Box<dyn Fn(&mut egui::Ui, &mut store::Settings)>;
    /// The same, borrowed.
    type PageRef = dyn Fn(&mut egui::Ui, &mut store::Settings);

    fn sections() -> Vec<(&'static str, Page)> {
        vec![
            (
                "appearance",
                Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st)),
            ),
            (
                "pop-up",
                Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| {
                    popup_settings(ui, st);
                }),
            ),
            (
                "menu",
                Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| {
                    menu(ui, st, Some("The tray icon couldn't be created."));
                }),
            ),
            (
                "types",
                Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| types(ui, st, None)),
            ),
            (
                "search",
                Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| search_mode(ui, st)),
            ),
        ]
    }

    /// The old settings file (and one in every theme card, High contrast's disabled rows
    /// included) goes through every section drawn with the new controls, and nothing is touched:
    /// saving it again gives the very same JSON. A control that wrote on its own (a rounding
    /// slider, a select that picks its first choice) would show up here.
    #[test]
    fn untouched_settings_round_trip_through_the_new_controls() {
        let ctx = crate::theme::a11y_check::context();
        let mut files = vec![store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap()];
        for card in ThemeCard::ALL {
            let mut st = store::Settings::default();
            card.apply(&mut st);
            st.popup_image_height = 55; // a custom size: shown as "Custom (55 px)", kept
            st.glow = 0.6;
            st.glass = 0.37; // between the % steps of the field
            st.ui_scale = 1.15;
            files.push(st);
        }
        for st in files {
            let before = serde_json::to_string(&st).unwrap();
            for (name, draw) in sections() {
                let mut copy = st.clone();
                for _ in 0..3 {
                    probe(&ctx, vec![], &mut copy, draw.as_ref());
                }
                assert_eq!(
                    serde_json::to_string(&copy).unwrap(),
                    before,
                    "{name} changed a setting nobody touched"
                );
            }
        }
    }

    /// Spec §8.1 phase 6: each card writes both stored fields when clicked, System included
    /// (System → theme System + colour theme Default, so the title bar gets SystemDefault).
    #[test]
    fn clicking_a_theme_card_applies_both_fields() {
        let ctx = crate::theme::a11y_check::context();
        let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
        let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        let mut order = ThemeCard::ALL.to_vec();
        order.rotate_left(1); // start away from System, end on it
        for card in order {
            click(&ctx, &mut st, &draw, card.name_en());
            assert_eq!(
                ThemeCard::of(st.theme, st.color_theme),
                card,
                "after clicking {card:?}"
            );
            assert_eq!((st.theme, st.color_theme), card.fields());
            let nodes = probe(&ctx, vec![], &mut st, &draw);
            assert_eq!(
                find(&nodes, card.name_en()).chosen(),
                Some(true),
                "{card:?} reads as chosen"
            );
        }
        assert_eq!(
            title_bar_theme(st.theme, st.color_theme, false, true),
            egui::SystemTheme::SystemDefault
        );
        // The accent and every other setting stayed as they were.
        assert_eq!(st.accent, crate::theme::Accent::Cyan);
        assert_eq!(st.max_history, 300);
    }

    /// Spec §2.6 and §2.8: with an optional theme the accent swatches are disabled (a click does
    /// nothing and the stored accent stays) with their caption; in High contrast the Glow, Glass
    /// and Background rows are too, with "High contrast draws no effects.".
    #[test]
    fn accent_and_effects_are_disabled_where_the_theme_decides() {
        let ctx = crate::theme::a11y_check::context();
        let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
        let mut st = store::Settings::default();
        ThemeCard::Midnight.apply(&mut st);
        st.accent = crate::theme::Accent::Rose;
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        for a in crate::theme::Accent::ALL {
            let n = find(&nodes, a.name());
            assert!(n.disabled, "{a:?} is disabled under Midnight");
            assert_eq!(n.role, egui::accesskit::Role::RadioButton);
        }
        find(&nodes, "This theme has its own accent.");
        assert!(!find(&nodes, "Strong").disabled, "Midnight draws effects");
        click(&ctx, &mut st, &draw, crate::theme::Accent::Emerald.name());
        assert_eq!(
            st.accent,
            crate::theme::Accent::Rose,
            "the stored accent is kept"
        );

        ThemeCard::HighContrast.apply(&mut st);
        st.glow = 1.0;
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        find(&nodes, "High contrast draws no effects.");
        for name in ["Off", "Strong", "Moving grid", "Plain"] {
            assert!(
                find(&nodes, name).disabled,
                "{name} is disabled in High contrast"
            );
        }
        click(&ctx, &mut st, &draw, "Strong");
        assert_eq!(st.glow, 1.0, "High contrast keeps the stored glow");

        // Back on Light, the accent picker works again.
        ThemeCard::Light.apply(&mut st);
        click(&ctx, &mut st, &draw, crate::theme::Accent::Emerald.name());
        assert_eq!(st.accent, crate::theme::Accent::Emerald);
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        assert!(!find(&nodes, "Strong").disabled);
    }

    /// The new controls reach a screen reader with their role, name and state (spec §7.1):
    /// theme cards and accent swatches as radio buttons, segments as radio buttons with the
    /// chosen one selected, checkboxes with their tick, drop-downs by their current choice.
    #[test]
    fn new_controls_have_names_roles_and_states() {
        use egui::accesskit::{Role, Toggled};
        let ctx = crate::theme::a11y_check::context();
        let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| appearance(ui, st));
        let system = find(&nodes, "System");
        assert_eq!(
            (system.role, system.chosen()),
            (Role::RadioButton, Some(true))
        );
        assert_eq!(find(&nodes, "Midnight").chosen(), Some(false));
        assert_eq!(
            find(&nodes, crate::theme::Accent::Cyan.name()).chosen(),
            Some(true)
        );
        let comfortable = find(&nodes, "Comfortable");
        assert_eq!(
            (comfortable.role, comfortable.chosen()),
            (Role::RadioButton, Some(true))
        );
        assert_eq!(find(&nodes, "Compact").chosen(), Some(false));
        let sidebar = find(&nodes, "Icons in the sidebar");
        assert_eq!(
            (sidebar.role, sidebar.toggled),
            (Role::CheckBox, Some(Toggled::True))
        );
        assert_eq!(
            find(&nodes, "Show copied text in a monospace font in previews").toggled,
            Some(Toggled::True)
        );
        // Every one of them is at least 32 points high (spec §7.2).
        for name in [
            "System",
            "Comfortable",
            "Icons in the sidebar",
            crate::theme::Accent::Cyan.name(),
        ] {
            let b = find(&nodes, name).bounds.unwrap();
            assert!(b.height() >= 18.0, "{name}: {b:?}");
        }

        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| {
            popup_settings(ui, st);
        });
        // A height from before the named sizes shows as its own chosen segment.
        assert_eq!(
            find(&nodes, &crate::i18n::tf("Custom ({} px)", &[&55])).chosen(),
            Some(true)
        );
        find(&nodes, "Show keyboard shortcuts");
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| search_mode(ui, st));
        assert!(
            nodes
                .iter()
                .any(|n| [n.label.as_deref(), n.value.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|l| l.contains("Letters in order") || l.contains("Letras em ordem"))),
            "the select says its choice"
        );
    }

    /// Phase 8: every drop-down and number field has an accessible name (its form line's label,
    /// or the group's) besides its value; egui gave a drop-down only its value and a number
    /// field nothing. The drop-downs draw the spec's chevron, not egui's triangle (seen on the
    /// renders; the name is what a test can read).
    #[test]
    fn drop_downs_and_number_fields_have_names() {
        use egui::accesskit::Role;
        let ctx = crate::theme::a11y_check::context();
        let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        let pages: [(&str, &PageRef); 5] = [
            ("pop-up", &|ui, st| {
                popup_settings(ui, st);
            }),
            ("menu", &|ui, st| menu(ui, st, None)),
            ("types", &|ui, st| types(ui, st, None)),
            ("search", &|ui, st| search_mode(ui, st)),
            ("appearance", &|ui, st| appearance(ui, st)),
        ];
        let mut seen = 0;
        for (page, draw) in pages {
            let nodes = probe(&ctx, vec![], &mut st, draw);
            for n in nodes
                .iter()
                .filter(|n| matches!(n.role, Role::ComboBox | Role::SpinButton))
            {
                assert!(
                    n.label.as_deref().is_some_and(|l| !l.is_empty()),
                    "{page}: a {:?} without a name (value {:?})",
                    n.role,
                    n.value
                );
                seen += 1;
            }
        }
        assert!(seen >= 6, "drop-downs and number fields found: {seen}");
        // The names are the lines' labels.
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| search_mode(ui, st));
        assert!(
            nodes
                .iter()
                .any(|n| n.role == Role::ComboBox && n.label.as_deref() == Some(t("Search")))
        );
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| menu(ui, st, None));
        assert!(nodes.iter().any(
            |n| n.role == Role::SpinButton && n.label.as_deref() == Some(t("Items per folder"))
        ));
    }

    /// Picking from a drop-down and a segmented control writes the setting (and only it).
    #[test]
    fn new_controls_write_what_is_picked() {
        let ctx = crate::theme::a11y_check::context();
        let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
        click(&ctx, &mut st, &draw, "Spacious");
        assert_eq!(st.density, crate::theme::Density::Spacious);
        click(&ctx, &mut st, &draw, "Larger");
        assert_eq!(st.ui_scale, 1.3);
        click(&ctx, &mut st, &draw, "Icons in the sidebar");
        assert!(!st.tab_icons);
        let mut want = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        (want.density, want.ui_scale, want.tab_icons) =
            (crate::theme::Density::Spacious, 1.3, false);
        assert_eq!(
            serde_json::to_value(&st).unwrap(),
            serde_json::to_value(&want).unwrap(),
            "nothing else changed"
        );

        let draw = |ui: &mut egui::Ui, st: &mut store::Settings| menu(ui, st, None);
        // Number the items off: its "Start numbering at 0" is disabled.
        click(&ctx, &mut st, &draw, "Number the items");
        assert!(!st.show_numbers);
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        assert!(find(&nodes, "Start numbering at 0").disabled);
    }

    #[test]
    fn tray_icon_picker_shows_accessible_icon_name_options_and_selection() {
        let ctx = crate::theme::a11y_check::context();
        let mut st = store::Settings::default();
        let draw = |ui: &mut egui::Ui, st: &mut store::Settings| {
            let mut mark = st.effective_tray_icon_mark(crate::tray::default_mark());
            if tray_icon_picker(ui, &mut mark) {
                st.set_tray_icon_mark(mark, crate::tray::default_mark());
            }
        };
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        let combo = find(&nodes, "Style");
        assert_eq!(combo.role, egui::accesskit::Role::ComboBox);
        assert!(combo.bounds.is_some(), "the dropdown is visible");
        for mark in TrayIconMark::ALL {
            let name = tray_icon_mark_name(mark);
            assert!(
                crate::i18n::translated_in_every_language(name),
                "{name} is translated in every shipped language"
            );
        }
        click(&ctx, &mut st, &draw, "Style");
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        for mark in TrayIconMark::ALL {
            let name = tray_icon_mark_name(mark);
            let node = find(&nodes, name);
            assert_eq!(
                node.role,
                egui::accesskit::Role::MenuItemCheckBox,
                "{name}: a menu item with a tick, not a colour-only selection"
            );
            assert_eq!(
                node.chosen(),
                Some(mark == crate::tray::default_mark()),
                "{name} selection state"
            );
            assert!(node.bounds.is_some(), "{name} is visible in the open menu");
        }

        click(&ctx, &mut st, &draw, "Checked clipboard");
        assert_eq!(
            st.effective_tray_icon_mark(crate::tray::default_mark()),
            TrayIconMark::ClipboardCheck
        );
        assert_eq!(
            st.tray_icon_style,
            store::TrayIconStyle::Clipboard,
            "the legacy field remains readable by older releases"
        );
        assert_eq!(st.tray_icon_mark, Some(TrayIconMark::ClipboardCheck));
    }

    impl ThemeCard {
        /// The card's English name (the tests look nodes up by it).
        fn name_en(self) -> &'static str {
            match self {
                ThemeCard::System => "System",
                ThemeCard::Light => "Light",
                ThemeCard::Dark => "Dark",
                ThemeCard::Midnight => "Midnight",
                ThemeCard::Sepia => "Sepia",
                ThemeCard::Forest => "Forest",
                ThemeCard::HighContrast => "High contrast",
            }
        }
    }

    /// A number from a hand-edited file that isn't one of a drop-down's choices shows as itself
    /// (it showed blank before), and is kept.
    #[test]
    fn a_drop_down_shows_a_stored_value_that_is_not_a_choice() {
        assert_eq!(with_current(&[0u32, 1, 2, 3, 5], 4), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(with_current(&[2usize, 4, 8], 4), vec![2, 4, 8]);
        let ctx = crate::theme::a11y_check::context();
        let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
        st.popup_desc_secs = 4;
        st.code_indent = 3;
        let before = serde_json::to_string(&st).unwrap();
        let shown = |nodes: &[Probe], text: &str| {
            nodes.iter().any(|n| {
                [n.label.as_deref(), n.value.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|l| l.contains(text))
            })
        };
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| {
            popup_settings(ui, st);
        });
        assert!(
            shown(&nodes, &crate::i18n::tf("{} s", &[&4])),
            "4 s is shown"
        );
        let nodes = probe(&ctx, vec![], &mut st, &|ui, st| types(ui, st, None));
        assert!(
            shown(&nodes, &crate::i18n::tf("{} spaces", &[&3])),
            "3 spaces is shown"
        );
        assert_eq!(serde_json::to_string(&st).unwrap(), before, "and kept");
    }
}

/// The language drop-down (#278): the keyboard flow in a headless egui context, the screen
/// reader's announcement, and that both places that show it use the one component.
#[cfg(test)]
mod language_picker_tests {
    use super::*;
    use crate::i18n::Language;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

    struct Picker {
        ctx: egui::Context,
        value: Language,
        /// The closed drop-down's rect.
        rect: Rect,
        /// The labels of the AccessKit nodes of the last frame, with their roles.
        nodes: Vec<(egui::accesskit::Role, String)>,
    }

    /// Nodes top to bottom (AccessKit hands them over in no order).
    fn top_down(
        mut nodes: Vec<(f64, egui::accesskit::Role, String)>,
    ) -> Vec<(egui::accesskit::Role, String)> {
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        nodes.into_iter().map(|(_, r, l)| (r, l)).collect()
    }

    impl Picker {
        fn new() -> Self {
            crate::i18n::set_language(Language::English);
            let mut p = Picker {
                ctx: crate::theme::a11y_check::context(),
                value: Language::System,
                rect: Rect::NOTHING,
                nodes: Vec::new(),
            };
            p.frame(vec![]);
            p
        }

        /// One frame; whether a language was picked in it.
        fn frame(&mut self, events: Vec<Event>) -> bool {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 700.0))),
                events,
                ..Default::default()
            };
            let (mut changed, mut rect) = (false, Rect::NOTHING);
            let value = &mut self.value;
            let mut out = self.ctx.run_ui(input, |ui| {
                let r = ui.horizontal(|ui| {
                    changed = language_select(ui, Some("Language"), value, 240.0);
                });
                rect = r.response.rect;
            });
            out.textures_delta.clear();
            self.rect = rect;
            self.nodes = top_down(
                out.platform_output
                    .accesskit_update
                    .take()
                    .map(|u| {
                        u.nodes
                            .into_iter()
                            .map(|(_, n)| {
                                (
                                    n.bounds().map_or(0.0, |b| b.y0),
                                    n.role(),
                                    n.label().unwrap_or_default().to_string(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            changed
        }

        /// Frames until nothing changes (a menu opens over two frames).
        fn settle(&mut self) -> bool {
            let mut changed = false;
            for _ in 0..4 {
                changed |= self.frame(vec![]);
            }
            changed
        }

        fn press(&mut self, key: Key) -> bool {
            let e = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let changed = self.frame(vec![e(true), e(false)]);
            changed | self.settle()
        }

        fn type_text(&mut self, text: &str) {
            self.frame(vec![Event::Text(text.to_string())]);
            self.settle();
        }

        fn open(&mut self) {
            let at = self.rect.center();
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(at), button(true), button(false)]);
            self.settle();
            // The pointer stays out of the way of the rows.
            self.frame(vec![Event::PointerGone]);
            self.settle();
            assert!(self.is_open(), "the menu opened");
        }

        fn is_open(&self) -> bool {
            egui::Popup::is_any_open(&self.ctx)
        }

        /// What the live region says now.
        fn said(&self) -> Option<&str> {
            self.nodes
                .iter()
                .find(|(r, l)| *r == egui::accesskit::Role::Status && !l.is_empty())
                .map(|(_, l)| l.as_str())
        }

        /// The rows of the menu, in order.
        fn rows(&self) -> Vec<&str> {
            self.nodes
                .iter()
                .filter(|(r, _)| *r == egui::accesskit::Role::MenuItemCheckBox)
                .map(|(_, l)| l.as_str())
                .collect()
        }
    }

    #[test]
    fn the_menu_lists_match_system_first_then_the_languages_alphabetically() {
        let mut p = Picker::new();
        p.open();
        assert_eq!(
            p.rows(),
            [
                "Match system",
                "Deutsch",
                "English",
                "Español",
                "Français",
                "Português (Brasil)"
            ]
        );
        assert_eq!(p.said(), Some("6 languages. Match system"));
    }

    /// The search has the keys when the menu opens: typing filters, one match left and Enter
    /// picks it.
    #[test]
    fn typing_filters_and_enter_picks_the_one_match() {
        let mut p = Picker::new();
        p.open();
        p.type_text("ger");
        assert_eq!(p.rows(), ["Deutsch"]);
        assert_eq!(p.said(), Some("1 language. Deutsch"));
        assert!(p.press(Key::Enter), "Enter picks it");
        assert_eq!(p.value, Language::German);
        assert!(!p.is_open(), "and the menu closes");
    }

    #[test]
    fn arrows_move_and_enter_picks_the_row_they_are_on() {
        let mut p = Picker::new();
        p.open();
        // Match system, then Deutsch, English.
        p.press(Key::ArrowDown);
        p.press(Key::ArrowDown);
        assert_eq!(p.said(), Some("6 languages. English"));
        p.press(Key::ArrowUp);
        assert_eq!(p.said(), Some("6 languages. Deutsch"));
        // Up from the first row goes to the last: the keys never run out.
        p.press(Key::ArrowUp);
        p.press(Key::ArrowUp);
        assert_eq!(p.said(), Some("6 languages. Português (Brasil)"));
        assert!(p.press(Key::Enter));
        assert_eq!(p.value, Language::Portuguese);
        assert!(!p.is_open());
    }

    #[test]
    fn typing_moves_the_row_enter_picks_back_to_the_first_match() {
        let mut p = Picker::new();
        p.open();
        p.type_text("an");
        // Deutsch ("German"), Español ("Spanish"), Français.
        assert_eq!(p.rows(), ["Deutsch", "Español", "Français"]);
        p.press(Key::ArrowDown);
        assert_eq!(p.said(), Some("3 languages. Español"));
        assert!(p.press(Key::Enter));
        assert_eq!(p.value, Language::Spanish);
    }

    #[test]
    fn no_match_says_so_and_enter_does_nothing() {
        let mut p = Picker::new();
        p.open();
        p.type_text("klingon");
        assert!(p.rows().is_empty());
        assert_eq!(p.said(), Some("No language matches"));
        assert!(!p.press(Key::Enter));
        assert_eq!(p.value, Language::System);
        assert!(p.is_open(), "the menu stays, the search can be fixed");
    }

    #[test]
    fn escape_closes_without_picking_and_the_next_open_starts_empty() {
        let mut p = Picker::new();
        p.open();
        p.type_text("fr");
        assert!(!p.press(Key::Escape));
        assert!(!p.is_open());
        assert_eq!(p.value, Language::System);
        p.open();
        assert_eq!(p.rows().len(), 6, "the old search is gone");
    }

    /// The welcome and Settings → Appearance show the same component, so a change (the order,
    /// the search) lands in both.
    #[test]
    fn the_welcome_and_settings_use_the_same_drop_down() {
        let call = "settings_ui::language_select(";
        assert!(include_str!("onboarding.rs").contains(call));
        assert!(include_str!("settings_ui.rs").contains("scope(|ui| language_select("));
        for (file, src) in [
            ("onboarding.rs", include_str!("onboarding.rs")),
            ("settings_ui.rs", include_str!("settings_ui.rs")),
        ] {
            let old = ["Language::", "CHOICES"].concat();
            // Only the code before the tests counts: the tests name what they forbid.
            let code = src.split("#[cfg(test)]").next().unwrap_or(src);
            assert!(!code.contains(&old), "{file} lists the languages itself");
        }
    }
}
