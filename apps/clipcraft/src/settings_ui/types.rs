//! Settings → Content types, with the "Search" choice that sits beside it.

use super::controls::*;
use crate::i18n::{t, tf};
use crate::store;
use crate::widgets::{self as w, StatusKind, checkbox};
use eframe::egui;

/// Settings → Content types.
pub(super) fn types(ui: &mut egui::Ui, st: &mut store::Settings, ocr: Option<&crate::ocr::State>) {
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

    // Screenshots saved as files (#427): only where the system's folder is watched (macOS).
    if crate::screen_capture::SUPPORTED {
        group(ui, "Screenshot files");
        checkbox(
            ui,
            &mut st.watch_screenshots,
            "Add screenshots saved as files",
            None,
        );
        // The store edition is told the folder (#475): it cannot ask the system for it.
        #[cfg(feature = "app-store")]
        if st.watch_screenshots {
            screenshot_folder(ui, st);
        }
        #[cfg(feature = "app-store")]
        note(
            ui,
            "Off by default. When on, ClipCraft looks only at the folder you choose, and adds each new screenshot saved there from then on as a picture, like a copied one. Older files are never read, nothing else in the folder is looked at, and nothing is sent anywhere. Needs “Pictures and screenshots” above.",
        );
        #[cfg(not(feature = "app-store"))]
        note(
            ui,
            "Off by default. When on, ClipCraft looks only at the folder where your system saves screenshots, and adds each new screenshot taken from then on as a picture, like a copied one. Older files are never read, nothing else in the folder is looked at, and nothing is sent anywhere. Needs “Pictures and screenshots” above. macOS may ask whether ClipCraft can open that folder.",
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
    row(ui, "Indent with", |ui| {
        let labels: Vec<(usize, String)> = with_current(&[2usize, 4, 8], st.code_indent)
            .into_iter()
            .map(|n| (n, tf("{} spaces", &[&n])))
            .collect();
        let opts: Vec<(usize, &str)> = labels.iter().map(|(n, s)| (*n, s.as_str())).collect();
        pick(ui, &mut st.code_indent, &opts, 120.0);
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
    group(ui, "Dates, numbers and addresses");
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
/// The store edition's screenshot folder (#475): where it is, and the button that picks it.
#[cfg(feature = "app-store")]
fn screenshot_folder(ui: &mut egui::Ui, st: &mut store::Settings) {
    if st.screenshot_folder.is_empty() {
        w::status(
            ui,
            StatusKind::Warning,
            t("Choose the folder where your screenshots are saved."),
        );
    } else {
        note(ui, &st.screenshot_folder);
        // Picked in the other edition (#512): this one can't open it yet.
        if !crate::chosen_folders::reachable(&st.screenshot_folder, &st.screenshot_folder_bookmark)
        {
            w::status(
                ui,
                StatusKind::Warning,
                t(
                    "This folder was chosen in the website edition, and this edition can open it only once you choose it here. Until then, screenshots saved there are not added.",
                ),
            );
        }
    }
    if w::button_icon(
        ui,
        w::Kind::Secondary,
        Some(crate::icons::Icon::Folder),
        "Choose folder…",
    )
    .clicked()
        && !crate::snippets_ui::no_file_dialog_in_tests()
        && let Some(folder) = rfd::FileDialog::new().pick_folder()
    {
        crate::chosen_folders::choose(
            &mut st.screenshot_folder,
            &mut st.screenshot_folder_bookmark,
            &folder,
        );
    }
}

pub(super) fn search_mode(ui: &mut egui::Ui, st: &mut store::Settings) {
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
