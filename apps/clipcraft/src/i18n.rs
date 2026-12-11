//! Languages: `t("…")` and the rest live in the `clipcraft-i18n` crate (`crates/clipcraft-i18n`,
//! with the `locales/` files and the translator docs); this module re-exports them so the app
//! keeps writing `crate::i18n::t`. What stays here is the check that reads the app's own source
//! (`i18n_check.rs`) and the test that needs the app's views.

pub use clipcraft_i18n::*;

#[cfg(test)]
#[path = "i18n_check.rs"]
pub(crate) mod coverage;

#[cfg(test)]
mod tests;
