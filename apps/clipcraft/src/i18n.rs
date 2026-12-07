//! Languages. The interface is written in English; `t("…")` swaps in the translation for the
//! current language, falling back to English for anything not translated. "Match system"
//! follows the computer's language.
//!
//! Each language is one file, `locales/<tag>.yml`: the English text is the key, the translation
//! the value. The `rust-i18n` crate reads the files when the program is built and compiles them
//! in; the English text is looked up as it is (the keys have dots in them, so the crate's
//! "nesting" never applies: the files are flat), and English itself has no file. To add a
//! language: copy `i18n/template.yml` to `locales/<tag>.yml`, translate it, and add one line to
//! the list of `translated_languages!` below (CONTRIBUTING.md, "Add a language").

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// The translations of every file in `locales/`, as `rust-i18n` builds them. Kept in a module of
/// its own: the macro defines helpers (`t!` support) that this program does not use.
#[allow(
    dead_code,
    unused_imports,
    reason = "rust_i18n::i18n! defines more than the one backend this program reads"
)]
mod store {
    rust_i18n::i18n!("../../locales");

    /// The translation of `key` in the locale `tag`, if the file has one (and it is not empty,
    /// which is how a template line left blank reads). The backend is a static, so the text
    /// lives for the whole run: no copy, nothing cached per call.
    pub(super) fn lookup(tag: &str, key: &str) -> Option<&'static str> {
        use rust_i18n::Backend;
        match _RUST_I18N_BACKEND.translate(tag, key)? {
            std::borrow::Cow::Borrowed(s) if !s.is_empty() => Some(s),
            // The files are compiled in as literals, so it is always the borrowed kind.
            _ => None,
        }
    }

    /// Every entry of a locale, as the build read it (tests).
    #[cfg(test)]
    pub(super) fn all(tag: &str) -> Vec<(String, String)> {
        use rust_i18n::Backend;
        _RUST_I18N_BACKEND
            .messages_for_locale(tag)
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    }
}

/// The languages with a translation file, and the one place to list a new one (#235).
///
/// Each line: the name of the `Language` variant (also what `settings.json` stores, so never
/// rename one), the language code (`CLIPCRAFT_LANG=<code>`), the file's name in `locales/` (the
/// language tag, which can carry a region: "pt-BR"), the language in its own words (the picker
/// shows it), the system language it stands for (the first part of a locale: "es" for es-MX),
/// and whether a count of 0 takes the singular (French: "0 ligne", "1 ligne", "2 lignes";
/// English and the others use the singular for 1 only).
macro_rules! translated_languages {
    ($($variant:ident, $code:literal, $tag:literal, $native:literal, $locale:literal, $zero_is_singular:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Language {
            System,
            English,
            $($variant,)*
        }

        impl Language {
            /// The languages that have a translation file.
            pub const TRANSLATED: &'static [Language] = &[$(Language::$variant,)*];

            /// Every language the interface can be in (not "Match system"): English first.
            #[cfg(test)]
            pub const CONCRETE: &'static [Language] =
                &[Language::English, $(Language::$variant,)*];

            /// The picker's choices, in order.
            pub const CHOICES: &'static [Language] =
                &[Language::System, Language::English, $(Language::$variant,)*];

            /// Shown in each language's own words.
            pub fn label(self) -> &'static str {
                match self {
                    Language::System => t("Match system"),
                    Language::English => "English",
                    $(Language::$variant => $native,)*
                }
            }

            /// The language code: "en", "pt", "es", … ("system" for `System`).
            pub fn code(self) -> &'static str {
                match self {
                    Language::System => "system",
                    Language::English => "en",
                    $(Language::$variant => $code,)*
                }
            }

            /// The name of the language's file in `locales/` (none for English).
            pub fn tag(self) -> Option<&'static str> {
                match self {
                    Language::System | Language::English => None,
                    $(Language::$variant => Some($tag),)*
                }
            }

            /// The language a system locale ("es-MX", "de_DE.UTF-8") stands for.
            fn of_locale(locale: &str) -> Option<Language> {
                let primary = locale
                    .split(['-', '_', '.', '@'])
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                match primary.as_str() {
                    "en" => Some(Language::English),
                    $($locale => Some(Language::$variant),)*
                    _ => None,
                }
            }

            fn zero_is_singular(self) -> bool {
                match self {
                    $(Language::$variant => $zero_is_singular,)*
                    _ => false,
                }
            }
        }
    };
}

