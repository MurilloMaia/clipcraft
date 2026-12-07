//! Languages: `t("…")` and the rest live in the `clipcraft-i18n` crate (`crates/clipcraft-i18n`,
//! with the `locales/` files and the translator docs); this module re-exports them so the app
//! keeps writing `crate::i18n::t`. What stays here is the check that reads the app's own source
//! (`i18n_check.rs`) and the test that needs the app's views.

pub use clipcraft_i18n::*;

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
}
