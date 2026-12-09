//! Settings → Exclusions: the list of apps, the "Don't save text like this" patterns, and the note
//! about skipping one copy.

use super::SettingsState;
use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{self, AppRef};
use crate::sync::LockExt;
use crate::theme::{self as th, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, CornerRadius, Margin, Stroke};

/// "Don't save 6-digit codes": the pattern it stands for in `ignore_patterns`.
pub(super) const SIX_DIGITS: &str = r"^\d{6}$";
/// "Don't save long numbers (10 digits or more)".
pub(super) const LONG_NUMBERS: &str = r"^\d{10,}$";

/// The pattern for "anything containing: word" (any capitals).
pub(super) fn word_pattern(word: &str) -> String {
    format!("(?i){}", regex::escape(word))
}

/// The word, if `pat` is exactly what `word_pattern` makes ("(?i)password" from the old
/// Examples menu is one). Anything else is a real pattern.
pub(super) fn pattern_word(pat: &str) -> Option<String> {
    let rest = pat.trim().strip_prefix("(?i)")?;
    let mut word = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        word.push(if c == '\\' { chars.next()? } else { c });
    }
    let plain = !word.is_empty() && word.trim() == word && !word.contains(',');
    (plain && regex::escape(&word) == rest).then_some(word)
}

/// What a stored pattern is, for the list's rows.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum IgnoreKind {
    /// "6-digit codes" or "Long numbers": a preset of the catalogue.
    Preset(&'static str),
    /// "(?i)" and an escaped plain word.
    Word(String),
    /// Any other pattern.
    Pattern,
}

/// The two presets of the catalogue: the key, the pattern, the name and an example each way.
pub(super) const PRESETS: [(&str, &str); 2] = [("six", SIX_DIGITS), ("long", LONG_NUMBERS)];

pub(super) fn ignore_kind(pat: &str) -> IgnoreKind {
    match pat.trim() {
        SIX_DIGITS => IgnoreKind::Preset("six"),
        LONG_NUMBERS => IgnoreKind::Preset("long"),
        other => pattern_word(other).map_or(IgnoreKind::Pattern, IgnoreKind::Word),
    }
}

/// Add one exact preset pattern, unless it is there.
pub(super) fn add_exact(pats: &mut Vec<String>, pat: &str) {
    if !pats.iter().any(|p| p.trim() == pat) {
        pats.push(pat.to_string());
    }
}

impl ShelfApp {
    pub(super) fn exclude(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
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
    }
}

impl SettingsState {
    /// "Don't save text like this": the same list component as Privacy & secrets → Sensitive
    /// text (`rules_list`), with the one action "Don't save", the two presets as its catalogue and
    /// the person's words and patterns as its own rules. Every row reads and writes
    /// `ignore_patterns` itself, so settings saved before keep working as they were (#70).
    pub(super) fn ignore_text(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        anchored(ui, crate::tours::SettingKey::IgnoreText, |ui| {
            group(ui, "Don't save text like this");
            note(ui, "Wherever you copy it from.");
        });
        let mut list = IgnoreList {
            patterns: &mut st.ignore_patterns,
        };
        super::rules_list::show(ui, &mut self.rules_ignore, &mut list);
        ui.add_space(8.0);
        note(
            ui,
            "This runs before the sensitive-text rules in Privacy & secrets: a copy caught here is never saved, so none of those rules sees it.",
        );
    }
}

/// Exclusions → Don't save text like this, as a list for the shared component: the rows are
/// `ignore_patterns` in order, with no switch (a pattern is in the list or it is not).
pub(super) struct IgnoreList<'a> {
    pub(super) patterns: &'a mut Vec<String>,
}

fn preset_name(key: &str) -> &'static str {
    match key {
        "six" => t("6-digit codes, like 482913 (one-time codes)"),
        _ => t("Long numbers (10 digits or more)"),
    }
}

