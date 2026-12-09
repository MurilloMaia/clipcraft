//! Settings → Exclusions: the list of apps, the "Don't save text like this" patterns, and the note
//! about skipping one copy.

use super::SettingsState;
use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{self, AppRef};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, StatusKind, checkbox};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

/// "Don't save 6-digit codes": the pattern it stands for in `ignore_patterns`.
pub(super) const SIX_DIGITS: &str = r"^\d{6}$";
/// "Don't save long numbers (10 digits or more)".
pub(super) const LONG_NUMBERS: &str = r"^\d{10,}$";

/// What the plain "Don't save text like this" choices find in the stored patterns.
#[derive(Debug, Default, PartialEq)]
pub(super) struct IgnorePresets {
    pub(super) six: bool,
    pub(super) long: bool,
    /// Words from "anything containing" patterns: `(?i)` and an escaped plain word.
    pub(super) words: Vec<String>,
    /// Positions of every other pattern (shown under "Advanced pattern").
    pub(super) other: Vec<usize>,
}

/// The pattern for "anything containing: word" (any capitals).
pub(super) fn word_pattern(word: &str) -> String {
    format!("(?i){}", regex::escape(word))
}

/// The word, if `pat` is exactly what `word_pattern` makes ("(?i)password" from the old
/// Examples menu is one). Anything else is a real pattern and stays under "Advanced pattern".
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

pub(super) fn ignore_presets(pats: &[String]) -> IgnorePresets {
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
pub(super) fn set_exact(pats: &mut Vec<String>, pat: &str, on: bool) {
    let has = pats.iter().any(|p| p.trim() == pat);
    if on && !has {
        pats.push(pat.to_string());
    } else if !on {
        pats.retain(|p| p.trim() != pat);
    }
}

/// Make the "anything containing" patterns exactly these words (the other patterns stay).
pub(super) fn set_words(pats: &mut Vec<String>, words: &[String]) {
    if ignore_presets(pats).words == words {
        return;
    }
    pats.retain(|p| pattern_word(p).is_none());
    pats.extend(words.iter().map(|w| word_pattern(w)));
}

/// "password, PIN ,, code" → ["password", "PIN", "code"].
pub(super) fn split_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        if !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
    out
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
    /// "Don't save text like this": plain choices for the usual cases (#29), and the raw
    /// patterns (regular expressions) under "Advanced pattern". Every choice reads and writes
    /// `ignore_patterns` itself, so settings saved before keep working as they were (#70).
    pub(super) fn ignore_text(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::OLD_SETTINGS;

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
}
