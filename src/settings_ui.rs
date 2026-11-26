//! Settings, split into sections listed down the left side:
//! General, Menu, Types, Exclude, Shortcuts, Privacy, Advanced and About.

use crate::theme::Named as _;
use crate::app::{HotAction, PRIVATE, ShelfApp};
use crate::platform;
use crate::store::{self, AppRef, ClearEvery, ConfidentialAction, SensitiveAction, SortBy, ThemeChoice, TrayIconStyle};
use crate::views::paste_permission_row;
use crate::theme::ColorTheme;
use eframe::egui::{self, Align, CornerRadius, Layout, Margin, Panel, RichText, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    General,
    Appearance,
    Popup,
    Menu,
    Types,
    Exclude,
    Shortcuts,
    Privacy,
    Advanced,
    About,
}

impl Section {
    const ALL: [Section; 10] = [
        Section::General,
        Section::Appearance,
        Section::Popup,
        Section::Menu,
        Section::Types,
        Section::Exclude,
        Section::Shortcuts,
        Section::Privacy,
        Section::Advanced,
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

    fn title(self) -> &'static str {
        match self {
            Section::General => crate::i18n::t("General"),
            Section::Appearance => crate::i18n::t("Appearance"),
            Section::Popup => crate::i18n::t("Pop-up"),
            Section::Menu => if cfg!(target_os = "macos") { crate::i18n::t("Menu bar") } else { crate::i18n::t("Tray menu") },
            Section::Types => crate::i18n::t("Types"),
            Section::Exclude => crate::i18n::t("Exclude apps"),
            Section::Shortcuts => crate::i18n::t("Shortcuts"),
            Section::Privacy => crate::i18n::t("Privacy & secrets"),
            Section::Advanced => crate::i18n::t("Advanced"),
            Section::About => crate::i18n::t("About"),
        }
    }

    fn icon(self) -> crate::icons::Icon {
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
            Section::Advanced => Icon::Sliders,
            Section::About => Icon::Info,
        }
    }
}

const LABEL_W: f32 = 200.0;
/// Below this much room beside the label column, labels go above their controls.
const STACK_BELOW: f32 = 340.0;

/// "How it works": three plain sentences, with the exact rules behind a second "Details"
/// expander for those who want them.
fn how_it_works(ui: &mut egui::Ui) {
    let weak = ui.visuals().weak_text_color();
    crate::views::fold_section(ui, "privacy-how", "How it works", None, false, |ui| {
            for line in [
                "When you copy something that looks like a password, a card number or a key, ClipCraft hides it and deletes it after the time you set below.",
                "These temporary items stay in memory only: they are never saved to disk.",
                "A secret's value is kept in your system's vault, and ClipCraft shows only its name.",
            ] {
                ui.add(egui::Label::new(RichText::new(crate::i18n::t(line)).size(12.5)).wrap());
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            crate::views::fold_section(ui, "privacy-how-details", "Details", None, false, |ui| {
                    let para = |ui: &mut egui::Ui, title: &str, lines: &[&str]| {
                        ui.add_space(4.0);
                        ui.label(RichText::new(crate::i18n::t(title)).strong());
                        for l in lines {
                            ui.add(egui::Label::new(RichText::new(format!("•  {}", crate::i18n::t(l))).size(12.5).color(weak)).wrap());
                        }
                    };
                    para(ui, "1. Spotting sensitive text (each time you copy)", &[
                        "Card number: only digits, spaces or dashes, 13–19 digits, and it passes the Luhn check-digit rule that real cards follow.",
                        "Secret key: a private-key block, a 16+ character word starting with a known key prefix (sk-, ghp_, github_pat_, glpat-, xoxb-, AIza, AKIA…), or a login token (eyJ… with three dot-separated parts).",
                        "Password-like: one word of 8–64 characters mixing at least 3 of lowercase, UPPERCASE, digits and symbols — but not a link, path, e-mail or code.",
                        "macOS: password managers mark what they copy as confidential; Types decides what happens to it. Short-lived copies (one-time codes) are never saved.",
                        "Text longer than 4096 characters is never checked. You can fix a wrong guess with “Make temporary” or “Keep it”.",
                    ]);
                    para(ui, "2. Temporary items", &[
                        "They get a removal time = copy time + the time set below; a ring counts down and turns red in the last 10 seconds.",
                        "Every half second the clipboard watcher removes expired items — even while the window is hidden — and wipes the clipboard if it still holds that text.",
                        "They are never written to disk and stay hidden until you press Show; search only matches their type.",
                    ]);
                    para(ui, "3. Secrets", &[
                        "The value goes into your system's vault (Keychain / Credential Manager / Secret Service); ClipCraft keeps only the name.",
                        "In the history and the menu a secret shows as 🔒 name ••••••. Copying one never adds it to the history, and the clipboard is wiped after the time set below.",
                        "A fingerprint (scrambled with a random key kept in ClipCraft's folder) lets copies of a secret be shown by name — without opening the vault when the app starts.",
                    ]);
                });
        });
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
    pub const ALL: [ThemeCard; 7] =
        [ThemeCard::System, ThemeCard::Light, ThemeCard::Dark, ThemeCard::Midnight, ThemeCard::Sepia, ThemeCard::Forest, ThemeCard::HighContrast];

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

    fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            ThemeCard::System => Icon::Auto,
            ThemeCard::Light | ThemeCard::Sepia => Icon::Sun,
            _ => Icon::Moon,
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
pub fn title_bar_theme(theme: ThemeChoice, color: ColorTheme, x11: bool, resolved_dark: bool) -> egui::SystemTheme {
    let base = |dark: bool| if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light };
    match egui_theme(theme, color) {
        egui::ThemePreference::Dark => egui::SystemTheme::Dark,
        egui::ThemePreference::Light => egui::SystemTheme::Light,
        egui::ThemePreference::System if x11 => base(resolved_dark),
        egui::ThemePreference::System => egui::SystemTheme::SystemDefault,
    }
}

/// The look hooks of check pictures (`--screenshot` runs only), read through `var`:
/// `CLIPCRAFT_THEME` (system, light, dark, midnight, sepia, forest, high-contrast),
/// `CLIPCRAFT_ACCENT` (cyan, blue, violet, emerald, amber, rose), `CLIPCRAFT_FX` (on: glow 1.0,
/// glass 0.5, still grid; off: none of them), and `CLIPCRAFT_DENSITY` (compact,
/// comfortable, spacious).
pub fn apply_look_hooks(st: &mut store::Settings, var: impl Fn(&str) -> Option<String>) {
    use crate::theme::{Accent, Backdrop, Density};
    if let Some(card) = var("CLIPCRAFT_THEME").as_deref().and_then(ThemeCard::from_hook) {
        card.apply(st);
    }
    if let Some(a) = var("CLIPCRAFT_ACCENT").and_then(|v| Accent::ALL.into_iter().find(|a| format!("{a:?}").eq_ignore_ascii_case(v.trim()))) {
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

/// A small sample of the interface with the current appearance choices.
fn appearance_preview(ui: &mut egui::Ui) {
    use crate::icons::Icon;
    use crate::theme as th;
    let pal = th::pal(ui.ctx());
    let d = th::density(ui.ctx());
    egui::Frame::new()
        .fill(th::panel_fill_ctx(ui.ctx()))
        .stroke(egui::Stroke::new(1.0, pal.hair))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                th::chip_icon(ui, true, Some(Icon::Text), "Text", Some(12), pal.primary);
                th::chip_icon(ui, false, Some(Icon::Pin), "Pinned", Some(2), pal.pinned);
                th::chip_icon(ui, false, Some(Icon::Lock), "Secrets", Some(3), pal.secret);
            });
            ui.add_space(6.0);
            for (i, (icon, color, text, sel)) in [
                (Icon::Text, pal.primary, "Meeting notes: launch review on Thursday", true),
                (Icon::Lock, pal.secret, "Bank card  ••••••", false),
                (Icon::Timer, pal.temp, "Password — •••••••• (13 characters)", false),
            ]
            .into_iter()
            .enumerate()
            {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0 * d), egui::Sense::hover());
                let p = ui.painter();
                if sel {
                    p.rect_filled(r, CornerRadius::same(10), pal.selected);
                    let bar = egui::Rect::from_center_size(pos2(r.left() + 1.5, r.center().y), vec2(3.0, 18.0));
                    th::glow(p, bar, 2, th::glow_color(&pal), 18, 1, [0, 0]);
                    p.rect_filled(bar, CornerRadius::same(2), pal.primary);
                }
                p.text(pos2(r.left() + 16.0, r.center().y), egui::Align2::CENTER_CENTER, format!("{}", i + 1), egui::FontId::monospace(11.0), pal.weak);
                th::kind_badge(p, pos2(r.left() + 42.0, r.center().y), icon, color);
                p.text(pos2(r.left() + 62.0, r.center().y), egui::Align2::LEFT_CENTER, crate::i18n::t(text), egui::FontId::proportional(13.0), if sel { pal.strong } else { pal.text });
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                th::primary_button(ui, "Copy");
                th::ghost_icon(ui, Some(Icon::Pin), "Pin", false);
                th::ghost_icon(ui, Some(Icon::Trash), "Delete", true);
            });
        });
}

