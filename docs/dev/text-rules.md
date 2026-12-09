# Adding a ready-made text rule

The catalogue behind *Settings → Privacy & secrets → Text rules → Add a rule…* lives in
`crates/clipcraft-text/src/rules/` (no egui, no system call). A rule for one more country should
take one small PR. The design is in [the spec](../specs/sensitive-text-rules.md) (§6, decisions D1
and D10).

## The bar

An entry joins only when it **rarely matches ordinary text**. Run its pattern through
`sample::broad` (the ordinary sample texts in `sample.rs`): a test fails when an entry catches more
than a quarter of them, and the form warns a person when their own pattern matches more than half.
Say in the PR, in a line, why the format is rare in text people copy. A format with no check digits
(an email, a plate, a CEP) can join only as **broad**: see below.

## The steps

1. **The entry**, in `catalog.rs`, one `Entry` in `CATALOG`:
   - `id`: lower case with underscores, a region prefix when the name is not unique (`pt_nif`).
     It is what `settings.json` stores, so it never changes once released.
   - `tags`: exactly one place (`Global` or a country) and one to three kinds (Documents, Tax ID,
     Banking, Payments, Contact, Numbers, Broad). A test holds both. A new country is a new `Tag`
     variant (its stable id, its code in `Tag::of_country`, its place in `Tag::ALL`, its name in
     `tag_title` and the four locale files).
   - `pattern`: a regular expression that finds a **candidate**. The regex crate has no
     look-around; the check decides. Keep it narrow: separators optional only when a bare run of
     digits is a number people really write, otherwise require the written form (`12345-678`).
   - `check`: a `Check` variant (below).
   - `sensitive_by_default` (decision D1): `false` ("AI only": the copy stays in the history, no AI
     tool gets it) for identity numbers, because as "Sensitive" a number would vanish from the
     history after the timeout. `true` only for what is a secret in itself and is never wanted in a
     history (a card number, a PIX payment code, a boleto line).
   - The tag `Broad` exactly when the entry has no check (`Check::Boundaries`). A broad entry never
     starts as Sensitive. A test enforces both.
   - `example_match` and `example_miss`: two **made-up** texts. The first is found, the second looks
     like it and is not (one digit changed is the usual lookalike). Never a real person's number:
     build the first with the format's own algorithm, or use the number the authority prints as its
     documentation example. A test runs both.
2. **The check**, in `check.rs`, when the format has check digits or written rules: a `Check`
   variant (with a doc line), its function, and one line in `Check::verify`. The **boundary rule**
   is shared and runs first: no letter or digit right before or after the match. A function sees
   only the text of the match. Always refuse a run of one repeated digit when the algorithm would
   otherwise accept it (`00000000000` passes most mod-11 checks).
   If the check must also decide where the match ends (an IBAN, a PIX code), handle it before the
   final boundary test, as `iban_end` and `pix_end` do.
3. **Tests**, in `tests.rs`: add the format to the table in
   `every_check_digit_format_takes_a_valid_number_and_refuses_a_changed_or_repeated_one`: a valid
   number, the same with one digit changed, and all digits equal. A second valid number from a
   public documentation example is worth adding when there is one. Add a test of its own for any
   rule that is not "valid or not" (prefix rules, Corsica).
4. **The words**, in `apps/clipcraft/src/settings_ui/sensitive_rules.rs` (`catalog_texts`: the name
   and a description of one sentence) and the English name in `apps/clipcraft/src/rules.rs`
   (`catalog_name`: what an AI tool is told). A name that is an acronym the same in every language
   goes into `KEEP` in `apps/clipcraft/src/i18n_check.rs`. Add every new text to the four
   `crates/clipcraft-i18n/locales/*.yml`, written from the meaning (follow
   [the glossary](../../crates/clipcraft-i18n/i18n/GLOSSARY.md)), then
   `cargo test write_i18n_template -- --ignored`. A test checks that every entry has its words in
   every language.
5. **The fuzz corpus**: one file in `crates/clipcraft-text/fuzz/corpus/rules/<id>.txt`: the pattern,
   a NUL byte, and the example text. `cargo test -p clipcraft-text` runs the corpus through the
   target; run `cargo fuzz run rules` from `crates/clipcraft-text/fuzz` when a pattern is new.
6. **The documents**: a row in the table of spec §6 and a line under `[Unreleased]` in
   `CHANGELOG.md` when the entry is user-visible.

## Broad entries

An entry with no check digits is allowed only when people ask for it and it says what it is. It is
tagged `Broad`, starts as "AI only", is never offered as "Sensitive" by default, and the dialog
shows "this catches a lot of ordinary text" under its name. Put the reason in the PR.

## When the algorithm is uncertain

Implement the widely documented one, test it against a number built with that same algorithm (and
against the authority's own example when there is one), and write the uncertainty in the spec's §6
and in the PR. Do not silently guess.

## Backward compatibility

`settings.json` stores only the entry's `id`, its kind and its action. Never rename or reuse an id,
and never change what an existing id means beyond tightening a check. The test
`rule_ids_saved_by_0_14_still_load_unchanged` holds the ids of the first catalogue.
