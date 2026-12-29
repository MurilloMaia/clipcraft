//! Settings, split into the fourteen sections listed in the sidebar under four headings
//! (docs/specs/settings-ia.md): General, Appearance, Pop-up, Menu bar, Shortcuts; History &
//! clearing, Content types, Pasting; Privacy & secrets, Exclusions, AI tools; Backup & data,
//! Help, About.
//!
//! The Slate layout: no cards, a content column at most 600 wide, `Heading` group titles 24
//! apart, rows at a 40-point pitch with a 200-point label column, helper text in `Label`
//! `text_secondary` under its control, segmented controls instead of option chips, and the
//! checkboxes, radios and switches of `crate::widgets`. Every control writes straight into the
//! frame's copy of the settings (`settings_tab` saves it when it changed).
//!
//! This module holds `SettingsState`, `Section` and `settings_tab`; each section has a module of
//! its own (`general`, `appearance`, `popup`, `menu`, `shortcuts`, `history`, `types`, `pasting`,
//! `privacy`, `exclude`; About, Data, AI tools and Help live in `about_ui.rs`, `data_ui.rs`,
//! `ai_tools_ui.rs` and `help_ui.rs`). `controls` has the form lines and fields they share,
//! `language` the language drop-down, and `lowering` the question that a lower history limit or
//! age raises.

mod appearance;
mod controls;
mod exclude;
mod general;
mod history;
pub(crate) mod keymap_page;
mod language;
mod lowering;
mod menu;
mod pasting;
mod popup;
mod privacy;
mod rules_dialog;
mod rules_list;
mod sensitive_rules;
mod shortcuts;
mod types;

pub use appearance::{
    ThemeCard, TitleBarKey, apply_look_hooks, egui_theme, title_bar_key, title_bar_theme,
};
#[cfg(not(feature = "app-store"))]
pub(crate) use controls::anchored;
pub(crate) use controls::{anchor_since, body_font, dialog_body, group, note, pick_named, row};
pub(crate) use language::{language_hook_id, language_select};
#[cfg(test)]
pub(crate) use lowering::Lowering;
pub(crate) use lowering::lowering_open;
#[cfg(test)]
pub(crate) use lowering::{ask_lowering, close_lowering};
pub(crate) use menu::tray_icon_mark_name;
pub(crate) use privacy::export_history;

use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::store;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight};
use appearance::*;
use controls::*;
use eframe::egui::{self, Margin, RichText, vec2};
use menu::*;
use popup::*;
use types::*;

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
    /// The one list of text rules (#360, #367): Privacy & secrets → Text rules (`rules_list`).
    pub(crate) rules: rules_list::State,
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
    /// AI tools: the gallery of apps and its open dialog (#370).
    pub(crate) ai_apps: crate::ai_apps_ui::State,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            section: crate::settings_ui::Section::General,
            login_error: None,
            exclude_sel: None,
            exclude_new: String::new(),
            rules: Default::default(),
            app_picker: None,
            about_disk: None,
            ai_drafts: std::collections::HashMap::new(),
            ai_clear_error: None,
            ai_approve_error: None,
            ai_apps: Default::default(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    General,
    Appearance,
    Popup,
    Menu,
    Shortcuts,
    /// How much history is kept, its order, and clearing it (docs/specs/settings-ia.md).
    History,
    /// "Content types": what is saved and what a text is read as.
    Types,
    /// What happens when an item is chosen: pasting, formatting, several items, snippets.
    Pasting,
    Privacy,
    /// "Exclusions": apps and text that are never saved.
    Exclude,
    /// AI tools (MCP): pairing, grants and the activity log (#314).
    AiTools,
    /// "Backup & data": backup, restore, import from other apps (#217), export, storage, reset.
    Data,
    /// Tours and other help (docs/specs/tours.md §3.7), just before About.
    Help,
    About,
}

/// The headings the sections sit under in the sidebar and in the narrow layout's section menu
/// (docs/specs/settings-ia.md §2). A heading is a label, never a stop.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum SectionGroup {
    App,
    Clipboard,
    Privacy,
    Data,
}

impl SectionGroup {
    pub(crate) fn title(self) -> &'static str {
        match self {
            SectionGroup::App => crate::i18n::t("App"),
            SectionGroup::Clipboard => crate::i18n::t("Copy and paste"),
            SectionGroup::Privacy => crate::i18n::t("Privacy and access"),
            SectionGroup::Data => crate::i18n::t("Data and help"),
        }
    }
}

impl Section {
    /// In the order the sidebar lists them: each heading's sections together. The store
    /// edition has no AI tools page (#475).
    pub const ALL: [Section; if cfg!(feature = "app-store") { 13 } else { 14 }] = [
        Section::General,
        Section::Appearance,
        Section::Popup,
        Section::Menu,
        Section::Shortcuts,
        Section::History,
        Section::Types,
        Section::Pasting,
        Section::Privacy,
        Section::Exclude,
        #[cfg(not(feature = "app-store"))]
        Section::AiTools,
        Section::Data,
        Section::Help,
        Section::About,
    ];

