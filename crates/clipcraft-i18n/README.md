# clipcraft-i18n

ClipCraft's translations: `t`, `tc`, `tf` and `tn`, the `Language` list, and the files they read.

- [`locales/`](locales): one `<tag>.yml` per language (`pt-BR`, `es`, `de`, `fr`), the English
  text as the key, compiled in with `rust-i18n`.
- [`i18n/`](i18n/README.md): the template for a new language, the
  [glossary](i18n/GLOSSARY.md), how to review a translation, and the credits.
- [`src/lib.rs`](src/lib.rs): the one place in the code that lists the languages
  (`translated_languages!`).

Translators start at [CONTRIBUTING.md → Add a language](../../CONTRIBUTING.md#add-a-language).

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
and the other crates use and can change at any time.
[ARCHITECTURE.md](../../ARCHITECTURE.md#languages-i18n) says how it is wired in.
