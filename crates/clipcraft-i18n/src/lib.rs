//! Languages. The interface is written in English; `t("…")` swaps in the translation for the
//! current language, falling back to English for anything not translated. "Match system"
//! follows the computer's language.
//!
//! Each language is one file, `locales/<tag>.yml`: the English text is the key, the translation
//! the value. The `rust-i18n` crate reads the files when the program is built and compiles them
//! in; the English text is looked up as it is (the keys have dots in them, so the crate's
//! "nesting" never applies: the files are flat), and English itself has no file. To add a
//! language: copy `i18n/template.yml` to `locales/<tag>.yml` (both in this crate's folder,
//! `crates/clipcraft-i18n/`), translate it, and add one line to the list of
//! `translated_languages!` below (CONTRIBUTING.md, "Add a language").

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
    rust_i18n::i18n!("locales");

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
/// shows it), its English name (the picker's search finds a language by it: "German"), the
/// system language it stands for (the first part of a locale: "es" for es-MX),
/// and whether a count of 0 takes the singular (French: "0 ligne", "1 ligne", "2 lignes";
/// English and the others use the singular for 1 only).
macro_rules! translated_languages {
    ($($variant:ident, $code:literal, $tag:literal, $native:literal, $english:literal, $locale:literal, $zero_is_singular:literal;)*) => {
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
            /// The tests loop over it.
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

            /// The language in English ("German"; "Match system" for `System`), which the
            /// picker's search also matches.
            pub fn english_name(self) -> &'static str {
                match self {
                    Language::System => "Match system",
                    Language::English => "English",
                    $(Language::$variant => $english,)*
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
    Portuguese, "pt", "pt-BR", "Português (Brasil)", "Portuguese (Brazil)", "pt", false;
    Spanish, "es", "es", "Español", "Spanish", "es", false;
    German, "de", "de", "Deutsch", "German", "de", false;
    French, "fr", "fr", "Français", "French", "fr", true;
}

impl Language {
    /// The language with this code (`CLIPCRAFT_LANG=pt`).
    pub fn from_code(code: &str) -> Option<Language> {
        Self::CHOICES.iter().copied().find(|l| l.code() == code)
    }
}

/// Letters with marks and their plain forms, for `fold`: the Latin letters of the languages
/// ClipCraft is translated into and the ones near them. Lower case (`fold` lowers first).
const PLAIN_LETTERS: &[(&str, &str)] = &[
    ("àáâãäåāăąǎ", "a"),
    ("æǽ", "ae"),
    ("çćĉċč", "c"),
    ("ďđð", "d"),
    ("èéêëēĕėęěǝ", "e"),
    ("ĝğġģ", "g"),
    ("ĥħ", "h"),
    ("ìíîïĩīĭįıǐ", "i"),
    ("ĵ", "j"),
    ("ķ", "k"),
    ("ĺļľŀł", "l"),
    ("ñńņňŉ", "n"),
    ("òóôõöøōŏőǒ", "o"),
    ("œ", "oe"),
    ("ŕŗř", "r"),
    ("śŝşšș", "s"),
    ("ß", "ss"),
    ("ţťŧț", "t"),
    ("þ", "th"),
    ("ùúûüũūŭůűųǔ", "u"),
    ("ŵ", "w"),
    ("ýÿŷ", "y"),
    ("źżž", "z"),
];

/// `text` for comparing and searching: lower case, with the marks on Latin letters taken off
/// ("Português" is "portugues", "Ñandú" is "nandu"), so "portugues" finds it and "Éire" sorts
/// with the Es. Combining marks (U+0300 to U+036F) are dropped; any other character stays.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        if matches!(u32::from(c), 0x300..=0x36f) {
            continue;
        }
        match PLAIN_LETTERS.iter().find(|(from, _)| from.contains(c)) {
            Some((_, plain)) => out.push_str(plain),
            None => out.push(c),
        }
    }
    out
}

