//! Every visible English text in the UI source has an entry in every language file (#21, #235).
//!
//! The check reads the source files and looks at the string literals passed straight to the
//! calls that put text on screen:
//! * `t("…")`, `tf("…")`, `tn(…)` and the app's own widgets that translate their text
//!   (`primary_button`, `row`, `note`, …): the literal needs an entry in each language's file (`crates/clipcraft-i18n/locales/<tag>.yml`).
//! * egui's own calls (`ui.label`, `ui.button`, `ui.checkbox`, `RichText::new`, …) and the
//!   toasts, which show the text as given: a literal with letters there never reaches the
//!   translator, so it fails unless it is on the short allow-list below.
//!
//! * `theme::per_os("mac sentence", "other sentence")`: both literals need an entry, whichever
//!   system runs the check.
//!
//! The other way round, `every_entry_is_used` fails on an entry whose English text
//! is no string literal anywhere in the code any more (a screen changed and left it behind).
//!
//! Comments and `#[cfg(test)]` items are skipped. Text built elsewhere (a `const` list, a
//! `match` that returns `&str`) is not seen, so keep visible text at the call when you can.

use crate::i18n::Language;

/// Shown the same in every language: brand names, the nouns the owner chose to keep in English
/// (#23, decided 2026-11-25), and key names.
const KEEP: &[&str] = &[
    // Brand names
    "ClipCraft",
    "Clipy",
    // Kept in English in Portuguese too (#23)
    "Secrets",
    "Secret",
    "SECRETS",
    "Snippets",
    "Snippet",
    "SNIPPETS",
    "secrets",
    "snippets",
    // Names of identifiers, the same in every language (#360)
    "CPF",
    "CNPJ",
    "IBAN",
    "PIS/PASEP/NIT",
    "CNH",
    "Renavam",
    "NIF",
    "DNI / NIE",
    "CURP",
    "RFC",
    "CUIT/CUIL",
    "RUT",
    "SIN",
    "Steuer-ID",
    // Key names
    "esc",
    "Esc",
    "Enter",
    "⌃ Control",
    "⌥ Option",
    "⇧ Shift",
    "⌘ Command",
    "Ctrl",
    "Alt",
    "Shift",
    "Win",
    "Super",
    // A language's short name, as a badge shows it ("py")
    "py",
];

/// The app's own widgets that pass their text through `t()` (called as free functions).
const TRANSLATING: &[&str] = &[
    "t",
    "tf",
    "tn",
    "primary_button",
    "ghost_button",
    "ghost_icon",
    "chip",
    "chip_icon",
    // The Slate components (apps/clipcraft/src/widgets.rs)
    "button",
    "button_icon",
    "icon_button",
    "icon_button_with",
    "ghost_icon_button",
    "text_button",
    "chip_with",
    "search_field",
    "switch",
    "checkbox",
    "radio",
    "segmented",
    "segmented_icons",
    "menu_item",
    "menu_header",
    "dialog_buttons",
    "banner",
    "card",
    "caption",
    "state_column",
    "section_label",
    "section_header",
    "heading",
    "row",
    "note",
    "label",
    "tile",
    "para",
    "number",
    "tc",
    // The macOS sentence or the other systems' one (`theme::per_os`): both need an entry,
    // whichever system the check runs on.
    "per_os",
    // Slate P6 (settings, About, welcome)
    "group",
    "pick",
    "segmented_f32",
    "radio_pick",
    "library_list",
];

/// egui calls (as methods) and the app's toasts: they show the text as given.
const RAW_METHODS: &[&str] = &[
    "label",
    "colored_label",
    "button",
    "small_button",
    "checkbox",
    "radio",
    "radio_value",
    "selectable_label",
    "selectable_value",
    "heading",
    "small",
    "monospace",
    "strong",
    "weak",
    "hyperlink_to",
    "hint_text",
    "on_hover_text",
    "on_disabled_hover_text",
    "menu_button",
    "collapsing",
    "text",
    "toast",
    "toast_info",
    "toast_error",
    "toast_kind",
];

/// The app's own functions that show their text as given (callers pass `t(…)`).
const RAW_FREE: &[&str] = &[
    "empty_state",
    "step",
    "status",
    "nav_item",
    "badge",
    "queue_error",
    "section_heading",
    "toast_text",
    "shortcut_badge",
];