impl super::rules_list::RuleList for IgnoreList<'_> {
    fn shape(&self) -> super::rules_list::Shape {
        super::rules_list::Shape {
            salt: "ignore-rules",
            switchable: false,
            names: false,
            plain: true,
            actions: &["Don't save"],
            form_note: Some("A copy that matches is never saved."),
            test_hint: "Paste a text to see whether it would be saved. Nothing you paste here is saved.",
            empty: "Nothing is excluded by its text.",
        }
    }

    fn rows(&self) -> Vec<super::rules_list::Row> {
        self.patterns
            .iter()
            .map(|p| {
                let bad = regex::Regex::new(p.trim())
                    .err()
                    .map(|_| t("Not in use: not a valid pattern").to_string());
                let (name, kind, detail, can_edit) = match ignore_kind(p) {
                    IgnoreKind::Preset(key) => (
                        preset_name(key).to_string(),
                        t("Preset"),
                        String::new(),
                        false,
                    ),
                    IgnoreKind::Word(w) => (
                        tf("Contains “{}”", &[&w]),
                        t("Word"),
                        t("any capitals").to_string(),
                        true,
                    ),
                    IgnoreKind::Pattern => {
                        (p.trim().to_string(), t("Pattern"), String::new(), true)
                    }
                };
                super::rules_list::Row {
                    name,
                    kind: kind.to_string(),
                    action: t("never saved").to_string(),
                    detail,
                    on: true,
                    can_switch: false,
                    can_edit,
                    can_remove: true,
                    choices: Vec::new(),
                    problem: bad,
                }
            })
            .collect()
    }

    fn switch(&mut self, _row: usize, _on: bool) {}

    fn remove(&mut self, row: usize) {
        if row < self.patterns.len() {
            self.patterns.remove(row);
        }
    }

    fn choose(&mut self, _row: usize, _choice: usize) {}

    fn catalogue(&self) -> Vec<super::rules_list::CatalogEntry> {
        [
            ("six", "482913", "4829131"),
            ("long", "1234567890", "123456789"),
        ]
        .into_iter()
        .map(|(key, yes, no)| super::rules_list::CatalogEntry {
            key: if key == "six" { "six" } else { "long" },
            group: t("Numbers"),
            name: preset_name(key).to_string(),
            description: if key == "six" {
                t("A text that is only six digits.").to_string()
            } else {
                t("A text that is only digits, ten or more.").to_string()
            },
            example_match: yes,
            example_miss: no,
            added: self.patterns.iter().any(|p| {
                ignore_kind(p) == IgnoreKind::Preset(if key == "six" { "six" } else { "long" })
            }),
        })
        .collect()
    }

    fn add(&mut self, key: &str) {
        if let Some((_, pat)) = PRESETS.iter().find(|(k, _)| *k == key) {
            add_exact(self.patterns, pat);
        }
    }

    fn draft(&self, row: usize) -> Option<super::rules_list::Draft> {
        let p = self.patterns.get(row)?;
        match ignore_kind(p) {
            IgnoreKind::Preset(_) => None,
            IgnoreKind::Word(w) => Some(super::rules_list::Draft {
                pattern: w,
                plain: true,
                ..Default::default()
            }),
            IgnoreKind::Pattern => Some(super::rules_list::Draft {
                pattern: p.trim().to_string(),
                ..Default::default()
            }),
        }
    }

    fn name_taken(&self, _name: &str, _editing: Option<usize>) -> bool {
        false
    }

    fn save(&mut self, editing: Option<usize>, d: &super::rules_list::Draft) {
        let pattern = super::rules_list::pattern_of(d, d.plain);
        match editing.and_then(|i| self.patterns.get_mut(i)) {
            Some(slot) => *slot = pattern,
            None => {
                if !self.patterns.iter().any(|p| p.trim() == pattern) {
                    self.patterns.push(pattern);
                }
            }
        }
    }

    fn test(&self, text: &str) -> String {
        let sources: Vec<clipcraft_text::rules::Source> = self
            .patterns
            .iter()
            .map(clipcraft_text::rules::Source::new)
            .collect();
        let m = clipcraft_text::rules::Matcher::new(&sources);
        match m.first(text.trim(), clipcraft_text::rules::Scope::Anywhere) {
            Some(i) => {
                let name = match ignore_kind(&self.patterns[i]) {
                    IgnoreKind::Preset(key) => preset_name(key).to_string(),
                    IgnoreKind::Word(w) => tf("Contains “{}”", &[&w]),
                    IgnoreKind::Pattern => self.patterns[i].trim().to_string(),
                };
                tf("Not saved: it matches {}.", &[&name])
            }
            None => t("No pattern matches this text: it would be saved.").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::rules_list::RuleList;
    use crate::settings_ui::tests::OLD_SETTINGS;

    #[test]
    fn only_plain_words_count_as_words() {
        assert_eq!(pattern_word("(?i)password").as_deref(), Some("password"));
        assert_eq!(pattern_word(r"(?i)a\.b").as_deref(), Some("a.b"));
        assert_eq!(pattern_word(r"(?i)\d+"), None);
        assert_eq!(pattern_word("(?i)pass.*word"), None);
        assert_eq!(pattern_word("password"), None);
        assert_eq!(pattern_word("(?i)"), None);
    }

    #[test]
    fn a_stored_pattern_is_a_preset_a_word_or_a_pattern() {
        assert_eq!(ignore_kind(SIX_DIGITS), IgnoreKind::Preset("six"));
        assert_eq!(
            ignore_kind(&format!(" {LONG_NUMBERS} ")),
            IgnoreKind::Preset("long")
        );
        assert_eq!(ignore_kind("(?i)PIN"), IgnoreKind::Word("PIN".into()));
        assert_eq!(ignore_kind(r"\bACME-\d+"), IgnoreKind::Pattern);
    }

    /// The list edits `ignore_patterns` and nothing else: the rows are the patterns in order,
    /// the presets add and remove exactly their own, and an edit changes one pattern in place.
    #[test]
    fn the_list_reads_and_writes_the_stored_patterns_only() {
        let mut pats = vec![
            SIX_DIGITS.to_string(),
            "(?i)password".to_string(),
            r"\bACME-\d+".to_string(),
        ];
        let before = pats.clone();
        let mut list = IgnoreList {
            patterns: &mut pats,
        };
        let rows = list.rows();
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .all(|r| r.action == "never saved" && !r.can_switch)
        );
        assert!(!rows[0].can_edit && rows[1].can_edit && rows[2].can_edit);
        list.add("six");
        assert_eq!(
            *list.patterns, before,
            "a preset already there is not added twice"
        );
        list.add("long");
        assert_eq!(list.patterns.last().map(String::as_str), Some(LONG_NUMBERS));
        assert!(list.catalogue().iter().all(|e| e.added));
        // An edit changes one pattern; a word is written as a word pattern.
        let mut d = list.draft(1).expect("a word can be edited");
        assert_eq!((d.pattern.as_str(), d.plain), ("password", true));
        d.pattern = "PIN code".into();
        list.save(Some(1), &d);
        assert_eq!(list.patterns[1], "(?i)PIN code");
        list.remove(0);
        assert_eq!(list.patterns[0], "(?i)PIN code");
        assert_eq!(
            list.patterns[1], before[2],
            "the person's own pattern stays"
        );
    }

    #[test]
    fn what_the_old_presets_wrote_is_still_recognised() {
        let st: store::Settings =
            serde_json::from_value(serde_json::from_str(OLD_SETTINGS).unwrap()).unwrap();
        let kinds: Vec<IgnoreKind> = st.ignore_patterns.iter().map(|p| ignore_kind(p)).collect();
        assert_eq!(
            kinds,
            vec![
                IgnoreKind::Preset("six"),
                IgnoreKind::Word("password".into()),
                IgnoreKind::Pattern,
                IgnoreKind::Preset("long"),
            ]
        );
    }
}
