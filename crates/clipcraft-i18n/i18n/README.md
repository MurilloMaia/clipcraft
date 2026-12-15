# Translations

* `../locales/<tag>.yml`: one file per language (`pt-BR`, `es`, `de`, `fr`, `it`, `nl`, `pl`, `tr`, `sv`, `uk`, `ru`). The English text
  is the key. Compiled into the program with the `rust-i18n` crate.
* `template.yml`: every key with an empty translation, to start a new language from. Refresh it
  with `cargo test write_i18n_template -- --ignored` after adding an English string; a test
  fails when it is out of date.
* `GLOSSARY.md`: the clipboard-manager words Spanish, German, French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian and Russian use, and where they
  come from.

How to add a language: [CONTRIBUTING.md](../../../CONTRIBUTING.md#add-a-language).

## Reviews

Spanish, German, French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian, Russian, Japanese and Simplified Chinese were written with the Maccy and Clipy
localizations as the reference for clipboard vocabulary. Spanish had a first review by a native
speaker (#260); German, French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian, Russian, Japanese and Simplified
Chinese have not been reviewed by one yet. Review is welcome
(one issue per language, labelled `i18n` and `help wanted`): read the screens in
`CLIPCRAFT_LANG=<code>` and send a pull request that changes the lines.

## Credits

Terminology in `GLOSSARY.md`, and the choice of single words and short stock phrases in
`../locales/es.yml`, `de.yml`, `fr.yml`, `it.yml`, `nl.yml`, `pl.yml`, `tr.yml`, `sv.yml`, `uk.yml`, `ru.yml`, `ja.yml` and `zh-Hans.yml` ("Clear history", "Paste automatically", "Launch at
login" and similar), follow the localizations of two MIT-licensed clipboard managers. No
sentence was copied; where a phrase is the same as theirs it is because it is the usual word.
The Italian and Dutch vocabulary was read from the same files for `it` and `nl` on 2026-12-13
(Maccy `it` and `nl`; Clipy `it`), and the Polish, Turkish and Swedish vocabulary from Maccy's
`pl`, `tr` and `sv` files the same day (the Swedish files are mostly empty), and the Ukrainian and
Russian vocabulary from Maccy's `uk` and `ru` files and Clipy's `uk` table, also the same day
(Clipy has no Russian). The Japanese and Simplified Chinese vocabulary was read from Maccy's
`ja` and `zh-Hans` files and Clipy's `ja` and `zh-Hans` tables on 2026-12-15. Only the words
listed in `GLOSSARY.md` were taken.

* **Maccy**, <https://github.com/p0deje/Maccy>. Copyright (c) 2025 Alex Rodionov.
  `Maccy/<lang>.lproj/Localizable.strings` and `Maccy/Settings/<lang>.lproj/*.strings`.
* **Clipy**, <https://github.com/Clipy/Clipy>. Copyright (c) 2015-2018 Clipy Project (the
  `Localizable.xcstrings` and `Settings.xcstrings` tables, German and Italian).

Both licences permit this use; their notices are reproduced here as they ask:

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software
> and associated documentation files (the "Software"), to deal in the Software without
> restriction, including without limitation the rights to use, copy, modify, merge, publish,
> distribute, sublicense, and/or sell copies of the Software [...] The above copyright notice
> and this permission notice shall be included in all copies or substantial portions of the
> Software.

## Next languages (proposal)

Maccy (44 languages in `Maccy/*.lproj`, read 2026-12-06) has: ar, be, bn, bs, ca, ckb, cs, de,
el, eo, es, fa, fi, fr, he, hi, hr, hu, id, it, ja, km, ko, lt, lv, nb, nl, pl, pt, pt-BR, ro,
ru, sl, sv, ta, th, tr, uk, uz, vi, zh-Hans, zh-Hant. Clipy (`Clipy/Resources/*.xcstrings`)
has: de, fa, it, ja, pt-BR, uk, zh-Hans.

The bundled font is a subset of Inter with Latin, Cyrillic and Greek (#265), so the next round
is languages in those scripts that Maccy covers: Italian, Dutch, Polish, Turkish and Swedish are
done (#264), Ukrainian and Russian too (#265); Greek, Bulgarian, Belarusian, Serbian, Catalan,
Czech, Hungarian and Romanian can follow if reviewers come forward. Japanese, Chinese and Korean
need fonts beyond the bundled subset; Arabic, Hebrew and Persian need right-to-left layout.
Those stay out of scope until that work is done.