/// Small "NEW" pill for features the classic app never had. Left out when it would run past
/// `max_right` ("Privacidade e secrets" fills the row).
fn new_tag(p: &egui::Painter, left_center: egui::Pos2, max_right: f32, pal: &crate::theme::Pal) {
    let g = p.layout_no_wrap(crate::i18n::t("NEW").to_string(), egui::FontId::proportional(11.0), pal.accent_on_fill);
    let r = egui::Rect::from_min_size(pos2(left_center.x, left_center.y - 8.0), vec2(g.size().x + 10.0, 16.0));
    if r.right() > max_right {
        return;
    }
    p.rect_filled(r, CornerRadius::same(7), pal.accent_fill);
    p.galley(pos2(r.left() + 5.0, r.center().y - g.size().y / 2.0), g, pal.accent_on_fill);
}

/// A form line: the label on the left (right-aligned), the controls on the right.
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let label = crate::i18n::t(label);
    // Narrow card: the label goes above its controls instead of keeping a 200-point column
    // that squeezes the text into three-word lines (#17).
    if ui.available_width() < LABEL_W + STACK_BELOW {
        if !label.is_empty() {
            ui.label(RichText::new(label).strong());
        }
        ui.vertical(|ui| add(ui));
        ui.add_space(6.0);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(LABEL_W, 22.0), Layout::right_to_left(Align::Center), |ui| {
            if !label.is_empty() {
                ui.label(format!("{label}:"));
            }
        });
        ui.vertical(|ui| add(ui));
    });
    ui.add_space(4.0);
}

fn note(ui: &mut egui::Ui, text: &str) {
    let text = crate::i18n::t(text);
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(ui.visuals().weak_text_color())).wrap());
}

fn group_end(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
}

fn number(ui: &mut egui::Ui, v: &mut usize, range: std::ops::RangeInclusive<usize>, unit: &str) {
    ui.horizontal(|ui| {
        crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(v).range(range)));
        if !unit.is_empty() {
            ui.label(crate::i18n::t(unit));
        }
    });
}

/// A number field for a setting that can remove items (history limit, age limit).
///
/// egui's `DragValue` writes every keystroke and every drag step straight into the value,
/// so typing "500" over "50" passes through 5, and the history would be trimmed to 5
/// before the second digit. Here the field edits a draft kept in egui's memory, and the
/// new value is returned only once it is committed: Enter, focus leaving the field, or
/// the end of a drag. Returns `None` while editing and when nothing changed.
fn committed_number<T>(ui: &mut egui::Ui, salt: &str, current: T, range: std::ops::RangeInclusive<T>, suffix: &str) -> Option<T>
where
    T: egui::emath::Numeric + Send + Sync,
{
    let key = ui.scope_id().with(("committed-number", salt));
    let mut draft = ui.data(|d| d.get_temp::<T>(key)).unwrap_or(current);
    let resp = crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(&mut draft).range(range).suffix(suffix).update_while_editing(false)));
    if resp.dragged() || resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, draft));
        None
    } else {
        ui.data_mut(|d| d.remove::<T>(key));
        (draft != current).then_some(draft)
    }
}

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

/// Picture sizes in the pop-up list (height in points), by name instead of a pixel field.
const PICTURE_HEIGHTS: [(u32, &str); 3] = [(28, "Small"), (40, "Medium"), (72, "Large")];