/// `Type::new("…")` for these egui types shows the text as given too.
const RAW_NEW: &[&str] = &["RichText", "Label", "Button", "Checkbox", "SelectableLabel"];

const CFG_TEST: &str = "#[cfg(test)]";

fn starts_string(b: &[char], i: usize) -> bool {
    match b[i] {
        '"' => true,
        // r"…" or r#"…"#, but not the end of a name like `bar"`.
        'r' => {
            matches!(b.get(i + 1), Some('"' | '#'))
                && !(i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_'))
        }
        _ => false,
    }
}

/// Index just past the string literal (plain or raw) starting at `i`.
fn skip_string(b: &[char], mut i: usize) -> usize {
    if b[i] == 'r' {
        i += 1;
        let mut hashes = 0;
        while b.get(i) == Some(&'#') {
            hashes += 1;
            i += 1;
        }
        i += 1; // the opening quote
        while i < b.len() {
            if b[i] == '"' && (1..=hashes).all(|k| b.get(i + k) == Some(&'#')) {
                return i + 1 + hashes;
            }
            i += 1;
        }
        return i;
    }
    i += 1;
    while i < b.len() {
        match b[i] {
            '\\' => i += 2,
            '"' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

/// The source with comments, char literals and `#[cfg(test)]` items blanked out, so only code
/// and string literals are left.
pub(crate) fn code_only(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let cfg_test: Vec<char> = CFG_TEST.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if starts_string(&b, i) {
            let start = i;
            i = skip_string(&b, i);
            out.extend(&b[start..i]);
        } else if c == '\'' {
            // A char literal ('x', '\n', '"') or a lifetime ('a).
            if b.get(i + 1) == Some(&'\\') {
                i += 2;
                while i < b.len() && b[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if b.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
            out.push(' ');
        } else if b[i..].starts_with(&cfg_test) {
            // Skip the item: up to its `;`, or its whole `{ … }` block.
            while i < b.len() && b[i] != '{' && b[i] != ';' {
                i += 1;
            }
            if i < b.len() && b[i] == '{' {
                let mut depth = 0;
                while i < b.len() {
                    if starts_string(&b, i) {
                        i = skip_string(&b, i);
                        continue;
                    }
                    match b[i] {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The value of a string literal as written in the source.
fn unescape(lit: &str) -> String {
    if let Some(raw) = lit.strip_prefix('r') {
        return raw
            .trim_matches('#')
            .trim_start_matches('"')
            .trim_end_matches('"')
            .to_string();
    }
    let inner = &lit[1..lit.len() - 1];
    let mut out = String::new();
    let mut it = inner.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\n') => {
                // Line continuation: the next line's leading spaces are dropped.
                while it.peek().is_some_and(|c| c.is_whitespace()) {
                    it.next();
                }
            }
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

/// The string literals given as arguments to the call whose `(` is at `open`: directly, or as
/// items of an array or tuple argument (`para(ui, "Title", &["one", "two"])`), but not those
/// inside nested calls, macros, indexing or blocks.
fn direct_literals(b: &[char], open: usize) -> Vec<String> {
    let mut found = Vec::new();
    // For each open bracket: does a literal inside it still count as an argument?
    let mut stack: Vec<bool> = Vec::new();
    let mut i = open;
    while i < b.len() {
        if starts_string(b, i) {
            let end = skip_string(b, i);
            if stack.iter().all(|&through| through) {
                found.push(b[i..end].iter().collect::<String>());
            }
            i = end;
            continue;
        }
        match b[i] {
            '(' | '[' | '{' if i == open => stack.push(true),
            '(' | '[' => {
                // An array or a tuple, unless a name, `!` or `)` comes right before (a call,
                // a macro, indexing).
                let prev = b[..i].iter().rev().find(|c| !c.is_whitespace());
                stack.push(!prev.is_some_and(|&p| {
                    p.is_alphanumeric() || matches!(p, '_' | '!' | ')' | ']' | '>')
                }));
            }
            // A block counts only when it is just a literal: `if mac { "⌘ Command" } else { "Win" }`.
            '{' => {
                let mut j = i + 1;
                while j < b.len() && b[j].is_whitespace() {
                    j += 1;
                }
                let only_literal = j < b.len() && starts_string(b, j) && {
                    let mut k = skip_string(b, j);
                    while k < b.len() && b[k].is_whitespace() {
                        k += 1;
                    }
                    b.get(k) == Some(&'}')
                };
                stack.push(only_literal);
            }
            ')' | ']' | '}' => {
                stack.pop();
                if stack.is_empty() {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// True when the text has a word in it (placeholders like `{date}` don't count).
fn has_letters(s: &str) -> bool {
    let mut in_brace = false;
    s.chars().any(|c| {
        match c {
            '{' => in_brace = true,
            '}' => in_brace = false,
            _ => {}
        }
        !in_brace && c.is_alphabetic()
    })
}

/// The `.rs` files in `dir` and in the module folders below it (`tour_catalogue/`), but not
/// the test modules (`tests.rs`, `tests/`): the file that declares them blanks
/// them with `#[cfg(test)]`, so reading them here would check test text.
fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" && name != "testdata" {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// `rust_files(dir)`, sorted, each named by its path below `dir`, so a file in a module folder
/// reads `tour_catalogue/keeping.rs`, not a `keeping.rs` that isn't there.
pub(crate) fn sources_below(dir: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut found = Vec::new();
    rust_files(dir, &mut found);
    let mut files: Vec<_> = found
        .into_iter()
        .map(|path| {
            let name = path.strip_prefix(dir).unwrap_or(&path);
            (name.to_string_lossy().replace('\\', "/"), path)
        })
        .collect();
    files.sort();
    files
}

/// The app's own source files (`src/` and its module folders, such as `settings_ui/` and
/// `tour_catalogue/`) without the test modules, named by their path below `src/`. Every scan of
/// the app's source (this check, practice mode's guard list, the hook check, the tours' anchors
/// and events) reads this list, so a module split into a folder stays covered.
pub(crate) fn app_files() -> Vec<(String, std::path::PathBuf)> {
    sources_below(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
}

/// The source files the checks read, as (file name, code with comments and tests blanked):
/// every file but this check. The `clipcraft-i18n` crate is read too, because its
/// language names (`t("Match system")`) are interface text. The crates the app uses
/// (`crates/*/src`) are read as well: their labels are the keys the app looks up.
fn every_source() -> Vec<(String, String)> {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = app_files();
    for entry in std::fs::read_dir(app.join("../../crates")).unwrap() {
        files.extend(sources_below(&entry.unwrap().path().join("src")));
    }
    files.sort();
    files
        .into_iter()
        .filter(|(name, _)| name != "i18n_check.rs")
        .map(|(name, path)| (name, code_only(&std::fs::read_to_string(&path).unwrap())))
        .collect()
}

/// The file of a language, as written.
fn file_text(lang: Language) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/clipcraft-i18n/locales")
        .join(format!("{}.yml", lang.tag().unwrap_or_default()));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// Every entry of a language file, English text (or "context|text") to translation, as the build
/// (`rust-i18n`) read it, empty ones included.
fn entries(lang: Language) -> Vec<(String, String)> {
    crate::i18n::entries_of(lang)
}

/// The keys of the lines written as `"English": "translation"`, in file order: what a person
/// editing the file sees. A repeated key is a mistake the build would hide (the last one wins).
fn keys_as_written(lang: Language) -> Vec<String> {
    file_text(lang)
        .lines()
        .filter(|l| l.starts_with('"'))
        .filter_map(|l| {
            serde_json::Deserializer::from_str(l)
                .into_iter::<String>()
                .next()
                .and_then(Result::ok)
        })
        .collect()
}

/// The entries of a language file that are translated (not empty).
fn translated(lang: Language) -> Vec<(String, String)> {
    entries(lang)
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// (file, line, text, why) for every visible text that would stay in English in `lang`.
fn untranslated(lang: Language) -> Vec<(String, usize, String, &'static str)> {
    let have = translated(lang);
    let keys: std::collections::HashSet<&str> = have.iter().map(|(k, _)| k.as_str()).collect();
    every_source()
        .into_iter()
        .flat_map(|(name, code)| scan(&name, &code, &keys))
        .collect()
}

/// The check of one file's code (see `untranslated`).
fn scan(
    name: &str,
    code: &str,
    pt: &std::collections::HashSet<&str>,
) -> Vec<(String, usize, String, &'static str)> {
    let name = name.to_string();
    let mut bad = Vec::new();
    {
        let b: Vec<char> = code.chars().collect();
        for open in (0..b.len()).filter(|&i| b[i] == '(') {
            // The name just before the `(`, and what comes before the name.
            let mut s = open;
            while s > 0 && (b[s - 1].is_alphanumeric() || b[s - 1] == '_') {
                s -= 1;
            }
            let fname: String = b[s..open].iter().collect();
            if fname.is_empty() {
                continue;
            }
            let method = s > 0 && b[s - 1] == '.';
            let path_type = (s >= 2 && b[s - 2] == ':' && b[s - 1] == ':').then(|| {
                let mut ts = s - 2;
                while ts > 0 && (b[ts - 1].is_alphanumeric() || b[ts - 1] == '_') {
                    ts -= 1;
                }
                b[ts..s - 2].iter().collect::<String>()
            });
            let raw = (method && RAW_METHODS.contains(&fname.as_str()))
                || (!method && RAW_FREE.contains(&fname.as_str()))
                || (fname == "new" && path_type.as_deref().is_some_and(|t| RAW_NEW.contains(&t)));
            let translating = !method && TRANSLATING.contains(&fname.as_str());
            if !raw && !translating {
                continue;
            }
            let line = b[..open].iter().filter(|&&c| c == '\n').count() + 1;
            let lits = direct_literals(&b, open);
            if fname == "tc" {
                // tc("context", "text") looks up "context|text".
                let key = lits
                    .iter()
                    .map(|l| unescape(l))
                    .collect::<Vec<_>>()
                    .join("|");
                if !pt.contains(key.as_str()) {
                    bad.push((name.clone(), line, key, "no translation"));
                }
                continue;
            }
            for lit in lits {
                let text = unescape(&lit);
                if !has_letters(&text) || KEEP.contains(&text.as_str()) {
                    continue;
                }
                if raw {
                    bad.push((name.clone(), line, text, "shown without t()"));
                } else if !pt.contains(text.as_str()) {
                    bad.push((name.clone(), line, text, "no translation"));
                }
            }
        }
    }
    bad
}

#[test]
fn every_visible_text_has_an_entry_in_every_language() {
    let mut all = Vec::new();
    for lang in Language::TRANSLATED {
        let bad = untranslated(*lang);
        all.extend(
            bad.iter()
                .map(|(f, l, s, why)| format!("  {} src/{f}:{l}  {why}: {s:?}", lang.code())),
        );
    }
    assert!(
        all.is_empty(),
        "{} texts would show in English in a translated interface (add them to crates/clipcraft-i18n/locales/<tag>.yml):\n{}",
        all.len(),
        all.join("\n")
    );
}

/// Every string literal in the UI source (outside comments and tests), unescaped.
fn all_literals() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for (_, code) in every_source() {
        let b: Vec<char> = code.chars().collect();
        let mut i = 0;
        while i < b.len() {
            if starts_string(&b, i) {
                let end = skip_string(&b, i);
                out.insert(unescape(&b[i..end].iter().collect::<String>()));
                i = end;
            } else {
                i += 1;
            }
        }
    }
    out
}

/// Entries whose English text appears nowhere in the code any more: left over from a screen
/// that changed. A `tc` entry ("context|text") counts when both parts appear; a plural form
/// ("few|text", read by `tn`) counts when its text appears.
fn unused_entries(lang: Language, literals: &std::collections::HashSet<String>) -> Vec<String> {
    translated(lang)
        .into_iter()
        .map(|(en, _)| en)
        .filter(|en| {
            let used = |s: &str| literals.contains(s);
            !match en.split_once('|') {
                Some(("few", text)) => used(text),
                Some((ctx, text)) => used(ctx) && used(text),
                None => used(en),
            }
        })
        .collect()
}

#[test]
fn every_entry_is_used() {
    let literals = all_literals();
    for lang in Language::TRANSLATED {
        let unused = unused_entries(*lang, &literals);
        assert!(
            unused.is_empty(),
            "{} entries of clipcraft-i18n/locales/{}.yml are not used by any code (remove them):\n{}",
            unused.len(),
            lang.tag().unwrap_or_default(),
            unused
                .iter()
                .map(|s| format!("  {s:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

/// The texts the keymap crate holds as data (an action's name, a group's title, a warning about
/// a key) are looked up by the app, so the scan above cannot see them used: each needs an entry
/// in every language (docs/specs/shortcuts.md §8, test 4).
#[test]
fn every_keymap_text_has_an_entry_in_every_language() {
    use clipcraft_keymap::{ACTIONS, Chord, Desktop, Os, Scope, advice};
    let mut texts: Vec<&str> = ACTIONS.iter().map(|a| a.name).collect();
    texts.extend(Scope::ALL.iter().map(|s| s.title()));
    // Every warning any key can get, on any system.
    for os in Os::ALL {
        for desktop in [Desktop::Other, Desktop::Gnome, Desktop::Kde] {
            for key in clipcraft_keymap::Key::all() {
                for bits in 0..16u8 {
                    let chord = Chord::new(
                        clipcraft_keymap::Mods {
                            ctrl: bits & 1 != 0,
                            alt: bits & 2 != 0,
                            shift: bits & 4 != 0,
                            meta: bits & 8 != 0,
                        },
                        key,
                    );
                    for scopes in [
                        &[Scope::Global][..],
                        &[Scope::Window][..],
                        &[Scope::Popup][..],
                    ] {
                        texts.extend(advice(os, desktop, &chord, scopes).iter().map(|n| n.text));
                    }
                }
            }
        }
    }
    texts.sort_unstable();
    texts.dedup();
    for lang in Language::TRANSLATED {
        let have: std::collections::HashSet<String> =
            translated(*lang).into_iter().map(|(en, _)| en).collect();
        let missing: Vec<&&str> = texts
            .iter()
            .filter(|t| !have.contains(**t) && !KEEP.contains(*t))
            .collect();
        assert!(
            missing.is_empty(),
            "{}: no translation for {missing:?}",
            lang.tag().unwrap_or_default()
        );
    }
}

/// What a translator can get wrong that no screen shows until it runs: an entry left empty, one
/// English text written twice, and `{}` placeholders that do not match the English ones.
#[test]
fn language_files_are_well_formed() {
    for lang in Language::TRANSLATED {
        let code = lang.code();
        let all = entries(*lang);
        assert!(all.len() > 1000, "{code}: only {} entries", all.len());
        let written = keys_as_written(*lang);
        let unique: std::collections::HashSet<&String> = written.iter().collect();
        assert_eq!(
            written.len(),
            unique.len(),
            "{code}: an English text is translated twice (the last would win; #12 was \"Saved\")"
        );
        assert_eq!(
            written.len(),
            all.len(),
            "{code}: every entry is one line, \"English text\": \"translation\", both in double quotes"
        );
        for (key, text) in &all {
            let en = key.split_once('|').map_or(key.as_str(), |(_, t)| t);
            assert!(!text.is_empty(), "{code}: not translated: {key:?}");
            assert_eq!(
                text.matches("{}").count(),
                en.matches("{}").count(),
                "{code}: placeholders differ in {key:?} -> {text:?}"
            );
            // Same braces: nothing like "{date}" or "{0}" dropped or invented.
            let braces = |s: &str| s.matches('{').count() + s.matches('}').count();
            assert_eq!(
                braces(text),
                braces(en),
                "{code}: braces differ in {key:?} -> {text:?}"
            );
            // A context is a word in lower case ("item|Pinned").
            if let Some((ctx, _)) = key.split_once('|') {
                assert!(
                    ctx.chars().all(|c| c.is_ascii_lowercase()),
                    "{code}: odd context in {key:?}"
                );
            }
            // The plural form of a count ("few|{} files") is for the languages that have one.
            assert!(
                !key.starts_with("few|") || lang.plural().has_few(),
                "{code}: {key:?} is a plural form this language does not use"
            );
        }
    }
    let pt = translated(Language::Portuguese);
    let find = |en: &str| pt.iter().find(|(e, _)| e == en).map(|(_, p)| p.as_str());
    assert_eq!(find("Saved on"), Some("Salvo em"));
    assert_eq!(find("Saved"), Some("Salvos"));
}

/// The plural texts of every `tn(n, "one", "other")` call: the "other" literals.
fn plural_texts() -> Vec<String> {
    let mut out = Vec::new();
    for (_, code) in every_source() {
        let b: Vec<char> = code.chars().collect();
        for open in (0..b.len()).filter(|&i| b[i] == '(') {
            let mut s = open;
            while s > 0 && (b[s - 1].is_alphanumeric() || b[s - 1] == '_') {
                s -= 1;
            }
            let method = s > 0 && b[s - 1] == '.';
            if method || b[s..open].iter().collect::<String>() != "tn" {
                continue;
            }
            if let [_, other] = direct_literals(&b, open).as_slice() {
                out.push(unescape(other));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A language with a few form (Polish, Ukrainian, Russian) has the entry `"few|<plural text>"` for every count the
/// app words with `tn`, so no count falls back to the many form by mistake. The others have
/// none (`language_files_are_well_formed`).
#[test]
fn plural_forms_are_complete() {
    let texts = plural_texts();
    assert!(
        texts.len() > 30,
        "the scan found only {} counts",
        texts.len()
    );
    for lang in Language::TRANSLATED {
        if !lang.plural().has_few() {
            continue;
        }
        let have: std::collections::HashSet<String> =
            translated(*lang).into_iter().map(|(k, _)| k).collect();
        let missing: Vec<&String> = texts
            .iter()
            .filter(|t| !have.contains(&format!("few|{t}")))
            .collect();
        assert!(
            missing.is_empty(),
            "{}: no few form (add \"few|<text>\") for {missing:?}",
            lang.tag().unwrap_or_default()
        );
        // And nothing for a text no count uses.
        let known: std::collections::HashSet<&String> = texts.iter().collect();
        for key in &have {
            if let Some(text) = key.strip_prefix("few|") {
                assert!(
                    known.contains(&text.to_string()),
                    "{}: {key:?} is not the plural text of any count",
                    lang.tag().unwrap_or_default()
                );
            }
        }
    }
}

/// Keys with dots, quotes, symbols and placeholders resolve through `t()` and `tc()`: the
/// crate's nesting by "." never applies to the flat files.
#[test]
fn keys_with_dots_quotes_and_symbols_resolve() {
    use crate::i18n::{set_language, t, tc, tf};
    set_language(Language::Portuguese);
    assert_eq!(
        t("Works from any app. Click the box and press the keys you want."),
        "Funciona em qualquer app. Clique na caixa e pressione as teclas que quiser."
    );
    assert_eq!(tf("Moved “{}”", &[&"x"]), "“x” movido");
    assert_eq!(
        tf("Moved to position {} of {}", &[&2, &5]),
        "Movido para a posição 2 de 5"
    );
    assert_eq!(tc("item", "Pinned"), "Fixado");
    assert_eq!(t("Pinned"), "Fixados");
    set_language(Language::English);
    assert_eq!(t("Pinned"), "Pinned");
    assert_eq!(t("Not in any file. Really."), "Not in any file. Really.");
}

/// The template for a new translation: a language file with every translation emptied, its
/// comments (section names, notes for translators) kept.
fn template_text(from: Language) -> String {
    let mut out = String::from(
        "# ClipCraft translation template.\n\
         #\n\
         # To add a language: copy this file to locales/<tag>.yml (the tag: \"es\", \"pt-BR\"), fill\n\
         # in every translation, and follow CONTRIBUTING.md (\"Add a language\"). One line per text:\n\
         # the English text in double quotes is the key, never change it; then the translation, also\n\
         # in double quotes. Keep every {} where it belongs in the sentence: the app fills it in. A\n\
         # key written \"context|text\" is the same English word shown in two places that need\n\
         # different words (\"item|Pinned\" is the badge on one item, \"Pinned\" the filter). A key\n\
         # written \"few|{} files\" is the form of a count for 2 to 4 in a language that has a third\n\
         # plural (Polish, Ukrainian, Russian); other languages leave those out (GLOSSARY.md, \"Plural forms\").\n",
    );
    // Skip the file's own header: everything up to the first blank line.
    let text = file_text(from);
    let body = text.split_once("\n\n").map_or("", |(_, rest)| rest);
    out.push('\n');
    for line in body.lines() {
        let key = serde_json::Deserializer::from_str(line)
            .into_iter::<String>()
            .next()
            .and_then(Result::ok)
            .filter(|_| line.starts_with('"'));
        match key {
            Some(key) => {
                out.push_str(&serde_json::to_string(&key).unwrap_or_default());
                out.push_str(": \"\"\n");
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// Every language has the same entries (none is behind, none has one the others lack), and the
/// template lists them for a new translation to start from.
#[test]
fn template_lists_every_text_once() {
    // The plural forms ("few|...") belong to some languages only: `plural_forms_are_complete`.
    let langs: Vec<_> = Language::TRANSLATED
        .iter()
        .map(|l| {
            let mut entries = translated(*l);
            entries.retain(|(k, _)| !k.starts_with("few|"));
            (l.tag().unwrap_or_default(), entries)
        })
        .collect();
    let keys = |t: &[(String, String)]| -> std::collections::BTreeSet<String> {
        t.iter().map(|(k, _)| k.clone()).collect()
    };
    let first = keys(&langs[0].1);
    for (code, t) in &langs[1..] {
        let k = keys(t);
        let missing: Vec<_> = first.difference(&k).take(10).collect();
        let extra: Vec<_> = k.difference(&first).take(10).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "clipcraft-i18n/locales/{code}.yml differs from clipcraft-i18n/locales/{}.yml: missing {missing:?}, extra {extra:?}",
            langs[0].0
        );
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/clipcraft-i18n/i18n/template.yml");
    let want = template_text(Language::Portuguese);
    // (A Windows checkout may have turned the line ends into CR LF.)
    let have = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        have == want,
        "crates/clipcraft-i18n/i18n/template.yml is out of date: run `cargo test write_i18n_template -- --ignored`"
    );
}

/// Rewrites crates/clipcraft-i18n/i18n/template.yml from the Portuguese file. Run it by hand after adding or
/// changing an English text (`cargo test write_i18n_template -- --ignored`).
#[test]
#[ignore = "writes crates/clipcraft-i18n/i18n/template.yml; run by hand"]
fn write_i18n_template() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/clipcraft-i18n/i18n/template.yml");
    std::fs::write(&path, template_text(Language::Portuguese)).expect("write template.yml");
}

/// Both sentences given to `per_os` need an entry, so the one for the other systems can't be
/// forgotten while the checks run on a Mac (and the other way round).
#[test]
fn per_os_sentences_need_both_entries() {
    let pt: std::collections::HashSet<&str> = ["Mac words"].into_iter().collect();
    let code = code_only(
        r#"fn f(ui: &mut Ui) { note(ui, th::per_os("Mac words", "Other words")); let s = per_os("Mac words", "Mac words"); }"#,
    );
    let bad = scan("x.rs", &code, &pt);
    let texts: Vec<&str> = bad.iter().map(|(_, _, s, _)| s.as_str()).collect();
    assert_eq!(texts, ["Other words"]);
}

#[test]
fn the_scanner_sees_what_it_should() {
    let src = r#"
        fn f(ui: &mut Ui) {
            ui.label("Raw text");
            ui.label(t("History"));
            ui.checkbox(&mut on, "Raw box");
            ui.label(RichText::new("·"));
            let c = '"'; ui.label("after a char literal");
            ui.label(format!("{} inside a macro", 1));
            ui.label(if on { "in a ternary" } else { "Raw text" });
            ui.label({ let x = "in a block"; x });
            // ui.label("in a comment");
        }
        #[cfg(test)]
        mod tests { fn g() { ui.label("in a test"); } }
        fn h() { ui.label("after the tests"); }
    "#;
    let code = code_only(src);
    assert!(!code.contains("in a comment") && !code.contains("in a test"));
    assert!(code.contains("after a char literal") && code.contains("after the tests"));
    let b: Vec<char> = code.chars().collect();
    let label_args: Vec<String> = (0..b.len())
        .filter(|&i| b[i] == '(' && b[..i].ends_with(&['l', 'a', 'b', 'e', 'l']))
        .flat_map(|i| direct_literals(&b, i))
        .map(|l| unescape(&l))
        .collect();
    assert_eq!(
        label_args,
        [
            "Raw text",
            "after a char literal",
            "in a ternary",
            "Raw text",
            "after the tests"
        ]
    );
    assert_eq!(unescape(r#""a \"b\" c""#), "a \"b\" c");
    assert!(!has_letters("{} × {}") && has_letters("{} days") && !has_letters("{date}"));
}
