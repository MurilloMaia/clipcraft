# clipcraft-text

Plain text work that needs no window: links ([`src/link.rs`](src/link.rs): recognise a web
address, remove tracking parameters, write a Markdown link) and the "Paste as" text transforms
([`src/transform.rs`](src/transform.rs)), and the recognisers behind the smart details of common
text ([`src/smart/`](src/smart): a date and time, a number, an email address, a file path, and
JSON minify; each reads a whole text or says nothing, and `jiff` does the calendar work). Nothing
here draws, reads the clipboard, looks at the file system or reaches the network: a path is only
split into parts. The matcher and catalogue behind the text rules (#360: sensitive-text rules and "Don't save text
like this") are in [`src/rules/`](src/rules): one `RegexSet` of patterns, the catalogue (CPF, CNPJ, IBAN, card
number, phone) with its checksum and boundary checks, and the sample texts for the "matches too much"
warning. The converters (Base64, URL escapes, SHA-256, #426), search and replace (#425) and the counts of
a text (#426) are in [`src/transform/`](src/transform) and [`src/counts.rs`](src/counts.rs). The `smart` and `rules` fuzz targets are in
[`fuzz/`](fuzz); `fuzz_api::transform` runs the converters and search and replace on its seed corpus in the unit tests
(it has no fuzz target yet: that needs a line in `.github/workflows/fuzz.yml`, a workflow change of its own).

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time.
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