translated_languages! {
    Portuguese, "pt", "pt-BR", "Português (Brasil)", "pt", false;
    Spanish, "es", "es", "Español", "es", false;
    German, "de", "de", "Deutsch", "de", false;
    French, "fr", "fr", "Français", "fr", true;
}

impl Language {
    /// The language with this code (`CLIPCRAFT_LANG=pt`).
    pub fn from_code(code: &str) -> Option<Language> {
        Self::CHOICES.iter().copied().find(|l| l.code() == code)
    }
}

/// The language in force: 0 is English, n the (n-1)th of `Language::TRANSLATED`.
#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(0);

// Tests run in parallel threads: each keeps its own language, so a test that switches to
// Portuguese never changes the English another test expects.
#[cfg(test)]
thread_local! {
    static CURRENT: AtomicU8 = const { AtomicU8::new(0) };
}

fn current() -> u8 {
    #[cfg(not(test))]
    return CURRENT.load(Ordering::Relaxed);
    #[cfg(test)]
    return CURRENT.with(|c| c.load(Ordering::Relaxed));
}

/// The language in force (never `System`).
pub fn current_language() -> Language {
    match current() {
        0 => Language::English,
        n => Language::TRANSLATED[usize::from(n) - 1],
    }
}

/// The computer's language, as one we have (English if not).
pub fn system_language() -> Language {
    let locale = sys_locale::get_locale().unwrap_or_default();
    Language::of_locale(&locale).unwrap_or(Language::English)
}

pub fn set_language(choice: Language) {
    let lang = match choice {
        Language::System => system_language(),
        other => other,
    };
    let v = Language::TRANSLATED
        .iter()
        .position(|l| *l == lang)
        .map_or(0, |i| i as u8 + 1);
    #[cfg(not(test))]
    CURRENT.store(v, Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|c| c.store(v, Ordering::Relaxed));
}

/// The text in the current language (the English text itself when there's no translation).
pub fn t(s: &str) -> &str {
    if let Some(tag) = current_language().tag()
        && let Some(tr) = store::lookup(tag, s)
    {
        return tr;
    }
    s
}

/// Like `t`, for a word whose translation depends on where it is shown. The entry's key is
/// "context|text": the "Pinned" badge on one item is "item|Pinned" ("Fixado"), while the
/// "Pinned" filter is plain "Pinned" ("Fixados"). Falls back to `t(text)`.
pub fn tc<'a>(context: &str, text: &'a str) -> &'a str {
    if let Some(tag) = current_language().tag()
        && let Some(tr) = store::lookup(tag, &format!("{context}|{text}"))
    {
        return tr;
    }
    t(text)
}