/// "Search": one setting for History, Snippets and the pop-up, in plain words (#29).
fn search_mode_row(ui: &mut egui::Ui, st: &mut store::Settings) {
    use store::SearchMode;
    row(ui, "Search", |ui| {
        note(ui, "How the search box finds things in History, Snippets and the pop-up.");
        for (mode, label) in [
            (SearchMode::Mixed, crate::i18n::t("Smart (recommended)")),
            (SearchMode::Exact, crate::i18n::t("Exact words")),
            (SearchMode::Fuzzy, crate::i18n::t("Letters in order")),
            (SearchMode::Regex, crate::i18n::t("Pattern (for experts)")),
        ] {
            ui.radio_value(&mut st.search_mode, mode, label);
        }
        note(ui, match st.search_mode {
            SearchMode::Exact => crate::i18n::t("Finds the words just as you type them."),
            SearchMode::Fuzzy => crate::i18n::t("Finds the letters in order with gaps: “mtng nts” finds “meeting notes”."),
            SearchMode::Regex => crate::i18n::t("Finds a pattern, like \\d{4} for four digits in a row."),
            SearchMode::Mixed => crate::i18n::t("Looks for the exact words first, then for close matches."),
        });
    });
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

impl ShelfApp {
    /// Apply the change, or ask first when it would remove items.
    fn lower_or_ask(&mut self, ctx: &egui::Context, st: &mut store::Settings, change: Lowering) {
        if change.removes(&self.store.lock().unwrap()) == 0 {
            change.apply(st);
        } else {
            ctx.data_mut(|d| d.insert_temp(lowering_id(), change));
        }
    }

    /// "This removes the N oldest items. Lower the limit?"
    fn lowering_dialog(&mut self, ctx: &egui::Context, st: &mut store::Settings) {
        let Some(change) = ctx.data(|d| d.get_temp::<Lowering>(lowering_id())) else { return };
        // Counted again each frame: the history may have changed since the value was typed.
        let n = change.removes(&self.store.lock().unwrap());
        if n == 0 {
            change.apply(st);
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
            return;
        }
        let t = crate::i18n::t;
        let (title, body, ok) = match change {
            Lowering::Limit(_) => (
                t("Lower the history limit?"),
                if n == 1 { t("This removes the oldest item. Lower the limit?").to_string() } else { crate::i18n::tf("This removes the {} oldest items. Lower the limit?", &[&n]) },
                t("Lower the limit"),
            ),
            Lowering::Age(days) => (
                t("Remove old items?"),
                {
                    let age = crate::i18n::tn(days as usize, "{} day", "{} days");
                    if n == 1 {
                        crate::i18n::tf("This removes 1 item older than {}. Continue?", &[&age])
                    } else {
                        crate::i18n::tf("This removes {} items older than {}. Continue?", &[&n, &age])
                    }
                },
                t("Remove them"),
            ),
        };
        let mut done = false;
        let resp = crate::theme::dialog(ctx, egui::Id::unique("settings-lowering-modal")).show(ctx, |ui| {
            ui.set_width(360.0);
            crate::theme::dialog_title(ui, title);
            ui.label(body);
            ui.label(RichText::new(t("Pinned items, snippets and secrets are never removed.")).size(12.0).color(ui.visuals().weak_text_color()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Trash), ok, true).clicked() {
                    change.apply(st);
                    done = true;
                }
                if crate::theme::Hint::hint(crate::theme::ghost_button(ui, "Cancel", false), "", "esc").clicked() {
                    done = true;
                }
            });
        });
        if done || resp.should_close() {
            ctx.data_mut(|d| d.remove::<Lowering>(lowering_id()));
        }
    }

    pub(crate) fn settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let update_dot = self.update_available().is_some();
        Panel::left("settings-nav")
            .resizable(false)
            .exact_size(190.0)
            .frame(egui::Frame::new().fill(crate::theme::glass_fill(&crate::theme::pal(ui.ctx()), crate::theme::Panel::Sidebar, crate::theme::prefs(ui.ctx()).glass)).inner_margin(Margin::same(10)))
            .show(ui, |ui| {
                // Scrolls when the window is too short for every section (#17).
                egui::ScrollArea::vertical().id_salt("settings-nav-scroll").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(4.0);
                    use crate::theme::{self as th, anim, follow, lerp};
                    let pal = th::pal(ui.ctx());
                    let bar_idx = ui.painter().add(egui::Shape::Noop);
                    let mut active_y = None;
                    for sec in Section::ALL {
                        let on = self.settings_section == sec;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), egui::Sense::click());
                        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.10);
                        let p = ui.painter();
                        if on {
                            p.rect_filled(rect, CornerRadius::same(9), pal.selected);
                            active_y = Some(rect.center().y);
                        } else if h > 0.0 {
                            p.rect_filled(rect, CornerRadius::same(9), th::list_hover_fill(&pal, h));
                        }
                        let col = if on { pal.strong } else { lerp(pal.text, pal.strong, h) };
                        crate::icons::paint_at(p, sec.icon(), pos2(rect.left() + 18.0, rect.center().y), 15.0, if on { pal.primary } else { pal.weak });
                        let tr = p.text(pos2(rect.left() + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, sec.title(), egui::FontId::proportional(13.5), col);
                        if sec == Section::Privacy {
                            new_tag(p, pos2(tr.right() + 6.0, rect.center().y), rect.right() + 8.0, &pal);
                        }
                        if sec == Section::About && update_dot {
                            crate::views::update_dot_at(p, pos2(tr.right() + 9.0, rect.center().y), &pal);
                        }
                        th::accessible(ui, &resp, rect, 9, egui::Role::Tab, sec.title(), Some(on));
                        if resp.clicked() {
                            self.settings_section = sec;
                            self.recording = None;
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(y) = active_y {
                        // The neon bar slides between items.
                        let y = follow(ui.ctx(), egui::Id::unique("settings-bar"), y, 0.20);
                        let x = ui.min_rect().left();
                        let bar = egui::Rect::from_center_size(pos2(x + 1.5, y), vec2(3.0, 18.0));
                        th::glow(ui.painter(), bar, 2, th::glow_color(&pal), 18, 1, [0, 0]);
                        ui.painter().set(bar_idx, egui::Shape::rect_filled(bar, CornerRadius::same(2), pal.primary));
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).inner_margin(Margin::symmetric(20, 16)))
            .show(ui, |ui| {
                let title = ui.label(RichText::new(self.settings_section.title()).size(20.0).strong());
                crate::theme::paint_hint(ui.ctx(), title.rect.expand2(vec2(40.0, 0.0)), &format!("{} {}", crate::theme::sc("⌥⌘", "↑"), crate::theme::sc("⌥⌘", "↓")));
                ui.add_space(10.0);
                let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - crate::theme::SCROLL_HANDLE_ROOM);
                    let (mut st, before) = {
                        let s = self.store.lock().unwrap();
                        let st = s.settings.clone();
                        let before = serde_json::to_string(&st).unwrap_or_default();
                        (st, before)
                    };
                    crate::theme::glass_card(ui, |ui| match self.settings_section {
                        Section::General => self.general(ui, &mut st),
                        Section::Appearance => self.appearance(ui, &mut st),
                        Section::Popup => self.popup_settings(ui, &mut st),
                        Section::Menu => self.menu(ui, &mut st),
                        Section::Types => self.types(ui, &mut st),
                        Section::Exclude => self.exclude(ui, &mut st),
                        Section::Shortcuts => self.shortcuts(ui, ctx, &mut st),
                        Section::Privacy => self.privacy(ui, ctx, &mut st),
                        Section::Advanced => self.advanced(ui, &mut st),
                        Section::About => self.about(ui, ctx),
                    });
                    if serde_json::to_string(&st).unwrap_or_default() != before {
                        let hotkeys_changed = HotAction::ALL.iter().any(|a| {
                            let mut old = self.store.lock().unwrap().settings.clone();
                            let mut new = st.clone();
                            a.setting(&mut old) != a.setting(&mut new)
                        });
                        {
                            let mut s = self.store.lock().unwrap();
                            s.settings = st;
                            s.trim();
                            s.touch();
                        }
                        if hotkeys_changed {
                            self.apply_hotkeys();
                        }
                    }
                });
                crate::theme::bottom_fade(ui, &out);
            });
    }

    fn general(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        // The one shortcut most people want, first (#29). The others are under Shortcuts.
        row(ui, "Open ClipCraft", |ui| {
            self.shortcut_field(ui, st, HotAction::History);
            if let Some(e) = &self.hotkey_error {
                ui.colored_label(PRIVATE, e);
            }
            note(ui, "Works from any app. Click the box and press the keys you want.");
        });
        row(ui, "Shortcut opens", |ui| {
            ui.radio_value(&mut st.open_mode, store::OpenMode::Popup, crate::i18n::t("The quick pop-up"));
            ui.radio_value(&mut st.open_mode, store::OpenMode::Window, crate::i18n::t("The full ClipCraft window"));
        });
        group_end(ui);
        row(ui, "Behavior", |ui| {
            let mut login = st.launch_at_login;
            if ui.checkbox(&mut login, crate::i18n::t("Start ClipCraft when I log in")).changed() {
                match platform::set_launch_at_login(login) {
                    Ok(()) => {
                        st.launch_at_login = login;
                        self.login_error = None;
                    }
                    Err(e) => self.login_error = Some(crate::i18n::tf("Couldn't change it: {}", &[&e])),
                }
            }
            if let Some(e) = &self.login_error {
                ui.colored_label(PRIVATE, e);
            }
            ui.checkbox(&mut st.auto_paste, crate::i18n::t("Paste automatically after choosing an item"));
            if cfg!(target_os = "macos") && st.auto_paste {
                paste_permission_row(ui);
            }
            ui.checkbox(&mut st.hide_after_use, crate::i18n::t("Hide the window after choosing"));
        });
        group_end(ui);

        row(ui, "History limit", |ui| {
            ui.horizontal(|ui| {
                if let Some(v) = committed_number(ui, "max-history", st.max_history, 5..=10_000, "") {
                    self.lower_or_ask(ui.ctx(), st, Lowering::Limit(v));
                }
                ui.label(crate::i18n::t("items"));
            });
        });
        row(ui, "Sort history by", |ui| {
            crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("sort")
                .selected_text(match st.sort_by {
                    SortBy::LastUsed => crate::i18n::t("Last used"),
                    SortBy::Copied => crate::i18n::t("Time copied"),
                    SortBy::MostUsed => crate::i18n::t("Most used"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.sort_by, SortBy::LastUsed, crate::i18n::t("Last used"));
                    ui.selectable_value(&mut st.sort_by, SortBy::Copied, crate::i18n::t("Time copied"));
                    ui.selectable_value(&mut st.sort_by, SortBy::MostUsed, crate::i18n::t("Most used"));
                }));
        });
        row(ui, "Copying the same thing", |ui| {
            ui.checkbox(&mut st.save_duplicates, crate::i18n::t("Save it again when it is copied again"));
            ui.add_enabled_ui(st.save_duplicates, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    ui.checkbox(&mut st.replace_duplicate, crate::i18n::t("Replace the previous entry (move it to the top)"));
                });
            });
        });
        group_end(ui);

        search_mode_row(ui, st);
        group_end(ui);

        row(ui, "Automatic deletion", |ui| {
            ui.checkbox(&mut st.clear_on_quit, crate::i18n::t("Clear history when ClipCraft quits"));
            let mut periodic = st.clear_every != ClearEvery::Never;
            if ui.checkbox(&mut periodic, crate::i18n::t("Clear history periodically")).changed() {
                st.clear_every = if periodic { ClearEvery::Day } else { ClearEvery::Never };
            }
            ui.add_enabled_ui(st.clear_every != ClearEvery::Never, |ui| {
                crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("clear-every")
                    .selected_text(match st.clear_every {
                        ClearEvery::Hour | ClearEvery::Never => crate::i18n::t("Every hour"),
                        ClearEvery::Day => crate::i18n::t("Every day"),
                        ClearEvery::Week => crate::i18n::t("Every week"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.clear_every, ClearEvery::Hour, crate::i18n::t("Every hour"));
                        ui.selectable_value(&mut st.clear_every, ClearEvery::Day, crate::i18n::t("Every day"));
                        ui.selectable_value(&mut st.clear_every, ClearEvery::Week, crate::i18n::t("Every week"));
                    }));
            });
            // A tick box and a number, instead of "0 days" meaning off (#29). The number stays
            // remembered while the box is off.
            let mut on = st.max_age_days > 0;
            let days = if on { st.max_age_days } else { st.max_age_days_last.clamp(1, 365) };
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, crate::i18n::t("Remove items older than")).changed() {
                    if on {
                        self.lower_or_ask(ui.ctx(), st, Lowering::Age(days));
                    } else {
                        st.max_age_days_last = st.max_age_days;
                        st.max_age_days = 0;
                    }
                }
                ui.add_enabled_ui(on, |ui| {
                    if let Some(v) = committed_number(ui, "max-age-days", days, 1..=365, crate::i18n::t(" days")) {
                        self.lower_or_ask(ui.ctx(), st, Lowering::Age(v));
                    }
                });
            });
            note(ui, "Pinned items, snippets and secrets are never removed.");
        });
        group_end(ui);
        self.lowering_dialog(ui.ctx(), st);

        row(ui, "Window", |ui| {
            let mac = cfg!(target_os = "macos");
            ui.checkbox(
                &mut st.close_to_tray,
                if mac {
                    crate::i18n::t("Keep ClipCraft running in the menu bar when I close the window")
                } else {
                    crate::i18n::t("Keep ClipCraft running in the tray when I close the window")
                },
            );
            ui.checkbox(&mut st.start_in_tray, if mac { crate::i18n::t("Start hidden in the menu bar") } else { crate::i18n::t("Start hidden in the tray") });
            if cfg!(target_os = "macos") {
                ui.checkbox(&mut st.hide_dock_in_tray, crate::i18n::t("Hide the Dock icon while hidden"));
            }
        });
    }

    fn appearance(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use crate::theme::{self as th, Accent, Backdrop, Density};
        let pal = th::pal(ui.ctx());

        // Live preview of the current choices.
        appearance_preview(ui);
        group_end(ui);

        row(ui, "Language", |ui| {
            ui.horizontal(|ui| {
                for l in crate::i18n::Language::CHOICES {
                    if th::chip(ui, st.language == l, l.label(), None, pal.primary).clicked() {
                        st.language = l;
                        crate::i18n::set_language(l);
                    }
                }
            });
            if st.language == crate::i18n::Language::System {
                note(ui, &crate::i18n::tf("This computer is set to {}.", &[&crate::i18n::system_language().label()]));
            }
        });
        row(ui, "Theme", |ui| {
            let current = ThemeCard::of(st.theme, st.color_theme);
            ui.horizontal_wrapped(|ui| {
                for card in ThemeCard::ALL {
                    // (The names are translated by `ThemeCard::name`.)
                    if th::chip_icon(ui, current == card, Some(card.icon()), card.name(), None, pal.primary).clicked() {
                        card.apply(st);
                    }
                }
            });
        });
        row(ui, "Accent color", |ui| {
            // Midnight, Sepia, Forest and High contrast bring their own accent; the stored one is
            // kept for when Light or Dark is chosen again.
            let own = st.color_theme.own_accent();
            ui.add_enabled_ui(!own, |ui| {
                ui.horizontal(|ui| {
                    for a in Accent::ALL {
                        let fill = a.tokens(pal.dark).fill;
                        let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::click());
                        let p = ui.painter();
                        let fill = if own { th::alpha(fill, 110) } else { fill };
                        if st.accent == a && !own {
                            p.circle_stroke(r.center(), 14.0, egui::Stroke::new(2.0, pal.text_primary));
                        }
                        p.rect_filled(r.shrink(5.0), CornerRadius::same(10), fill);
                        th::accessible(ui, &resp, r, 15, egui::Role::RadioButton, a.name(), Some(st.accent == a));
                        if resp.on_hover_text(a.name()).clicked() {
                            st.accent = a;
                        }
                    }
                });
            });
            if own {
                note(ui, "This theme has its own accent.");
            }
        });
        group_end(ui);

        row(ui, "Glow", |ui| {
            ui.horizontal(|ui| {
                for (v, label) in [(0.0, "Off"), (0.6, "Soft"), (1.0, "Normal"), (1.5, "Strong")] {
                    if th::chip(ui, (st.glow - v).abs() < 0.05, label, None, pal.primary).clicked() {
                        st.glow = v;
                    }
                }
            });
            note(ui, "The light around focused and selected things.");
        });
        row(ui, "Glass panels", |ui| {
            crate::widgets::slider_scope(ui, |ui| ui.add(egui::Slider::new(&mut st.glass, 0.0..=1.0).trailing_fill(true).custom_formatter(|v, _| {
                if v < 0.05 { "solid".into() } else { format!("{:.0}%", v * 100.0) }
            })));
            note(ui, "How much the background shows through the side panels.");
        });
        row(ui, "Background", |ui| {
            ui.horizontal(|ui| {
                for (b, label) in [(Backdrop::Animated, "Moving grid"), (Backdrop::Still, "Still grid"), (Backdrop::Plain, "Plain")] {
                    if th::chip(ui, st.backdrop == b, label, None, pal.primary).clicked() {
                        st.backdrop = b;
                    }
                }
            });
        });
        group_end(ui);

        row(ui, "Density", |ui| {
            ui.horizontal(|ui| {
                for (d, label) in [(Density::Compact, "Compact"), (Density::Comfortable, "Comfortable"), (Density::Spacious, "Spacious")] {
                    if th::chip(ui, st.density == d, label, None, pal.primary).clicked() {
                        st.density = d;
                    }
                }
            });
            note(ui, "How tall the rows in lists are.");
        });
        row(ui, "Interface size", |ui| {
            ui.horizontal(|ui| {
                for (v, label) in [(0.9, "Small"), (1.0, "Normal"), (1.15, "Large"), (1.3, "Larger")] {
                    if th::chip(ui, (st.ui_scale - v).abs() < 0.02, label, None, pal.primary).clicked() {
                        st.ui_scale = v;
                    }
                }
            });
            note(ui, "Makes text and controls bigger or smaller everywhere.");
        });
        group_end(ui);

        row(ui, "Icons", |ui| {
            ui.horizontal(|ui| {
                if th::chip(ui, !st.emoji_icons, "Line icons", None, pal.primary).clicked() {
                    st.emoji_icons = false;
                }
                if th::chip(ui, st.emoji_icons, "Emoji", None, pal.primary).clicked() {
                    st.emoji_icons = true;
                }
            });
            ui.checkbox(&mut st.tab_icons, crate::i18n::t("Icons on the History / Snippets / Secrets / Settings tabs"));
        });
        row(ui, "Text", |ui| {
            ui.checkbox(&mut st.mono_previews, crate::i18n::t("Show copied text in a monospace font in previews"));
        });
        row(ui, "Motion", |ui| {
            ui.checkbox(&mut st.reduce_motion, crate::i18n::t("Reduce motion (no moving background, pulses or slides)"));
        });
    }

    fn popup_settings(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        use store::{Highlight, PopupPosition};
        row(ui, "Pop-up appears", |ui| {
            crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("popup-pos")
                .selected_text(match st.popup_position {
                    PopupPosition::Cursor => crate::i18n::t("At the pointer"),
                    PopupPosition::MenuIcon => crate::i18n::t("Under the menu-bar icon"),
                    PopupPosition::ScreenCenter => crate::i18n::t("In the middle of the screen"),
                    PopupPosition::LastPosition => crate::i18n::t("Where it was last time"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.popup_position, PopupPosition::Cursor, crate::i18n::t("At the pointer"));
                    ui.selectable_value(&mut st.popup_position, PopupPosition::MenuIcon, crate::i18n::t("Under the menu-bar icon"));
                    ui.selectable_value(&mut st.popup_position, PopupPosition::ScreenCenter, crate::i18n::t("In the middle of the screen"));
                    ui.selectable_value(&mut st.popup_position, PopupPosition::LastPosition, crate::i18n::t("Where it was last time"));
                }));
            note(ui, "The middle of the screen means the screen the pointer is on.");
            note(ui, "Whether the shortcut opens the pop-up or the full window, and how search works, are set in General.");
        });
        group_end(ui);
        row(ui, "Highlight matches", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.highlight, Highlight::Color, crate::i18n::t("Color"));
                ui.radio_value(&mut st.highlight, Highlight::Underline, crate::i18n::t("Underline"));
                ui.radio_value(&mut st.highlight, Highlight::Off, crate::i18n::t("Off"));
            });
        });
        group_end(ui);
        row(ui, "Show", |ui| {
            ui.checkbox(&mut st.popup_preview, crate::i18n::t("Preview panel with details (⌃Space toggles it)"));
            ui.checkbox(&mut st.popup_show_search, crate::i18n::t("Search field (when off, just start typing)"));
            ui.checkbox(&mut st.popup_app_icons, crate::i18n::t("The icon of the app each item came from"));
            ui.checkbox(&mut st.popup_color_swatch, crate::i18n::t("A color swatch for color codes like #4078FF"));
            ui.checkbox(&mut st.popup_show_footer, crate::i18n::t("Footer with Clear history and Settings"));
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::t("Pictures in the list"));
                let pal = crate::theme::pal(ui.ctx());
                for (h, label) in PICTURE_HEIGHTS {
                    if crate::theme::chip(ui, st.popup_image_height == h, label, None, pal.primary).clicked() {
                        st.popup_image_height = h;
                    }
                }
                // A height set before the sizes had names stays as it is until another is picked.
                if !PICTURE_HEIGHTS.iter().any(|(h, _)| *h == st.popup_image_height) {
                    crate::theme::chip(ui, true, &crate::i18n::tf("Custom ({} px)", &[&st.popup_image_height]), None, pal.primary);
                }
            });
        });
        row(ui, "Snippet description", |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("Open it beside the list after"));
                let text = |n: u32| if n == 0 { crate::i18n::t("Never").to_string() } else { crate::i18n::tf("{} s", &[&n]) };
                crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("popup-desc-secs").selected_text(text(st.popup_desc_secs)).width(90.0).show_ui(ui, |ui| {
                    for n in [0u32, 1, 2, 3, 5] {
                        ui.selectable_value(&mut st.popup_desc_secs, n, text(n));
                    }
                }));
            });
            note(ui, "When you rest on a snippet that has a description, a side panel opens with it and closes again when you move on. With the preview panel on, the description is there right away.");
        });
        group_end(ui);
        // The pop-up's keys are in the one list under Shortcuts (#32), with Enter as Paste or Copy
        // by "Paste automatically"; written once there rather than repeated here.
        row(ui, "Keys in the pop-up", |ui| {
            note(ui, "Every key of the pop-up is in the keyboard shortcuts list.");
            if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Keyboard), "Show keyboard shortcuts", false).clicked() {
                self.settings_section = Section::Shortcuts;
            }
        });
    }

    fn menu(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        row(ui, "Icon", |ui| {
            ui.checkbox(&mut st.show_tray, crate::i18n::t("Show the icon with a quick menu"));
            ui.add_enabled_ui(st.show_tray, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t("Style"));
                    crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("icon-style")
                        .selected_text(match st.tray_icon_style {
                            TrayIconStyle::Clipboard => crate::i18n::t("Clipboard"),
                            TrayIconStyle::Stack => crate::i18n::t("Stack"),
                            TrayIconStyle::Bookmark => crate::i18n::t("Bookmark"),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut st.tray_icon_style, TrayIconStyle::Clipboard, crate::i18n::t("Clipboard"));
                            ui.selectable_value(&mut st.tray_icon_style, TrayIconStyle::Stack, crate::i18n::t("Stack"));
                            ui.selectable_value(&mut st.tray_icon_style, TrayIconStyle::Bookmark, crate::i18n::t("Bookmark"));
                        }));
                });
            });
            if let Some(e) = &self.tray_error {
                ui.colored_label(PRIVATE, e);
            }
        });
        group_end(ui);

        row(ui, "Items shown at the top level", |ui| {
            number(ui, &mut st.tray_inline, 0..=50, "items");
            note(ui, "The rest is grouped into folders. Set to 0 to group everything into folders.");
        });
        row(ui, "Items per folder", |ui| number(ui, &mut st.group_size, 5..=100, "items"));
        row(ui, "Item text", |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("Show the first"));
                crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(&mut st.title_length).range(10..=200)));
                ui.label(crate::i18n::t("characters of each item"));
            });
        });
        group_end(ui);

        row(ui, "Menu items", |ui| {
            ui.checkbox(&mut st.tray_show_icons, crate::i18n::t("Show icons (📌 pinned, ⏱ temporary)"));
            ui.checkbox(&mut st.show_numbers, crate::i18n::t("Number the items"));
            ui.add_enabled_ui(st.show_numbers, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    ui.checkbox(&mut st.numbers_from_zero, crate::i18n::t("Start numbering at 0"));
                });
            });
            ui.checkbox(&mut st.tray_number_shortcuts, crate::i18n::t("Use number keys as shortcuts (⌘/Ctrl + number)"));
            ui.checkbox(&mut st.tray_show_snippets, crate::i18n::t("Show snippet folders"));
            ui.add_enabled_ui(st.tray_show_snippets, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    ui.checkbox(&mut st.snippets_above_history, crate::i18n::t("Show snippets above the history"));
                });
            });
            note(ui, "Secrets always show with a 🔒 and their name only.");
        });
        group_end(ui);

        row(ui, "Clear history", |ui| {
            ui.checkbox(&mut st.tray_clear_item, crate::i18n::t("Add a menu item to clear the history"));
            ui.checkbox(&mut st.confirm_clear, crate::i18n::t("Ask before clearing the history"));
        });
        group_end(ui);

        row(ui, "Previews", |ui| {
            ui.checkbox(&mut st.tray_show_images, crate::i18n::t("Show pictures"));
            ui.add_enabled_ui(st.tray_show_images, |ui| {
                ui.horizontal(|ui| {
                    crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(&mut st.tray_image_w).range(16..=300).suffix(" px")));
                    ui.label(crate::i18n::t("wide ×"));
                    crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(&mut st.tray_image_h).range(8..=200).suffix(" px")));
                    ui.label(crate::i18n::t("tall"));
                });
                if cfg!(target_os = "macos") {
                    note(ui, "macOS shows menu pictures at most 18 points tall.");
                }
            });
            ui.checkbox(&mut st.tray_color_preview, crate::i18n::t("Show a color swatch for color codes like #4078FF"));
        });
    }

    fn types(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        row(ui, "Save to history", |ui| {
            ui.checkbox(&mut st.save_text, crate::i18n::t("Text (also links, rich text and HTML, kept as plain text)"));
            ui.checkbox(&mut st.save_images, crate::i18n::t("Pictures and screenshots"));
        });
        group_end(ui);
        row(ui, "Marked confidential", |ui| {
            note(ui, "Password managers and some other apps mark what they copy as confidential.");
            crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("confidential")
                .selected_text(match st.confidential {
                    ConfidentialAction::Temporary => crate::i18n::t("Keep it as temporary"),
                    ConfidentialAction::Ignore => crate::i18n::t("Don't save it"),
                    ConfidentialAction::Record => crate::i18n::t("Save it like anything else"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.confidential, ConfidentialAction::Temporary, crate::i18n::t("Keep it as temporary"));
                    ui.selectable_value(&mut st.confidential, ConfidentialAction::Ignore, crate::i18n::t("Don't save it"));
                    ui.selectable_value(&mut st.confidential, ConfidentialAction::Record, crate::i18n::t("Save it like anything else"));
                }));
            if !cfg!(target_os = "macos") {
                note(ui, "Only macOS tells apps about this mark.");
            }
        });
        row(ui, "Other devices", |ui| {
            ui.add_enabled(
                cfg!(target_os = "macos"),
                egui::Checkbox::new(&mut st.ignore_remote, crate::i18n::t("Don't save what was copied on my other Apple devices")),
            );
        });
        note(ui, "Copies that apps mark as short-lived (like auto-generated one-time codes) are never saved.");
        group_end(ui);
        // Code: any text can be shown as code in a language, and tidied with the formatter.
        // Folded away: most people never need it (#29).
        crate::views::fold_section(ui, "types-code", "Code", None, false, |ui| {
            note(ui, "Any text in the history or in a snippet can be shown as code, with colors for the language you choose. Use “Show as code” on the item.");
            ui.add_space(4.0);
            row(ui, "Spot code", |ui| {
                ui.checkbox(&mut st.code_auto_detect, crate::i18n::t("Mark what I copy as code when it looks like code"));
            });
            row(ui, "Default language", |ui| {
                let current = match st.code_default_lang {
                    Some(l) => l.name().to_string(),
                    None => crate::i18n::t("Detect automatically").to_string(),
                };
                crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt("code-default-lang").selected_text(current).height(260.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.code_default_lang, None, crate::i18n::t("Detect automatically"));
                    ui.separator();
                    for l in crate::code::Lang::ALL {
                        ui.selectable_value(&mut st.code_default_lang, Some(l), l.name());
                    }
                }));
                note(ui, "The language used when you turn a text into code. You can always pick another one on the item.");
            });
            row(ui, "Tidying", |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t("Indent with"));
                    for n in [2usize, 4, 8] {
                        ui.selectable_value(&mut st.code_indent, n, crate::i18n::tf("{} spaces", &[&n]));
                    }
                });
                ui.checkbox(&mut st.code_format_on_convert, crate::i18n::t("Format automatically when a text is turned into code"));
                note(ui, "JSON is re-indented, SQL gets upper-case keywords and one clause per line, languages with { } are re-indented, and the others are only tidied (Python keeps its indentation).");
            });
        });
    }

    fn exclude(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        // Linux on Wayland (or an X11 desktop that doesn't publish the active window) can't say
        // which app is in front: say so and switch the list off rather than ignore it silently.
        let unsupported = match crate::platform::front_app_support() {
            crate::platform::FrontAppSupport::Available => None,
            crate::platform::FrontAppSupport::Wayland => Some(
                "On Wayland, apps can't see which app is in front, so ClipCraft can't exclude apps or tell where a copy came from. To use this list, sign in with an X11 (Xorg) session.",
            ),
            crate::platform::FrontAppSupport::Unavailable => {
                Some("This desktop doesn't say which app is in front, so ClipCraft can't exclude apps or tell where a copy came from.")
            }
        };
        if let Some(msg) = unsupported {
            let pal = crate::theme::pal(ui.ctx());
            ui.horizontal(|ui| {
                crate::icons::show(ui, crate::icons::Icon::Ban, 14.0, pal.temp);
                ui.add(egui::Label::new(RichText::new(crate::i18n::t(msg)).size(12.0).color(pal.temp)).wrap());
            });
            ui.add_space(4.0);
        }
        ui.scope(|ui| {
            if unsupported.is_some() {
                ui.disable();
            }
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.exclude_all_except, false, crate::i18n::t("Ignore the apps listed"));
                ui.radio_value(&mut st.exclude_all_except, true, crate::i18n::t("Ignore all apps except the ones listed"));
            });
            note(ui, if st.exclude_all_except {
                "Only what you copy in the listed apps is saved."
            } else {
                "Nothing you copy while one of these apps is in front is saved."
            });
            // What ClipCraft saw on the last copy, to check the list works for an app.
            let last = self.store.lock().unwrap().last_copy.clone();
            if last.app.is_some() || !last.reason.is_empty() {
                let pal = crate::theme::pal(ui.ctx());
                let app = last.app.clone().unwrap_or_else(|| crate::i18n::t("an unknown app").to_string());
                let (icon, color, text) = if last.saved {
                    (crate::icons::Icon::Check, pal.success, crate::i18n::tf("Last copy: from {} — saved", &[&app]))
                } else {
                    let why = crate::i18n::t(last.reason);
                    (crate::icons::Icon::Ban, pal.temp, crate::i18n::tf("Last copy: from {} — not saved ({})", &[&app, &why]))
                };
                ui.horizontal(|ui| {
                    crate::icons::show(ui, icon, 14.0, color);
                    ui.label(RichText::new(text).size(12.0).color(color));
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            }
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_height(220.0);
                    ui.set_width(ui.available_width());
                    if st.excluded_apps.is_empty() {
                        ui.label(RichText::new(crate::i18n::t("No apps excluded.")).color(ui.visuals().weak_text_color()));
                    }
                    for (i, a) in st.excluded_apps.iter().enumerate() {
                        // Icon and name only (the id shows on hover).
                        let on = self.exclude_sel == Some(i);
                        let icon = self.app_icon(ui.ctx(), &a.path);
                        if Self::picker_row(ui, a, icon, on, false).clicked() {
                            self.exclude_sel = Some(i);
                        }
                    }
                });
            ui.horizontal(|ui| {
                let recent: Vec<AppRef> = self.store.lock().unwrap().recent_apps.clone();
                // "+" opens a picker to choose the app itself (like Finder's Open dialog).
                if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Plus), "", false).on_hover_text(crate::i18n::t("Choose apps to exclude")).named(crate::i18n::t("Choose apps to exclude")).clicked() {
                    self.open_app_picker();
                }
                if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Minus), "", false).on_hover_text(crate::i18n::t("Remove the selected app")).named(crate::i18n::t("Remove the selected app")).clicked() {
                    if let Some(i) = self.exclude_sel.take() {
                        if i < st.excluded_apps.len() {
                            st.excluded_apps.remove(i);
                        }
                    }
                }
                ui.add_space(8.0);
                // Stays open while you type a name in it.
                let button = crate::theme::ghost_button(ui, "Recent apps ▾", false);
                egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.label(RichText::new(crate::i18n::t("Apps you used recently")).strong());
                    let mut any = false;
                    let candidates: Vec<AppRef> =
                        recent.into_iter().filter(|a| !st.excluded_apps.iter().any(|e| e.matches(a))).collect();
                    for a in &candidates {
                        any = true;
                        if ui.button(&a.name).on_hover_text(&a.id).clicked() {
                            st.excluded_apps.push(a.clone());
                            ui.close();
                        }
                    }
                    if !any {
                        ui.label(RichText::new(crate::i18n::t("Switch to the app once, then come back here.")).color(ui.visuals().weak_text_color()));
                    }
                    ui.separator();
                    ui.label(crate::i18n::t("Or type its name:"));
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::field(egui::TextEdit::singleline(&mut self.exclude_new)).desired_width(160.0));
                        if crate::theme::ghost_button(ui, "Add", false).clicked() && !self.exclude_new.trim().is_empty() {
                            st.excluded_apps.push(AppRef { name: self.exclude_new.trim().to_string(), ..Default::default() });
                            self.exclude_new.clear();
                            ui.close();
                        }
                    });
                });
            });

        });
        group_end(ui);
        self.ignore_text(ui, st);
    }

    /// "Don't save text like this": plain choices for the usual cases (#29), and the raw
    /// patterns (regular expressions) folded under "Advanced pattern". Every choice reads and
    /// writes `ignore_patterns` itself, so settings saved before keep working as they were.
    fn ignore_text(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        ui.label(RichText::new(crate::i18n::t("Don't save text like this")).strong());
        note(ui, "Wherever you copy it from.");
        ui.add_space(2.0);
        let found = ignore_presets(&st.ignore_patterns);
        let mut six = found.six;
        if ui.checkbox(&mut six, crate::i18n::t("6-digit codes, like 482913 (one-time codes)")).changed() {
            set_exact(&mut st.ignore_patterns, SIX_DIGITS, six);
        }
        let mut long = found.long;
        if ui.checkbox(&mut long, crate::i18n::t("Long numbers (10 digits or more)")).changed() {
            set_exact(&mut st.ignore_patterns, LONG_NUMBERS, long);
        }
        // "Anything containing: [words]". The words are edited as a draft and written when the
        // field is left (or Enter), so half-typed words never become patterns.
        let draft_id = egui::Id::unique("settings-ignore-words-draft");
        let on_id = egui::Id::unique("settings-ignore-words-on");
        let saved = found.words.join(", ");
        let mut on = !found.words.is_empty() || ui.data(|d| d.get_temp::<bool>(on_id)).unwrap_or(false);
        let mut focus = false;
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut on, crate::i18n::t("Anything containing:")).changed() {
                ui.data_mut(|d| d.insert_temp(on_id, on));
                if on {
                    // Words from earlier in this session come back.
                    let draft = ui.data(|d| d.get_temp::<String>(draft_id)).unwrap_or_default();
                    set_words(&mut st.ignore_patterns, &split_words(&draft));
                    focus = draft.trim().is_empty();
                } else {
                    ui.data_mut(|d| d.insert_temp(draft_id, saved.clone()));
                    set_words(&mut st.ignore_patterns, &[]);
                }
            }
            let mut text = ui.data(|d| d.get_temp::<String>(draft_id)).filter(|_| on).unwrap_or_else(|| saved.clone());
            let r = ui.add_enabled(
                on,
                crate::theme::field(egui::TextEdit::singleline(&mut text)).hint_text(crate::i18n::t("password, PIN")).desired_width(220.0),
            );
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
        });
        if on {
            note(ui, "Separate words with commas. Capital letters don't matter.");
        }
        ui.add_space(4.0);

        let others = found.other.len();
        let count = (others > 0).then_some(others);
        crate::views::fold_section(ui, "ignore-advanced", "Advanced pattern", count, false, |ui| {
            note(ui, "For experts: copies that match any of these regular expressions are never saved.");
            let mut remove = None;
            for &i in &found.other {
                let pat = &st.ignore_patterns[i];
                ui.horizontal(|ui| {
                    let ok = regex::Regex::new(pat.trim()).is_ok();
                    let pal = crate::theme::pal(ui.ctx());
                    ui.label(RichText::new(pat).monospace().color(if ok { pal.text } else { pal.danger }));
                    if !ok {
                        ui.label(RichText::new(crate::i18n::t("not a valid pattern")).size(11.0).color(pal.danger));
                    }
                    if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Minus), "", false).on_hover_text(crate::i18n::t("Remove")).named(crate::i18n::t("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                st.ignore_patterns.remove(i);
            }
            ui.horizontal(|ui| {
                let r = ui.add(crate::theme::field(egui::TextEdit::singleline(&mut self.pattern_new)).hint_text(crate::i18n::t("a pattern, like ^\\d{6}$")).desired_width(240.0).font(egui::TextStyle::Monospace));
                let valid = !self.pattern_new.trim().is_empty() && regex::Regex::new(self.pattern_new.trim()).is_ok();
                let add = ui.add_enabled_ui(valid, |ui| crate::theme::ghost_button(ui, "Add", false)).inner.clicked()
                    || (valid && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if add {
                    st.ignore_patterns.push(self.pattern_new.trim().to_string());
                    self.pattern_new.clear();
                }
            });
        });
    }

    fn shortcut_field(&mut self, ui: &mut egui::Ui, st: &mut store::Settings, action: HotAction) {
        let mut value = action.setting(st).clone();
        if self.record_field(ui, crate::app::RecKey::Action(action), &mut value, 230.0) {
            *action.setting(st) = value;
        }
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context, st: &mut store::Settings) {
        note(ui, "These work from any app. Click a box and press the keys you want.");
        ui.add_space(6.0);
        for (i, action) in HotAction::ALL.into_iter().enumerate() {
            if i == 3 {
                group_end(ui);
            }
            row(ui, action.label(), |ui| self.shortcut_field(ui, st, action));
        }
        if let Some(e) = &self.hotkey_error {
            ui.colored_label(PRIVATE, e);
        }
        group_end(ui);
        row(ui, "Snippets", |ui| {
            note(ui, "Snippet folders and single snippets get their own shortcuts on the Snippets screen.");
        });
        row(ui, "Discover them", |ui| {
            note(ui, "Hold ⌘ (Ctrl on Windows and Linux) on any screen, in the pop-up or in a dialog:");
            ui.checkbox(&mut st.shortcut_badges, crate::i18n::t("Show each action's shortcut as a badge on its button"));
            ui.checkbox(&mut st.shortcut_card, crate::i18n::t("Show a strip at the bottom listing the screen's shortcuts"));
            note(ui, "The strip is part of the window: it never opens over other windows or dialogs.");
        });
        // The read-only "Keyboard shortcuts" list (every key in the window and the pop-up). It
        // replaced the reference notes that used to end this section (#29).
        group_end(ui);
        crate::keys::shortcut_reference(ui, st.auto_paste);
    }

    fn privacy(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &mut store::Settings) {
        note(ui, "New in ClipCraft: classic clipboard managers keep everything you copy. Here passwords, card numbers and keys can delete themselves, and anything can be kept as a named secret in your system's vault.");
        ui.add_space(8.0);
        how_it_works(ui);
        ui.add_space(6.0);
        row(ui, "Temporary items", |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("Delete themselves after"));
                crate::widgets::slider_scope(ui, |ui| ui.add(egui::Slider::new(&mut st.sensitive_ttl_secs, 10..=3600).suffix(" s").logarithmic(true).trailing_fill(true)));
            });
            ui.checkbox(&mut st.clear_clipboard_on_expire, crate::i18n::t("Also wipe them from the clipboard (and secrets you copy)"));
            note(ui, "Temporary items are never written to disk.");
        });
        group_end(ui);
        row(ui, "Passwords, cards, keys", |ui| {
            ui.checkbox(&mut st.detect_sensitive, crate::i18n::t("Spot them automatically"));
            ui.add_enabled_ui(st.detect_sensitive, |ui| {
                ui.radio_value(&mut st.sensitive_action, SensitiveAction::Expire, crate::i18n::t("Make them temporary"));
                ui.radio_value(&mut st.sensitive_action, SensitiveAction::Ignore, crate::i18n::t("Don't record them at all"));
                ui.radio_value(&mut st.sensitive_action, SensitiveAction::Keep, crate::i18n::t("Keep them, just hidden"));
            });
            ui.checkbox(&mut st.mask_sensitive, crate::i18n::t("Hide their contents until I press Show"));
        });
        group_end(ui);
        let (place, count) = {
            let s = self.store.lock().unwrap();
            (s.vault.place(), s.secrets.len())
        };
        row(ui, "Secrets", |ui| {
            let place = crate::i18n::t(place);
            ui.label(if count == 1 { crate::i18n::tf("1 secret saved in {}", &[&place]) } else { crate::i18n::tf("{} secrets saved in {}", &[&count, &place]) });
            note(ui, "Use “Save to Secrets” on any item to keep it under a name. In the history and the menu it shows as 🔒 and its name only.");
            if crate::theme::ghost_button(ui, "Manage secrets…", false).clicked() {
                self.tab = crate::app::Tab::Secrets;
            }
        });
        group_end(ui);
        row(ui, "Updates", |ui| {
            ui.checkbox(&mut st.check_updates, crate::i18n::t("Check for updates automatically"));
            note(ui, "Once a day ClipCraft asks GitHub whether a newer version is out. It sends only its version and the name of your system, never what you copy. “Check for updates” in About and in the menu still works when this is off.");
        });
        group_end(ui);
        let dir = self.store.lock().unwrap().data_dir.clone();
        row(ui, "Your data", |ui| {
            let where_ = dir.map(|d| d.display().to_string()).unwrap_or_else(|| "memory only (sample data)".into());
            ui.label(RichText::new(where_).monospace().size(12.0));
            ui.horizontal(|ui| {
                if crate::theme::ghost_button(ui, "Export history…", false).clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_file_name("history.json").save_file() {
                        if let Ok(b) = self.store.lock().unwrap().history_export() {
                            let _ = std::fs::write(path, b);
                        }
                    }
                }
                if crate::theme::ghost_button(ui, "Clear history…", true).clicked() {
                    self.confirm_clear = true;
                    let _ = ctx;
                }
            });
        });
    }

    fn advanced(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        row(ui, "Bring over from Clipy", |ui| {
            if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Copy), "Import settings and snippets…", false).clicked() {
                self.open_welcome();
            }
        });
        row(ui, "Start over", |ui| {
            if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Trash), "Restore factory settings…", true).clicked() {
                self.reset_dialog = Some(crate::onboarding::ResetDialog {
                    level: crate::onboarding::ResetLevel::Settings,
                    confirm: String::new(),
                });
            }
            note(ui, "Choose how much to reset; you can save a backup first.");
        });
        group_end(ui);
        row(ui, "Clearing the history", |ui| {
            ui.checkbox(&mut st.clear_system_clipboard, crate::i18n::t("Also clear the system clipboard"));
        });
        row(ui, "Skip one copy", |ui| {
            note(ui, "Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.");
        });
        group_end(ui);
        row(ui, "While choosing an item", |ui| {
            ui.checkbox(&mut st.alt_deletes, crate::i18n::t("Hold ⌥ Option / Alt to delete it from the history"));
            ui.checkbox(&mut st.shift_paste_deletes, crate::i18n::t("Hold ⇧ Shift to paste it and then delete it"));
            note(ui, "Works with Enter and clicks in the window (Shift with a double-click).");
        });
    }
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
            let mut f = Field { ctx: egui::Context::default(), value, plain, rect: Rect::NOTHING, commits: Vec::new() };
            f.frame(vec![]);
            f
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), events, ..Default::default() };
            let plain = self.plain;
            let value = &mut self.value;
            let mut rect = Rect::NOTHING;
            let mut commit = None;
            self.ctx
                .run_ui(input, |ui| {
                    rect = ui
                        .horizontal(|ui| {
                            if plain {
                                crate::theme::field_scope(ui, |ui| ui.add(egui::DragValue::new(&mut *value).range(5..=10_000)));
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
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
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
            let key = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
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
        assert_eq!(st.max_age_days_last, 7, "the number is remembered for when the box is ticked again");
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
        let st: store::Settings = serde_json::from_str(OLD_SETTINGS).expect("an old settings file still loads");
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
        assert!(!PICTURE_HEIGHTS.iter().any(|(h, _)| *h == st.popup_image_height), "55 px shows as Custom, kept as it is");
        assert_eq!(st.search_mode, store::SearchMode::Fuzzy);
        assert_eq!((st.save_duplicates, st.replace_duplicate), (false, false));
        assert_eq!(st.title_length, 80);
        assert_eq!(st.open_mode, store::OpenMode::Window);
        assert_eq!(st.hotkey_history, "CmdOrCtrl+Alt+V");
        assert!(st.code_auto_detect && st.code_format_on_convert && st.code_indent == 2);
        let found = ignore_presets(&st.ignore_patterns);
        assert_eq!(found, IgnorePresets { six: true, long: true, words: vec!["password".into()], other: vec![2] });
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
        assert!(crate::update::due(st.check_updates, st.update_last_check, store::now_secs()), "checks soon after the upgrade");

        old["check_updates"] = false.into();
        old["update_last_check"] = 1_800_000_000u64.into();
        old["update_known"] = serde_json::json!({"version": "0.5.0", "url": "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0", "notes": "New"});
        let st: store::Settings = serde_json::from_value(old).unwrap();
        assert!(!st.check_updates);
        assert_eq!(st.update_last_check, 1_800_000_000);
        assert_eq!(st.update_known.as_ref().map(|r| r.version.as_str()), Some("0.5.0"));
        let again: store::Settings = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(again.update_known, st.update_known);
        assert!(!crate::update::due(again.check_updates, 0, store::now_secs()), "off stays off");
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
        let mut pats: Vec<String> = serde_json::from_value::<store::Settings>(serde_json::from_str(OLD_SETTINGS).unwrap()).unwrap().ignore_patterns;
        let before = pats.clone();
        // Writing the same words back changes nothing at all.
        set_words(&mut pats, &["password".to_string()]);
        assert_eq!(pats, before);
        set_exact(&mut pats, SIX_DIGITS, true);
        assert_eq!(pats, before, "already there: not added twice");

        set_exact(&mut pats, SIX_DIGITS, false);
        set_exact(&mut pats, LONG_NUMBERS, false);
        assert_eq!(pats, vec!["(?i)password".to_string(), r"\bACME-\d+".to_string()]);
        set_words(&mut pats, &split_words("password, PIN code , a.b,"));
        assert_eq!(ignore_presets(&pats).words, vec!["password", "PIN code", "a.b"]);
        assert!(pats.contains(&r"\bACME-\d+".to_string()), "the person's own pattern stays");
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
        let st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).expect("an old settings file still loads");
        assert_eq!(st.color_theme, ColorTheme::Default);
        assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::System);
        let again = serde_json::to_value(&st).unwrap();
        for (k, v) in old.as_object().unwrap() {
            assert_eq!(again.get(k), Some(v), "setting {k} changed");
        }
        assert_eq!(again["color_theme"], "Default");
        // Existing users keep their look: accent, glow, glass, background, preview font.
        assert_eq!((st.accent, st.glow, st.glass, st.backdrop, st.mono_previews), (crate::theme::Accent::Cyan, 1.0, 0.5, crate::theme::Backdrop::Animated, true));
        // And the palette the app draws with is the Dark or Light one with that accent.
        let p = crate::theme::Prefs { color: st.color_theme, accent: st.accent, glow: st.glow, glass: st.glass, backdrop: st.backdrop, density: st.density };
        assert_eq!(crate::theme::palette_for(true, &p).accent_fill, crate::theme::Accent::Cyan.tokens(true).fill);
    }

    /// Slate §3.5 test 2: each card stores both fields and reads back as itself, through JSON too.
    #[test]
    fn theme_cards_round_trip() {
        for card in ThemeCard::ALL {
            let mut st = store::Settings::default();
            card.apply(&mut st);
            assert_eq!(ThemeCard::of(st.theme, st.color_theme), card);
            let back = store::Settings::from_file(&serde_json::to_vec(&st).unwrap()).unwrap();
            assert_eq!(ThemeCard::of(back.theme, back.color_theme), card, "{card:?} after a save");
        }
        // The table of spec §3.2.
        assert_eq!(ThemeCard::Midnight.fields(), (ThemeChoice::Dark, ColorTheme::Midnight));
        assert_eq!(ThemeCard::Sepia.fields(), (ThemeChoice::Light, ColorTheme::Sepia));
        assert_eq!(ThemeCard::Forest.fields(), (ThemeChoice::Dark, ColorTheme::Forest));
        assert_eq!(ThemeCard::HighContrast.fields(), (ThemeChoice::Dark, ColorTheme::HighContrast));
        assert_eq!(ThemeCard::System.fields(), (ThemeChoice::System, ColorTheme::Default));
    }

    /// Slate §3.5 test 3: an optional theme wins over a `theme` that doesn't match its base.
    #[test]
    fn optional_theme_wins_over_an_inconsistent_base() {
        let st = store::Settings::from_file(br#"{"theme":"Light","color_theme":"Midnight"}"#).unwrap();
        assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::Midnight);
        let p = crate::theme::Prefs { color: st.color_theme, ..Default::default() };
        // Whatever base egui is in, the palette is Midnight's dark one.
        assert!(crate::theme::palette_for(false, &p).dark);
        assert_eq!(crate::theme::palette_for(false, &p), crate::theme::palette_for(true, &p));
        assert_eq!(egui_theme(st.theme, st.color_theme), egui::ThemePreference::Dark);
        assert_eq!(title_bar_theme(st.theme, st.color_theme, false, false), egui::SystemTheme::Dark);
        // And Sepia is light even when `theme` says Dark.
        assert_eq!(egui_theme(ThemeChoice::Dark, ColorTheme::Sepia), egui::ThemePreference::Light);
    }

    /// Spec §5.2: the System card hands the title bar back to the system (so macOS keeps
    /// following its appearance), except on X11; every other card pins its base.
    #[test]
    fn system_card_lets_the_title_bar_follow_the_system() {
        for resolved_dark in [false, true] {
            assert_eq!(title_bar_theme(ThemeChoice::System, ColorTheme::Default, false, resolved_dark), egui::SystemTheme::SystemDefault);
        }
        assert_eq!(title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, true), egui::SystemTheme::Dark);
        assert_eq!(title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, false), egui::SystemTheme::Light);
        assert_eq!(egui_theme(ThemeChoice::System, ColorTheme::Default), egui::ThemePreference::System);
        for card in ThemeCard::ALL.into_iter().filter(|c| *c != ThemeCard::System) {
            let (theme, color) = card.fields();
            let want = if color.base_dark().unwrap_or(theme == ThemeChoice::Dark) { egui::SystemTheme::Dark } else { egui::SystemTheme::Light };
            for x11 in [false, true] {
                assert_eq!(title_bar_theme(theme, color, x11, false), want, "{card:?}");
            }
        }
    }

    /// Slate §3.5 test 7 and §8.2: the look hooks of check pictures.
    #[test]
    fn look_hooks_set_the_right_fields() {
        use crate::theme::{Accent, Backdrop, Density};
        let with = |pairs: &[(&str, &str)]| {
            let mut st = store::Settings::default();
            let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            apply_look_hooks(&mut st, |k| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()));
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
            assert_eq!(ThemeCard::of(st.theme, st.color_theme), card, "CLIPCRAFT_THEME={v}");
        }
        // An unknown value changes nothing.
        let st = with(&[("CLIPCRAFT_THEME", "ocean")]);
        assert_eq!((st.theme, st.color_theme), (ThemeChoice::System, ColorTheme::Default));
        for a in Accent::ALL {
            assert_eq!(with(&[("CLIPCRAFT_ACCENT", &format!("{a:?}").to_lowercase())]).accent, a);
        }
        let on = with(&[("CLIPCRAFT_FX", "on")]);
        assert_eq!((on.glow, on.glass, on.backdrop), (1.0, 0.5, Backdrop::Still));
        let off = with(&[("CLIPCRAFT_FX", "off"), ("CLIPCRAFT_ACCENT", "rose")]);
        assert_eq!((off.glow, off.glass, off.backdrop, off.accent), (0.0, 0.0, Backdrop::Plain, Accent::Rose));
        for (v, d) in [("compact", Density::Compact), ("comfortable", Density::Comfortable), ("spacious", Density::Spacious)] {
            assert_eq!(with(&[("CLIPCRAFT_DENSITY", v)]).density, d);
        }
        // No hooks: the settings stay as they were.
        let none = with(&[]);
        assert_eq!(serde_json::to_value(&none).unwrap(), serde_json::to_value(store::Settings::default()).unwrap());
    }

    /// The Theme row lists the seven cards in their language, and the accent row is disabled
    /// with its caption for the themes that have their own accent (spec §2.6, Q4).
    #[test]
    fn theme_names_are_translated() {
        use crate::i18n::{Language, set_language};
        set_language(Language::Portuguese);
        let names: Vec<_> = ThemeCard::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names, ["Sistema", "Claro", "Escuro", "Meia-noite", "Sépia", "Floresta", "Alto contraste"]);
        assert_eq!(crate::i18n::t("This theme has its own accent."), "Este tema tem sua própria cor.");
        set_language(Language::English);
        for card in ThemeCard::ALL {
            let (_, color) = card.fields();
            assert_eq!(color.own_accent(), !matches!(card, ThemeCard::System | ThemeCard::Light | ThemeCard::Dark), "{card:?}");
        }
    }
}
