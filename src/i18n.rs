//! Languages. The interface is written in English; `t("…")` swaps in the translation for the
//! current language (Portuguese for now), falling back to English for anything not translated.
//! "Match system" follows the computer's language.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    System,
    English,
    Portuguese,
}

impl Language {
    pub const CHOICES: [Language; 3] = [Language::System, Language::English, Language::Portuguese];

    /// Shown in each language's own words.
    pub fn label(self) -> &'static str {
        match self {
            Language::System => t("Match system"),
            Language::English => "English",
            Language::Portuguese => "Português (Brasil)",
        }
    }
}

const EN: u8 = 0;
const PT: u8 = 1;

static CURRENT: AtomicU8 = AtomicU8::new(EN);

/// The computer's language, as one we have (English if not).
pub fn system_language() -> Language {
    let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if loc.starts_with("pt") { Language::Portuguese } else { Language::English }
}

pub fn set_language(choice: Language) {
    let lang = match choice {
        Language::System => system_language(),
        other => other,
    };
    CURRENT.store(if lang == Language::Portuguese { PT } else { EN }, Ordering::Relaxed);
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| crate::i18n_pt::PT.iter().copied().collect())
}

/// The text in the current language (the English text itself when there's no translation).
pub fn t(s: &str) -> &str {
    if CURRENT.load(Ordering::Relaxed) == PT {
        if let Some(tr) = table().get(s) {
            return tr;
        }
    }
    s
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_falls_back() {
        set_language(Language::Portuguese);
        assert_eq!(t("History"), "Histórico");
        assert_eq!(t("Something not translated"), "Something not translated");
        assert_eq!(tf("Removes itself in {}", &[&"5s"]), "Some sozinho em 5s");
        set_language(Language::English);
        assert_eq!(t("History"), "History");
    }

    /// The table becomes a map, so a repeated English text silently keeps only the last
    /// translation (#12: "Saved" was both a date label and a folder name).
    #[test]
    fn no_english_text_is_translated_twice() {
        let mut seen = std::collections::HashSet::new();
        let dups: Vec<&str> = crate::i18n_pt::PT.iter().map(|(en, _)| *en).filter(|en| !seen.insert(*en)).collect();
        assert!(dups.is_empty(), "translated more than once: {dups:?}");
        let pt = |en: &str| crate::i18n_pt::PT.iter().find(|(e, _)| *e == en).map(|(_, p)| *p);
        assert_eq!(pt("Saved on"), Some("Salvo em"));
        assert_eq!(pt("Saved"), Some("Salvos"));
    }
}