impl Language {
    /// The picker's list: "Match system" first, then every language by its own name, compared
    /// without case or accents ("Deutsch", "English", "Español", "Français", "Português
    /// (Brasil)"). Worked out from the list in `translated_languages!`, so a new language lands
    /// in its place.
    pub fn picker_order() -> Vec<Language> {
        let mut rest = Self::CONCRETE.to_vec();
        rest.sort_by_cached_key(|l| (fold(l.label()), l.label()));
        let mut all = vec![Language::System];
        all.extend(rest);
        all
    }

    /// The languages of `picker_order` that match what was typed in the picker's search, in the
    /// same order: the name in its own words, the English name, the language code or the file's
    /// tag ("deutsch", "german", "de", "pt-br"), without case or accents; the typed text may
    /// be anywhere in a name or at the start of a code. Blank text matches all of them.
    pub fn picker_matches(query: &str) -> Vec<Language> {
        let q = fold(query.trim());
        Self::picker_order()
            .into_iter()
            .filter(|l| {
                q.is_empty()
                    || fold(l.label()).contains(&q)
                    || fold(l.english_name()).contains(&q)
                    || fold(l.code()).starts_with(&q)
                    || l.tag().is_some_and(|t| fold(t).starts_with(&q))
            })
            .collect()
    }
}

/// The language in force: 0 is English, n the (n-1)th of `Language::TRANSLATED`.
#[cfg(not(any(test, feature = "per-thread-language")))]
static CURRENT: AtomicU8 = AtomicU8::new(0);

// Tests run in parallel threads: each keeps its own language, so a test that switches to
// Portuguese never changes the English another test expects. (The app's tests get this through
// the `per-thread-language` feature; a release build never has it.)
#[cfg(any(test, feature = "per-thread-language"))]
thread_local! {
    static CURRENT: AtomicU8 = const { AtomicU8::new(0) };
}