/// Like `t`, then fills each `{}` in order with the given values.
pub fn tf(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut rest = t(template);
    for a in args {
        match rest.find("{}") {
            Some(i) => {
                out.push_str(&rest[..i]);
                out.push_str(&a.to_string());
                rest = &rest[i + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// A count with its noun: `one` when `n` is 1, `other` otherwise, each a template with `{}`
/// for the number ("{} line" / "{} lines"). The singular is for 1 only, except in French,
/// where 0 takes it too.
pub fn tn(n: usize, one: &str, other: &str) -> String {
    let singular = n == 1 || (n == 0 && current_language().zero_is_singular());
    tf(if singular { one } else { other }, &[&n])
}

/// The translation of `key` in `lang` (tests).
#[cfg(test)]
pub(crate) fn translation_in(lang: Language, key: &str) -> Option<&'static str> {
    store::lookup(lang.tag()?, key)
}

/// Every entry of a language file as the build read it (tests).
#[cfg(test)]
pub(crate) fn entries_of(lang: Language) -> Vec<(String, String)> {
    lang.tag().map(store::all).unwrap_or_default()
}

/// Whether every translated language has an entry for `key` (tests).
#[cfg(test)]
pub(crate) fn translated_in_every_language(key: &str) -> bool {
    Language::TRANSLATED
        .iter()
        .all(|l| translation_in(*l, key).is_some())
}

#[cfg(test)]
#[path = "i18n_check.rs"]
pub(crate) mod coverage;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_falls_back() {
        set_language(Language::Portuguese);
        assert_eq!(t("History"), "Histórico");
        assert_eq!(t("Something not translated"), "Something not translated");
        assert_eq!(tf("Removes itself in {}", &[&"5s"]), "Some sozinho em 5s");
        // A word that changes with where it is shown.
        assert_eq!(t("Pinned"), "Fixados");
        assert_eq!(tc("item", "Pinned"), "Fixado");
        assert_eq!(tc("item", "Not in the table"), "Not in the table");
        // Counts: the singular only for 1.
        assert_eq!(tn(1, "{} line", "{} lines"), "1 linha");
        assert_eq!(tn(0, "{} line", "{} lines"), "0 linhas");
        assert_eq!(tn(9, "{} line", "{} lines"), "9 linhas");
        assert_eq!(
            crate::views::text_size("one two\nthree", true),
            "13 caracteres · 3 palavras · 2 linhas"
        );
        assert_eq!(
            crate::views::text_size("a", true),
            "1 caractere · 1 palavra · 1 linha"
        );
        set_language(Language::English);
        assert_eq!(t("History"), "History");
        assert_eq!(tc("item", "Pinned"), "Pinned");
        assert_eq!(
            crate::views::text_size("a", true),
            "1 character · 1 word · 1 line"
        );
        assert_eq!(
            crate::views::text_size("196 x", false),
            "5 characters · 2 words"
        );
    }

    /// French counts 0 as singular ("0 ligne"); the others, like English, do not.
    #[test]
    fn counts_follow_each_languages_plural_rule() {
        set_language(Language::French);
        assert_eq!(tn(0, "{} line", "{} lines"), "0 ligne");
        assert_eq!(tn(1, "{} line", "{} lines"), "1 ligne");
        assert_eq!(tn(2, "{} line", "{} lines"), "2 lignes");
        for lang in [Language::English, Language::Spanish, Language::German] {
            set_language(lang);
            let zero = tn(0, "{} line", "{} lines");
            assert!(zero.starts_with("0 ") && zero != tn(1, "{} line", "{} lines"));
        }
        set_language(Language::English);
    }

    /// The settings file stores the variant's name: files written before the other languages
    /// existed must keep loading.
    #[test]
    fn language_names_in_settings_files_still_load() {
        for (name, lang) in [
            ("System", Language::System),
            ("English", Language::English),
            ("Portuguese", Language::Portuguese),
            ("Spanish", Language::Spanish),
            ("German", Language::German),
            ("French", Language::French),
        ] {
            let json = format!("\"{name}\"");
            assert_eq!(serde_json::from_str::<Language>(&json).unwrap(), lang);
            assert_eq!(serde_json::to_string(&lang).unwrap(), json);
        }
    }

    /// "Match system": the first part of the locale decides, whatever the region or encoding.
    #[test]
    fn system_locales_map_to_languages() {
        for (locale, want) in [
            ("pt-BR", Some(Language::Portuguese)),
            ("pt_PT", Some(Language::Portuguese)),
            ("es-MX", Some(Language::Spanish)),
            ("es", Some(Language::Spanish)),
            ("de-AT", Some(Language::German)),
            ("de_DE.UTF-8", Some(Language::German)),
            ("fr-CA", Some(Language::French)),
            ("FR_fr", Some(Language::French)),
            ("en-GB", Some(Language::English)),
            // Not a prefix match: Filipino is not Finnish, nor "est" Spanish.
            ("fil-PH", None),
            ("est", None),
            ("ja-JP", None),
            ("", None),
        ] {
            assert_eq!(Language::of_locale(locale), want, "{locale}");
        }
    }

    /// The picker shows each language in its own words, and every code is unique.
    #[test]
    fn languages_have_their_own_names_and_codes() {
        assert_eq!(Language::Spanish.label(), "Español");
        assert_eq!(Language::German.label(), "Deutsch");
        assert_eq!(Language::French.label(), "Français");
        let mut codes: Vec<&str> = Language::CHOICES.iter().map(|l| l.code()).collect();
        let n = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), n);
        assert_eq!(Language::from_code("de"), Some(Language::German));
        assert_eq!(Language::from_code("xx"), None);
    }
}
