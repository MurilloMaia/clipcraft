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

#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(EN);

// Tests run in parallel threads: each keeps its own language, so a test that switches to
// Portuguese never changes the English another test expects.
#[cfg(test)]
thread_local! {
    static CURRENT: AtomicU8 = const { AtomicU8::new(EN) };
}

fn current() -> u8 {
    #[cfg(not(test))]
    return CURRENT.load(Ordering::Relaxed);
    #[cfg(test)]
    return CURRENT.with(|c| c.load(Ordering::Relaxed));
}

/// The computer's language, as one we have (English if not).
pub fn system_language() -> Language {
    let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if loc.starts_with("pt") {
        Language::Portuguese
    } else {
        Language::English
    }
}

pub fn set_language(choice: Language) {
    let lang = match choice {
        Language::System => system_language(),
        other => other,
    };
    let v = if lang == Language::Portuguese { PT } else { EN };
    #[cfg(not(test))]
    CURRENT.store(v, Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|c| c.store(v, Ordering::Relaxed));
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| crate::i18n_pt::PT.iter().copied().collect())
}

/// The text in the current language (the English text itself when there's no translation).
pub fn t(s: &str) -> &str {
    if current() == PT {
        if let Some(tr) = table().get(s) {
            return tr;
        }
    }
    s
}

/// Like `t`, for a word whose translation depends on where it is shown. The table entry is
/// "context|text": the "Pinned" badge on one item is "item|Pinned" ("Fixado"), while the
/// "Pinned" filter is plain "Pinned" ("Fixados"). Falls back to `t(text)`.
pub fn tc<'a>(context: &str, text: &'a str) -> &'a str {
    if current() == PT {
        if let Some(tr) = table().get(format!("{context}|{text}").as_str()) {
            return tr;
        }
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
/// for the number ("{} line" / "{} lines"). Both languages use the singular only for 1.
pub fn tn(n: usize, one: &str, other: &str) -> String {
    tf(if n == 1 { one } else { other }, &[&n])
}

#[cfg(test)]
#[path = "i18n_check.rs"]
mod coverage;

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

    /// The table becomes a map, so a repeated English text silently keeps only the last
    /// translation (#12: "Saved" was both a date label and a folder name).
    #[test]
    fn no_english_text_is_translated_twice() {
        let mut seen = std::collections::HashSet::new();
        let dups: Vec<&str> = crate::i18n_pt::PT
            .iter()
            .map(|(en, _)| *en)
            .filter(|en| !seen.insert(*en))
            .collect();
        assert!(dups.is_empty(), "translated more than once: {dups:?}");
        let pt = |en: &str| {
            crate::i18n_pt::PT
                .iter()
                .find(|(e, _)| *e == en)
                .map(|(_, p)| *p)
        };
        assert_eq!(pt("Saved on"), Some("Salvo em"));
        assert_eq!(pt("Saved"), Some("Salvos"));
    }
}