fn current() -> u8 {
    #[cfg(not(any(test, feature = "per-thread-language")))]
    return CURRENT.load(Ordering::Relaxed);
    #[cfg(any(test, feature = "per-thread-language"))]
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

/// The country part of a system locale, upper case: "BR" for "pt-BR" and "pt_BR.UTF-8", "US" for
/// "en-US", none for "pt" or "C". A script subtag ("zh-Hant-TW") is skipped.
pub fn country_of_locale(locale: &str) -> Option<String> {
    locale
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .split(['-', '_'])
        .skip(1)
        .find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// The computer's country (from `AppleLocale`, `LC_ALL`/`LANG` or `GetUserDefaultLocaleName`,
/// whichever the system has), read once.
pub fn system_country() -> Option<String> {
    static COUNTRY: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    COUNTRY
        .get_or_init(|| sys_locale::get_locale().and_then(|l| country_of_locale(&l)))
        .clone()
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
    #[cfg(not(any(test, feature = "per-thread-language")))]
    CURRENT.store(v, Ordering::Relaxed);
    #[cfg(any(test, feature = "per-thread-language"))]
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

/// The translation of `key` in `lang` (the app's tests read it too).
pub fn translation_in(lang: Language, key: &str) -> Option<&'static str> {
    store::lookup(lang.tag()?, key)
}

/// Every entry of a language file as the build read it (the app's tests read it too).
pub fn entries_of(lang: Language) -> Vec<(String, String)> {
    lang.tag().map(store::all).unwrap_or_default()
}

/// Whether every translated language has an entry for `key` (the app's tests read it too).
pub fn translated_in_every_language(key: &str) -> bool {
    Language::TRANSLATED
        .iter()
        .all(|l| translation_in(*l, key).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_locale_names_its_country() {
        assert_eq!(country_of_locale("pt-BR").as_deref(), Some("BR"));
        assert_eq!(country_of_locale("pt_BR.UTF-8").as_deref(), Some("BR"));
        assert_eq!(country_of_locale("en-US").as_deref(), Some("US"));
        assert_eq!(country_of_locale("de_DE@euro").as_deref(), Some("DE"));
        assert_eq!(country_of_locale("zh-Hant-TW").as_deref(), Some("TW"));
        assert_eq!(country_of_locale("pt"), None);
        assert_eq!(country_of_locale("C"), None);
        assert_eq!(country_of_locale(""), None);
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

    /// #278: the English names are there for the search, and are not the native ones.
    #[test]
    fn every_language_has_an_english_name() {
        for l in Language::CONCRETE {
            assert!(!l.english_name().is_empty(), "{l:?}");
        }
        assert_eq!(Language::German.english_name(), "German");
        assert_eq!(Language::Portuguese.english_name(), "Portuguese (Brazil)");
    }

    #[test]
    fn folding_drops_case_and_accents() {
        assert_eq!(fold("Português (Brasil)"), "portugues (brasil)");
        assert_eq!(fold("ÉCOLE"), "ecole");
        assert_eq!(fold("Ñandú"), "nandu");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("Łódź"), "lodz");
        // A letter and its mark apart (the decomposed spelling) fold the same as one piece.
        assert_eq!(fold("e\u{301}"), fold("é"));
        // Other scripts stay as they are.
        assert_eq!(fold("日本語"), "日本語");
    }

    #[test]
    fn the_picker_lists_languages_alphabetically_after_match_system() {
        set_language(Language::English);
        let order = Language::picker_order();
        assert_eq!(order[0], Language::System);
        let names: Vec<&str> = order[1..].iter().map(|l| l.label()).collect();
        assert_eq!(
            names,
            [
                "Deutsch",
                "English",
                "Español",
                "Français",
                "Português (Brasil)"
            ]
        );
        // Every language is there once, and the order does not depend on the interface language.
        assert_eq!(order.len(), Language::CHOICES.len());
        set_language(Language::German);
        assert_eq!(Language::picker_order(), order);
        set_language(Language::English);
    }

    /// The order is a rule, not a list: accents and case do not move a name.
    #[test]
    fn the_picker_order_ignores_case_and_accents() {
        let mut names = ["Éire", "eesti", "Zulu", "Ábaco", "abc", "Ñandú"];
        names.sort_by_cached_key(|n| (fold(n), (*n).to_string()));
        assert_eq!(names, ["Ábaco", "abc", "eesti", "Éire", "Ñandú", "Zulu"]);
    }

    #[test]
    fn the_picker_search_finds_a_language_by_any_of_its_names_and_its_code() {
        set_language(Language::English);
        for q in [
            "ger",
            "german",
            "deutsch",
            "de",
            "DEUT",
            "  German ",
            "Déutsch",
        ] {
            assert_eq!(Language::picker_matches(q), [Language::German], "{q:?}");
        }
        for q in [
            "portugues",
            "Português",
            "portuguese",
            "pt",
            "pt-br",
            "brasil",
            "brazil",
        ] {
            assert_eq!(Language::picker_matches(q), [Language::Portuguese], "{q:?}");
        }
        assert_eq!(Language::picker_matches("espanol"), [Language::Spanish]);
        assert_eq!(Language::picker_matches("spanish"), [Language::Spanish]);
        assert_eq!(Language::picker_matches("fr"), [Language::French]);
        assert_eq!(Language::picker_matches("Francais"), [Language::French]);
        assert_eq!(Language::picker_matches("sys"), [Language::System]);
        // Matches keep the list's order; blank text matches everything.
        assert_eq!(
            Language::picker_matches("an"),
            [Language::German, Language::Spanish, Language::French]
        );
        assert_eq!(Language::picker_matches(""), Language::picker_order());
        assert_eq!(Language::picker_matches("   "), Language::picker_order());
        assert!(Language::picker_matches("klingon").is_empty());
    }
}