    /// The heading this section sits under.
    pub fn group(self) -> SectionGroup {
        match self {
            Section::General
            | Section::Appearance
            | Section::Popup
            | Section::Menu
            | Section::Shortcuts => SectionGroup::App,
            Section::History | Section::Types | Section::Pasting => SectionGroup::Clipboard,
            Section::Privacy | Section::Exclude | Section::AiTools => SectionGroup::Privacy,
            Section::Data | Section::Help | Section::About => SectionGroup::Data,
        }
    }

    /// The heading to draw above this section: Some for the first section of each group.
    pub fn heading(self) -> Option<SectionGroup> {
        let i = Section::ALL.iter().position(|s| *s == self)?;
        let g = self.group();
        (i == 0 || Section::ALL[i - 1].group() != g).then_some(g)
    }

    /// The section before / after this one (wrapping around).
    pub fn step(self, delta: i32) -> Section {
        let n = Section::ALL.len() as i32;
        let i = Section::ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        Section::ALL[((i + delta).rem_euclid(n)) as usize]
    }

    /// For check pictures: "menu", "types", … (anything else gives General). The names a
    /// section had before it was renamed or merged keep working: "advanced" is Backup & data,
    /// where its reset went.
    pub fn from_name(n: &str) -> Section {
        if n.eq_ignore_ascii_case("advanced") {
            return Section::Data;
        }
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
            Section::Shortcuts => crate::i18n::t("Shortcuts"),
            Section::History => crate::i18n::t("History & clearing"),
            Section::Types => crate::i18n::t("Content types"),
            Section::Pasting => crate::i18n::t("Pasting"),
            Section::Privacy => crate::i18n::t("Privacy & secrets"),
            Section::Exclude => crate::i18n::t("Exclusions"),
            Section::AiTools => crate::i18n::t("AI tools"),
            Section::Data => crate::i18n::t("Backup & data"),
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
            Section::History => Icon::History,
            Section::Types => Icon::File,
            Section::Pasting => Icon::Paste,
            Section::Exclude => Icon::Ban,
            Section::Appearance => Icon::Palette,
            Section::Shortcuts => Icon::Keyboard,
            Section::Privacy => Icon::Shield,
            Section::AiTools => Icon::Link,
            Section::Data => Icon::Export,
            Section::Help => Icon::Help,
            Section::About => Icon::Info,
        }
    }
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

impl ShelfApp {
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
                // narrow layout.
                // In the narrow layout the section menu names the page ("Settings [General v]"),
                // so the page's own title is not drawn under it (#413): the menu is the title,
                // and the shortcut hint sits on it.
                let title = if self.shell.rail {
                    self.section_button(ui)
                } else {
                    let pal = th::pal(ui.ctx());
                    ui.label(
                        RichText::new(self.settings.section.title())
                            .font(th::font_at(ui.ctx(), Step::Title, Weight::SemiBold))
                            .color(pal.text_primary),
                    )
                    .rect
                };
                let keys: Vec<String> = ["settings.section_prev", "settings.section_next"]
                    .iter()
                    .filter_map(|id| crate::keymap::shown(id))
                    .collect();
                if !keys.is_empty() {
                    th::paint_hint(ui.ctx(), title.expand2(vec2(40.0, 0.0)), &keys.join(" "));
                }
                ui.add_space(4.0);
                if self.settings.section == Section::Help {
                    self.help_practice_banner(ui);
                } else {
                    self.practice_settings_banner(ui);
                }
                // A tour Help's buttons start, once the section is drawn (starting one enters
                // or leaves practice mode, which swaps the store this frame reads).
                let mut start = None;
                let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
                // Check pictures only: CLIPCRAFT_SETTINGS_SCROLL=<points> starts the page that far down,
                // at most to the page's last position (what the previous frame measured, #417).
                let scroll_room = egui::Id::unique("settings-scroll-room");
                if let Some(y) = crate::hooks::var("CLIPCRAFT_SETTINGS_SCROLL")
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    && let Some(room) = ui.ctx().data(|d| d.get_temp::<f32>(scroll_room))
                {
                    area = area.vertical_scroll_offset(clamp_scroll(y, room));
                }
                let out = area.show(ui, |ui| {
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
                                Section::History => self.history(ui, &mut st),
                                Section::Pasting => self.pasting(ui, &mut st),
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
                                Section::Help => {}
                                Section::About => self.about(ui, ctx, &mut st.check_updates),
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
                if crate::hooks::active() {
                    let room = (out.content_size.y - out.inner_rect.height()).max(0.0);
                    ui.ctx().data_mut(|d| d.insert_temp(scroll_room, room));
                }
                th::bottom_fade(ui, &out);
                if let Some((tour, step)) = start {
                    self.start_tour(ctx, tour, step.as_deref());
                }
            });
    }
}

/// The scroll offset a check picture asks for (`CLIPCRAFT_SETTINGS_SCROLL`), kept inside the
/// page: never below the top, never past `room`, how far the page can scroll (its content less
/// what is in view).
pub(crate) fn clamp_scroll(wanted: f32, room: f32) -> f32 {
    wanted.clamp(0.0, room.max(0.0))
}

#[cfg(test)]
mod tests;
