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
warning. The `smart` and `rules` fuzz targets are in [`fuzz/`](fuzz).

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time.
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
