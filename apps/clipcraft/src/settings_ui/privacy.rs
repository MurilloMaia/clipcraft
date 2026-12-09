//! Settings → Privacy & secrets: temporary items, sensitive text, confidential copies, secrets and
//! screen sharing.

use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::platform;
use crate::store::{self, ConfidentialAction, SensitiveAction};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight};
use crate::widgets::{self as w, Kind, checkbox};
use eframe::egui::{self, RichText};

/// "How ClipCraft spots sensitive text": three plain sentences, with the exact rules behind a
/// second "Details" disclosure for those who want them. Closed by default, at the foot of
/// Privacy.
pub(super) fn how_it_works(ui: &mut egui::Ui) {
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
                        "macOS: password managers mark what they copy as confidential; “Confidential copies” above decides what happens to it. Short-lived copies (one-time codes) are never saved.",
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

/// "Export history…": write the saved text items (`Store::history_export`) to `path`. The
/// store is locked only to build the file, not to write it.
pub(crate) fn export_history(
    store: &std::sync::Mutex<store::Store>,
    path: &std::path::Path,
) -> std::io::Result<()> {
    let bytes = store.lock_or_recover().history_export()?;
    crate::private::write(path, bytes)
}

/// Privacy & secrets → Temporary items → "When something becomes temporary, tell me" (#364):
/// off, a message in ClipCraft, or the system's notification (the default). Neither says what
/// was copied; the notice only names its kind and the time left.
fn temporary_notice(ui: &mut egui::Ui, st: &mut store::Settings) {
    use clipcraft_model::TemporaryNotice as N;
    row(ui, "When something becomes temporary, tell me", |ui| {
        let before = st.temporary_notice;
        pick(
            ui,
            &mut st.temporary_notice,
            &[
                (N::Off, "Off"),
                (N::InApp, "In ClipCraft"),
                (N::System, "System notification"),
            ],
            200.0,
        );
        // macOS asks the first time the person chooses it, never at launch.
        if st.temporary_notice == N::System && before != N::System {
            platform::ask_notice_permission();
        }
        if st.temporary_notice == N::System {
            note(
                ui,
                match platform::system_notice_support() {
                    platform::NoticeSupport::Ready => {
                        "It says only what kind of text it is and how long is left, never the text itself. A copy that a password manager marks confidential is not announced."
                    }
                    platform::NoticeSupport::NeedsInstalledApp => {
                        "This build can't send system notifications (only the installed app can), so ClipCraft's own message is used."
                    }
                    platform::NoticeSupport::Denied => {
                        "Notifications are turned off for ClipCraft in your system's settings, so ClipCraft's own message is used."
                    }
                },
            );
        } else {
            note(
                ui,
                "The icon in the menu bar or tray shows a small clock while a temporary item is waiting.",
            );
        }
    });
}

/// Privacy & secrets → Confidential copies: what password managers mark, and other devices.
pub(super) fn confidential(ui: &mut egui::Ui, st: &mut store::Settings) {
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
}

impl ShelfApp {
    /// Check pictures only (`CLIPCRAFT_OPEN_DIALOG=rules-*|ignore-*`): open a part of the list of
    /// text rules (#360). The `ignore-*` names, from when Exclusions had a list of its own, open
    /// the same list with the text a "Don't save" rule catches.
    pub(crate) fn open_rules_demo(&mut self, what: &str) {
        let (sensitive, part) = match what.split_once('-') {
            Some(("rules", part)) => (true, part),
            Some((_, part)) => (false, part),
            None => return,
        };
        self.settings.section = super::Section::Privacy;
        let state = &mut self.settings.rules;
        match part {
            "catalogue" => state.open_catalogue(),
            // #369: words typed (the first row selected), tags chosen, "Try a text".
            // The words are in the language shown: the search reads names and tags as shown.
            "search" => state.open_search(
                if crate::i18n::current_language() == crate::i18n::Language::Portuguese {
                    "fiscal brasil"
                } else {
                    "tax brazil"
                },
            ),
            "tags" => state.open_tags(&["brazil", "tax_id"]),
            "try" => state.open_try("Invoice for 529.982.247-25, call +55 11 91234-5678"),
            // A pattern that matches most ordinary texts, to show the warning.
            "form" => state.open_form("Everything", r"\d+"),
            "test" if sensitive => state.open_test("Invoice for 529.982.247-25"),
            _ => state.open_test("482913"),
        }
    }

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

    pub(super) fn privacy(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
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
        temporary_notice(ui, st);

        group(ui, "Sensitive text");
        checkbox(
            ui,
            &mut st.detect_sensitive,
            "Spot sensitive text automatically",
            None,
        );
        nested(ui, st.detect_sensitive, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            note(ui, "What happens to it:");
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Expire,
                "Make it temporary",
            );
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Ignore,
                "Don't record it",
            );
            radio_pick(
                ui,
                &mut st.sensitive_action,
                SensitiveAction::Keep,
                "Keep it, hidden",
            );
        });
        checkbox(
            ui,
            &mut st.mask_sensitive,
            "Hide their contents until I press Show",
            None,
        );
        note(
            ui,
            if st.detect_sensitive {
                "Rules set to “AI only” keep text from AI tools without touching your history."
            } else {
                "Spotting is off, but rules set to “Don't save” or “AI only” still work."
            },
        );

        anchored(ui, crate::tours::SettingKey::TextRules, |ui| {
            group(ui, "Text rules");
            note(
                ui,
                "Rules apply in this order: Don't save, then Sensitive, then AI only. A copy that matches a Don't save rule is never saved, so no other rule sees it. A rule brought over from the old “Don't save text like this” list keeps your snippets shared as before until you edit it or choose its action.",
            );
        });
        let mut list = super::sensitive_rules::SensitiveList { st };
        super::rules_list::show(ui, &mut self.settings.rules, &mut list);

        confidential(ui, st);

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

        ui.add_space(16.0);
        how_it_works(ui);
    }
}
