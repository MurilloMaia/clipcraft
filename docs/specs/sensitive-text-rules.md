# Sensitive-text rules and keeping snippets away from AI tools (#360)

Status: **decided** (2026-12-08); Part A and Part B built for 0.14.0 (see "As built" at the end). **Revision 4**, after an independent review: the owner accepted every recommendation (§10).

- Revision 2 moved the rules into **Settings → Privacy & secrets**, each an object with a name, a
  description and a pattern.
- Revision 3 replaced fixed lists with a **catalogue**, so the page shows only the rules in use.
- Revision 4 puts the **folder mark first** (§3, part A), closes MCP paths that would still reveal
  a withheld value (§8), narrows the first catalogue (§6), fixes claims about the code (§2), and
  adds decisions D6–D10.

The implementation belongs to the agent working on `release/0.14.0`. Where the code and this
document differ once it is built, the code wins, and an "As built" note goes here.

All example values in this document are made up. They belong to no one.

## 1. The problem

In a real test of the MCP server (2026-12-08), `snippets_list` returned two people's taxpayer
numbers (CPF) and phone numbers, in full, in its previews. The values came from snippets the
owner saved on purpose in a folder of personal details. Any AI tool with `snippets:read` sees
them, and so does its provider. The same is true of `history:read` when such a number was copied.

ClipCraft spots three kinds of sensitive text: card numbers, passwords and keys. That list is
fixed in code (`store::detect_sensitive`) and shown in Settings as one checkbox. The person
cannot see the rules, add one, or turn on a known one such as CPF. Snippet text over MCP is
barely checked at all.

## 2. What exists today

| Layer | Where | What it does |
|---|---|---|
| Sensitive detection | `store::detect_sensitive` (`store/sensitive.rs`); Settings group "Passwords, cards, keys" (`settings_ui.rs::privacy`) | A card number (Luhn) or a password-like word **when the text is nothing else**. A secret key on its own, **and also inside a text of up to 4096 bytes**: a URL with a password, an `Authorization` header, a `.env` line, a hex secret with a key word nearby. A private-key block at any size. The copy becomes **sensitive** (`Sensitive`, a `Copy` enum in `clipcraft-model/src/clip.rs`), and `sensitive_action` applies: temporary, not recorded, or kept hidden. It is never written to disk, masked until Show, and never given to an AI tool |
| "Don't save text like this" | `Settings.ignore_patterns` (`clipcraft-model/src/settings_file.rs`), presets in `settings_ui.rs::ignore_text` | A matching copy is never saved. It runs **before** detection (`store/clips.rs`, the copy path). MCP re-checks it at read time |
| MCP read-time check, history | `ai_bridge/history.rs::shared_text`, `flagged`, `has_secret_word` | Runs the detector again when a tool reads, a window at a time, and asks every word on its own. Stricter than for saving |
| MCP, snippets | `ai_bridge.rs::offered`, `list`, `render`; `ai_bridge/files.rs::exportable` | `snippets_list`, `snippet_get` and `snippet_render` check nothing in the text. **`snippets_export` already leaves out** a snippet that is a saved secret's value or that `detect_sensitive` flags. So today `snippet_get` returns what export withholds |
| `status.never_available` | `apps/clipcraft-cli/src/mcp/tools.rs::never_available` | A fixed list of English sentences in the CLI |

## 3. The proposal

Two parts, shipped in this order:

**A. A folder kept away from AI tools** (§5). A folder can be marked "Don't share with AI
tools". It then does not exist for MCP: not its snippets and not its name. This alone would have
prevented the incident, and it covers what no pattern can find: names, birth dates, parents'
names, addresses. It ships first and does not wait for part B.

**B. Sensitive-text rules** (§4, §6, §7). In **Privacy & secrets**, the group "Passwords, cards,
keys" becomes **"Sensitive text"**: the list of rules in use. It starts with today's three
built-in checks. **"Add a rule…"** opens a short **catalogue** of ready-made rules maintained by
ClipCraft, and a form for the person's own rule (name, description, pattern). Depending on the
rule's action (D1), a copy that matches either becomes sensitive like a password, or stays in the
history normally but is never given to an AI tool. Over MCP, every enabled rule is also checked
against snippet text (§8).

## 4. The rule object

```jsonc
{
  "id": "cpf",                  // stable: a built-in or catalogue id, or "u-<n>" for the person's own
  "kind": "catalog",            // "builtin" | "catalog" | "custom"
  "enabled": true,
  "action": "ai_only",          // "sensitive" | "ai_only" (D1)
  "name": "CPF",                // custom: as typed; built-in and catalogue: shown from the id, translated
  "description": "Brazilian taxpayer number, checked by its two check digits.",
  "pattern": "…",               // catalogue (read-only) and custom; none for built-in
  "check": "cpf"                // catalogue only: code run on each match (checksum, boundaries)
}
```

| Kind | What finds it | Name and description | The person can… |
|---|---|---|---|
| **builtin**: card, password, secret key | Code: today's checks, unchanged | From the id, translated; the description is today's "Details" text | Switch it off. Not edit it or remove it |
| **catalog** | A regex, plus `check`: code run on each regex match, for checksums and for **boundaries** (§6) | From the id, translated | Add it, switch it, remove it, read its pattern. Not edit it: it improves with the app |
| **custom** | A regex the person writes | As typed | Everything |

For built-in and catalogue rules, `settings.json` stores the `id`, `kind`, `enabled` and `action`
only, so their names, patterns and checks can improve. A custom rule is stored whole.

**Custom patterns:**

- They use the `regex` crate with its size limit, which has no backtracking. **No lookaround**,
  so a custom rule cannot express "no digit right before". The form says that `\b` is the
  boundary it has, and that `\b` does not work before `+` or `(`.
- They are refused, with the reason under the field, when they do not compile, match the empty
  text, or have an empty or already used name.
- **A warning appears when a rule matches too much.** The form tries the rule on a fixed set of
  ordinary sample texts that ships with the app (prose, code, a URL, an email). If it matches
  more than half of them, it says so before saving. `\d+` or `.` with the action "sensitive"
  would otherwise make every copy temporary. This needs no pass over the history (D10).

**Matching runs once per copy, and once per text an MCP read looks at:**

- Every enabled pattern is compiled once, as `ignore_rx` does today, into a `RegexSet`. A
  catalogue `check` runs only on the regex's matches.
- When something is copied, the rules see at most the first 4096 bytes, the same limit as the
  detector.
- On an MCP read, the existing windowed pass (`flagged`) checks the rules as well. They count
  against the search's 150 ms budget. A search that runs out answers `incomplete`, as it does
  today.

## 5. Part A: a folder kept away from AI tools

- **Where.** The folder's menu in Snippets ("Don't share with AI tools"). Settings → AI tools
  lists the folders kept away, and each can be undone there.
- **Inheritance.** Sub-folders are kept away too.
- **What MCP sees: nothing.**
  - `snippets_list`, `snippet_get`, `snippet_render`, `snippets_export` and `cleanup_plan` do not
    show the folder or its snippets.
  - A folder name or id that points to it gets "not found", with the same wording as a folder
    that does not exist. That covers `folder_ids` lookups, `folder_path` in any reply, and
    empty-folder clean-up.
  - `snippet_create`, `snippet_update` (move), `snippet_from_history` and `snippets_import` aimed
    at it are refused as "not found", so a tool cannot probe the folder names.
- **Data.** `Folder.share_with_ai: false`, left out when true (`skip_serializing_if`), so an
  unchanged snippet file is written back byte for byte. That is the same approach as
  `Snippet.origin` (#316). It survives the person's own export, import and backups. The MCP
  export (`snippets_export`) leaves such folders out entirely, so the flag never matters there.
- **A name or id that leads to it is answered as if the folder were absent (owner's decision,
  2026-12-09; supersedes "refused as not found" for a create).** By id it is not found; by path a
  new folder of that name is made beside it, shared with AI tools, and nothing a tool does lands in
  a kept folder. Refusing would tell a kept folder from a missing one.
- **Seen only by the person.** A folder a tool creates carries `Folder.origin` (as `Snippet.origin`;
  written only when set, read leniently), shown as "AI" in the sidebar and the folder header until the
  person renames it. If it has the same name as a kept folder at the same level, Snippets warns the
  person once per folder, with Rename and Delete. None of this reaches the tool. The person's own
  `clipcraft-cli status` counts all snippets; only a tool's `status` leaves the kept folders out.
- **The person's own use does not change.** The folder expands, pastes and syncs as before.

## 6. Part B: the catalogue

The first catalogue (0.14.0) was five entries and two presets. #369 (0.15.0) grows it, with a region on every
entry. An entry is added only when it rarely matches ordinary text (D10), or, for the three broad
ones, with a visible note.

**Tags.** Every entry and preset carries tags (`Entry.tags`), in place of the single `region` the
issue first proposed. A tag is a place (Global or one of eleven countries: Brazil, United States,
United Kingdom, Portugal, Spain, Germany, France, Mexico, Argentina, Chile, Canada) or a kind
(Documents, Tax ID, Banking, Payments, Contact, Numbers, Broad): 19 in all. An entry has exactly
one place and one to three kinds. IBAN is Global (there is no Europe tag). Broad is a tag people can
filter by as well as the warning on the row. The dialog filters by tags: nothing is chosen on open,
so every rule shows, and an entry must have all the chosen tags. Tag ids (`brazil`, `tax_id`, …)
are stable; names are translated. `settings.json` still stores only the entry `id`. The country of
the system (country part of `AppleLocale`, `LC_ALL`/`LANG`, `GetUserDefaultLocaleName`, else the
app's language) only decides the order: the person's country first, then Global, then the rest.

| Tags | Entry (id) | `check` | Default action |
|---|---|---|---|
| Global, Banking, Payments | **Card number inside a text** (`card_in_text`) | Luhn, 13-19 digits | Sensitive |
| Global, Contact | **Phone number** (`phone`) | Length per form. A bare 10-11-digit number is not a phone | AI only |
| Global, Contact, Broad | **Email address** (`email`) | None; **broad** | AI only |
| Global, Numbers | 6-digit codes, long numbers (Don't save presets) | none | Don't save |
| Global, Banking | **IBAN** (`iban`) | Country and length, mod 97 = 1 | AI only |
| Brazil, Documents, Tax ID | **CPF** (`cpf`), **CNPJ** (`cnpj`, alphanumeric too) | Mod 11, as in 0.14.0 | AI only |
| Brazil, Documents | **PIS/PASEP/NIT** (`pis`) | Mod 11, weights 3 2 9 8 7 6 5 4 3 2 | AI only |
| Brazil, Documents | **CNH** (`cnh`) | Two check digits (the widely documented form; see below) | AI only |
| Brazil, Documents | **Voter ID** (`titulo_eleitor`) | Two check digits and the state code 01-28 | AI only |
| Brazil, Documents | **Renavam** (`renavam`) | Mod 11 of the sum times 10 | AI only |
| Brazil, Documents | **SUS card** (`cns`) | Definitive (1, 2): derived from the PIS, "000" or "001"; provisional (7-9): weighted sum mod 11 = 0 | AI only |
| Brazil, Payments | **PIX copy-and-paste code** (`pix_code`) | `000201` payload ending `6304` and a CRC16 (CCITT-FALSE) | **Sensitive** |
| Brazil, Payments | **Boleto or utility-bill line** (`boleto_line`) | 47 digits (three mod-10 fields and the mod-11 general digit) or 48 (blocks of 12, mod 10 or 11 by the third digit) | **Sensitive** |
| Brazil, Documents (plate) or Contact (CEP), Broad | **Mercosul plate** (`br_plate`), **CEP** (`br_cep`, written `12345-678`) | None; **broad** | AI only |
| Portugal, Documents, Tax ID | **NIF** (`pt_nif`) | Mod 11, allowed first digits | AI only |
| Spain, Documents, Tax ID | **DNI / NIE** (`es_dni_nie`) | Check letter (mod 23) | AI only |
| Mexico, Documents, Tax ID | **CURP** (`mx_curp`), **RFC** (`mx_rfc`) | CURP check digit; RFC check character of the homoclave (person or company) | AI only |
| Argentina, Documents, Tax ID | **CUIT/CUIL** (`ar_cuit`) | Prefix 20 23 24 27 30 33 34 and mod 11 | AI only |
| Chile, Documents, Tax ID | **RUT** (`cl_rut`, written with the hyphen) | Mod 11 with K | AI only |
| United States, Documents, Tax ID | **Social Security number** (`us_ssn`, written with hyphens or spaces) | Refuses area 000, 666, 900-999, group 00, serial 0000 | AI only |
| Canada, Documents, Tax ID | **SIN** (`ca_sin`, written with hyphens or spaces) | Luhn, first digit not 0 or 8 | AI only |
| United Kingdom, Documents | **National Insurance number** (`uk_ni`) | Prefix rules, suffix A-D | AI only |
| Germany, Documents, Tax ID | **Steuer-ID** (`de_steuer_id`) | ISO 7064 mod 11,10 and the digit-repeat rule | AI only |
| France, Documents | **NIR** (`fr_nir`) | Key = 97 - (number mod 97), Corsica 2A/2B as 19/18 | AI only |

- **Boundaries are checked in code** (`check`) on each match: no letter or digit right before or
  after it, and for phones no digit before the `+` or the `(`. The regex crate cannot express
  this, and `\b` fails before `+` and `(`.
- **Each entry carries two made-up example texts**, one it matches and one it does not. A test
  checks both, and the catalogue dialog shows them. Each check-digit format also has unit tests: a
  valid number, one digit changed, all digits equal.
- **The broad ones** (email, Mercosul plate, CEP) carry the tag Broad (exactly the entries with no
  check). The dialog says "this catches a lot of ordinary text" under their name, they start as
  AI only and are never offered as Sensitive by default. `sample::broad` keeps warning when a
  pattern matches more than half of the ordinary sample texts.
- **Where the algorithm is not certain** (it is the widely documented one, tested only against
  numbers built with it): the CNH (variants of the second digit exist), the voter ID for São Paulo
  and Minas Gerais (a rest of 0 gives 1), the boleto's utility-bill mod 11 (rest 0 or 1 gives 0).
- **Left out, with the reason recorded:**
  - the old vehicle plate `ABC-1234`: it matches issue keys and standard names;
  - a PIX random key: it is a UUID v4, so every UUID a developer copies would match;
  - RG: no check digit and a different format in every state.

How to add one: [docs/dev/text-rules.md](../dev/text-rules.md).

## 7. Part B: the Settings section

```
Sensitive text
[x] Spot sensitive text automatically
    What happens to it: (•) Make it temporary  ( ) Don't record it  ( ) Keep it, hidden

    [x] Card numbers       Built in · 13–19 digits that pass the Luhn check
    [x] Passwords          Built in · one word, 8–64 characters, 3 kinds of characters
    [x] Secret keys        Built in · key prefixes, login tokens, private-key blocks
    [x] CPF                Catalogue · not shared with AI tools            [⋯]
    [x] Order IDs          Yours · temporary · ACME-\d{6}                 [⋯]

    [+ Add a rule…]     ▸ Test a text
```

- **The page shows only the rules in use.** "Test a text" is a closed disclosure. Opened, it
  names the first enabled rule that matches a pasted text, and saves the text nowhere.
- **Each row says its action in words** ("not shared with AI tools", "temporary"), never by
  colour alone. The row's **⋯ menu** holds Edit (custom only), the action (D1) and Remove.
- **The master switch** turns off the actions "sensitive" and "don't record", as it does today.
  Rules set to **"AI only" keep working** with it off. The note under the switch says so, so
  nothing stops silently (D1).
- **The catalogue dialog** ("Add a rule…", #369) has two modes, *Browse* and *Try a text*, and one
  field that does the job of the mode. *Browse*: the search box (name, description and tag names,
  no case or accents, every word must be found), one line of tag chips (nothing chosen on open;
  an entry must have **all** the chosen tags; Clear filters), and the catalogue as a list ordered by
  the person's country, Global, then the other countries A to Z. A row has the name, its tags, what
  the rule would do in words, the description, and Add (or Added); a broad entry says "Catches a lot
  of ordinary text"; the selected row also shows its two examples. *Try a text*: the field takes a
  text and the list is "Your rules" and "In the catalogue" that find it, each with the part found.
  Nothing typed there is saved or logged; it is dropped with the dialog. Adding does not close the
  dialog. "Create your own rule…" sits at the bottom.
- **Dialog keys.** The focus stays in the field; ↓ ↑ move the selected row, Page Down and Page Up
  move five, Enter adds the selected rule (nothing on an added row). The chips are one Tab stop:
  ← → Home End move along them, Space or Enter turn one on or off.
- **Keyboard and access:**
  - Each row is a checkbox named after its rule.
  - The ⋯ button is named for its rule ("Actions for CPF"), and so are Add and Remove ("Add
    CPF", "Remove CPF").
  - Everything is reachable by Tab, the menu by Enter and the arrow keys, and Esc closes.
  - When the dialog or the menu closes, focus returns to the button that opened it.
  - Contrast follows `AGENTS.md`.
- **Strings** go in all four locales. "CPF", "CNPJ" and "IBAN" are not translated.
- **Dropped from the first release:** the live count over the history (the sample-text warning in
  §4 replaces it), search across all four languages, and "Copy as my own rule".

## 8. What an AI tool receives

**The rule for a withheld value:** a tool may learn that a snippet exists (its title, which the
person wrote), but **nothing about the withheld text**. No reply, count, error or absence of a
question may depend on that text (D7).

| Path | A rule matches the text | Folder kept away (§5) |
|---|---|---|
| History: `history_search`, `history_get`, `clipboard_copy` with `clip_id`, `queue_load`, `snippet_from_history`, `history_delete`, the recent-items resource | Withheld, and answered as if it did not exist. This is the existing contract of `shared_text`, and it covers items saved before the rule was turned on | — |
| Pinned items: the title, `history_pin` | A pinned title that matches withholds the item | — |
| `snippets_list` | Listed by title and folder. The preview is `[not shared: CPF]`. **The `query` never searches withheld text**: a query that matches only the withheld text finds nothing | Not listed |
| `snippet_get` | `content` is `[not shared: CPF]`, with `"withheld": ["CPF"]`. `placeholders` comes back empty | "not found" |
| `snippet_render` | Refused | "not found" |
| `snippet_render` with `{clipboard}` | The clipboard text is filled in only if it passes the same checks as a history item: `flagged`, ignore patterns, and every enabled rule. Today it checks only `detect_sensitive` and `shows_text` | — |
| `snippet_update` | **Always asks the person**, even when nothing would change. Today a value equal to the current text changes nothing and asks no one, which confirms a guess | "not found" |
| `snippets_import` (`dry_run` too) | `already_there` does not count a match against withheld text | Refused as "not found" |
| `cleanup_plan` | Duplicate groups never use withheld text as the key | Not shown |
| `snippets_export` | Left out, with a count, as for `exportable` today | Left out |
| Title or description of a snippet | A match there withholds the whole snippet like a history item | — |
| `status.never_available` | The app sends the enabled built-in and catalogue rule names, in English like the rest of the MCP replies, plus "N of your own rules" (never their patterns) | "N snippet folders" |

**Built-in checks on snippets (D6).** The three built-in checks, and the word-by-word
`has_secret_word`, apply to snippet text on every path above, as `exportable` already does for
export.

**Snippets are never made sensitive.** The person saved them on purpose. The rules only keep
their text away from AI tools.

## 9. Data and compatibility

`settings.json` (`Settings` in `clipcraft-model/src/settings_file.rs`):

```jsonc
"sensitive_rules": [
  { "id": "password", "kind": "builtin", "enabled": false },
  { "id": "cpf",      "kind": "catalog", "enabled": true, "action": "ai_only" },
  { "id": "u-1",      "kind": "custom",  "enabled": true, "action": "sensitive",
    "name": "Order IDs", "description": "", "pattern": "ACME-\\d{6}" }
]
```

- **Missing** (every older file): the built-in rules on, nothing else. Behaviour is exactly
  today's.
- **Built-in rules** are written only when they differ from the default.
- **A catalogue rule is in use if, and only if, its id is in the list.**
- **Lenient reading.** An unknown `id`, `kind` or `action` (from a newer version), or a wrong
  type, never fails the file and never costs the other settings. Such an entry is kept, switched
  off, shown as "Not available in this version", and written back unchanged. `SensitiveAction`
  and similar enums deserialize strictly today, so these fields need a lenient reader like the
  one used for the tray icon style.
- **A custom rule whose pattern stops compiling** is kept, switched off, and marked with the
  error. It is never dropped.
- **The label of a rule-made sensitive item.** `Sensitive` is `Copy` and passed by value, so it
  cannot carry the rule id as a `String`. Add `Sensitive::Rule(u16)`, an index into the rule list
  of this run, or keep the rule id in a side table. Sensitive items are never written to disk, so
  the history database does not change.
- **`dont_save` and `ignore_patterns` (#367).** The action `dont_save` is the third value; its
  rules run first (§13). The old list is migrated when `settings.json` is read: every entry of
  `ignore_patterns` becomes a `dont_save` rule (the two presets as the catalogue rules
  `six_digits` and `long_numbers`; any other pattern as a custom rule with no name, shown by its
  word or pattern; an empty entry did nothing and is dropped). A pattern a `dont_save` rule has
  already (on or off) is not added again, so reading the same file twice changes nothing.
  **`ignore_patterns` is still written**, derived from the enabled `dont_save` rules (presets and
  custom patterns; a catalogue rule such as CPF set to Don't save has no pattern an older build
  can use and is left out), so an older ClipCraft reading the new file keeps not saving what it
  did not save before. **Which wins on reading:** both are read and joined, never one over the
  other: a pattern an older build added to the key meanwhile comes back as a rule, and a rule the
  person switched off is not brought back by the key (the key leaves it out). The one thing this
  cannot do is remove: a pattern an older build deleted from the key, while the file still held
  its rule, returns as a rule on the next read, which errs towards protecting. Unknown actions
  from a newer version stay unread and are written back unchanged. A Don't save pattern that does
  not compile, or matches the empty text, is kept and works as it did (a compile error stops it
  working, as before; matching the empty text still blocks, as the old list did, so an old
  pattern is never silently dropped).
- **Downgrade (D9).** Version 0.13.x reads a newer `settings.json` without complaint, but writes
  it back **without** `sensitive_rules`, and the snippet files without `share_with_ai`. The
  protection then disappears without a word. The CHANGELOG line and the release notes say so.
  From #367 on, 0.13.x still does not save what the Don't save rules say (the old key, above);
  what it loses on a downgrade is the Sensitive and AI only rules and the catalogue.
- **Tests** run against a fixture of a 0.13.1 `settings.json` (the `OLD_SETTINGS` test in
  `settings_ui.rs` is one already) and a 0.13.1 snippet file.

Code layout, for the implementer: the catalogue table, the checks and the sample texts belong in
a crate with no egui, such as `clipcraft-text::identifiers`, with a fuzz target. The built-in
checks stay in `store/sensitive.rs`. Moving `detect_sensitive` is a separate move PR.

## 10. Decisions

Settled by the owner on 2026-12-08:

- **S1.** The rules live in **Privacy & secrets**.
- **S2.** Built-in checks are on. Everything else starts off, until the person adds it.
- **S3.** A rule is an object with a name, a description and a pattern (§4).
- **S4.** The page shows only the rules in use. The rest comes from a catalogue, and the person's
  own rules from a form in the same dialog (§7).

Settled by the owner on 2026-12-08, as recommended after the review:

- **D1. What a rule does.** Each rule chooses: **Sensitive** (temporary or hidden, like a
  password) or **AI only** (it stays in the history normally, but no AI tool gets it).
  - built-in rules and card-in-text: Sensitive;
  - identity entries (CPF, CNPJ, IBAN, phone): AI only, because as "sensitive" a CPF would vanish
    from the history after the timeout, which surprises;
  - custom rules: Sensitive by default.

  The master switch does not turn off AI-only rules, and says so (§7).
- **D2. Where a text is matched.**
  - **When something is copied,** a rule makes the copy sensitive only if the text is **one line
    with at most 20 characters outside the match**. Examples: `123.456.789-09`, or
    `CPF: 123.456.789-09`. A long email with a CPF in it does not become temporary. Custom rules
    follow the same limit unless they are anchored (`^…$`).
  - **When an AI tool reads,** every enabled rule matches anywhere in the text, as
    `has_secret_word` does for keys.
- **D3. History over MCP: withhold, not redact.** A history item that matches is withheld whole.
  A snippet shows a fixed marker in place of its whole text (§8). Never partial redaction.
 
- **D4 (amended by the owner, 2026-12-08; done in 0.14.0 by #367). One component in Part B, one list when #367 landed.** The owner moved #367 into 0.14.0, so the intermediate state below (two lists on one component) was never released: 0.14.0 has ONE list, "Text rules" in Privacy & secrets, with three actions in the order they apply (Don't save, Sensitive, AI only), and Exclusions keeps only Apps and "Skip one copy". How it was built is in §13. Text of the amendment as it stood:
  Part B builds the rule list and its editor as a generic component, and a shared matcher; Settings →
  Exclusions → "Don't save text like this" uses both, with its fixed action "Don't save" and its
  presets as catalogue rows. The data stays separate in 0.14.0 (`ignore_patterns` and
  `sensitive_rules`), so there is no migration. In 0.15.0 (#367) "Don't save" becomes a third rule
  action and the lists merge, with `ignore_patterns` migrated compatibly (done, see §9 and §13). Original wording of the
  0.14.0 part: "Don't save text like this" stays separate in 0.14.0. It runs before the rules, so a
  copy that its "Long numbers (10 digits or more)" preset catches is not saved, and no rule sees
  it. Settings says so next to that preset. Merging the two lists comes later.
- **D5. Folder kept away from AI tools: yes, folder only, shipped first** (§5). A per-snippet
  mark can come later if asked.
- **D6. Built-in checks apply to snippet text over MCP** (`snippets_list`, `snippet_get`,
  `snippet_render`), as they already do for export.
- **D7. No oracle.** No MCP reply, count, error or skipped question depends on withheld text:
  search, `snippet_update`, the import plan, the clean-up plan (§8). It becomes a rule in docs/dev/mcp.md, next to decision 7 (secrets).
- **D8. Turning a rule on is not retroactive on disk.** Items already in the history stay as they
  are for the person, and only MCP withholds them from that moment. The rule's form says: "Items
  you copied before are kept as they are; AI tools stop getting them now."
- **D9. Downgrade.** Stated in the CHANGELOG and the release notes (§9). There is no code to stop
  it.
- **D10. The first catalogue** was the five entries of §6 (0.14.0); #369 (0.15.0) widened it by region, with the broad ones marked, and the reasons for each left-out
  entry recorded there. The live history count is replaced by the sample-text warning (§4).
 

## 11. Tests the implementation needs

- **Folder mark:** every path in the right-hand column of §8 answers "not found" or leaves the
  folder out, including create, move and import aimed at it. A 0.13.1 snippet file round-trips
  byte for byte.
- **Catalogue:** each entry's two examples behave as stated. Invalid check digits are not found.
  Boundaries hold (a CPF inside a longer digit run is not found; one after `CPF:` or in
  parentheses is). The alphanumeric CNPJ works. A bare 11-digit number is not a phone.
- **Rules:** refused patterns; the too-broad warning; a rule that stops compiling is kept and
  switched off; unknown ids, kinds and actions survive a round trip.
- **Copy path:** the D2 limit (a lone CPF becomes sensitive, an email holding one does not); the
  action; the master switch leaves AI-only rules on.
- **No oracle (D7):** a `snippets_list` query that matches only withheld text finds nothing;
  `snippet_update` with the current value still asks; `already_there` and duplicate groups ignore
  withheld text.
- **`{clipboard}` in `snippet_render`** with an AI-only match is not filled in.
- **Two-process:** one search through `clipcraft-cli mcp`.
- **Fuzz:** the catalogue checks and custom patterns over arbitrary text.
- `--screenshot` of the Settings group and the catalogue dialog, before and after, in the PR.

## 12. Out of scope and related

- Text read from pictures (OCR): never shared today, unchanged.
- Exports and backups the person makes themselves.
- Telling the person when a copy becomes temporary: #364.

## 13. As built (Part B, #360)

The code wins where it differs from the text above. What differs, or was decided while building:

- **Where the code is.** The matcher, the catalogue with its checks (CPF, CNPJ, IBAN, Luhn card,
  phone), the pattern checks and the sample texts are `clipcraft_text::rules` (no new crate: the
  spec's own suggestion, and it needs no new fuzz crate; the `rules` fuzz target is in
  `crates/clipcraft-text/fuzz/`). The rule object and its lenient reading are
  `clipcraft_model::rules` (`Settings.sensitive_rules`). The app glue is `apps/clipcraft/src/rules.rs`
  (`RuleSet`); the one list component is `settings_ui/rules_list.rs` with two adapters
  (`sensitive_rules.rs` for Privacy & secrets, `IgnoreList` in `exclude.rs`); what an AI tool gets
  is decided in `ai_bridge/withheld.rs` (`Gate`).
- **Shared matcher.** One `Matcher` serves both lists: every pattern compiled once, a `RegexSet`
  over them, one size limit (`SIZE_LIMIT`, the regex crate's default of 10 MiB, kept so a pattern
  that compiled before still does), one 4096-byte window for a copy (`Scope::Copy`). "Don't save"
  still asks about the whole trimmed text (`Scope::Anywhere`), as it always did, so no existing
  pattern changes meaning.
- **Rule action.** `RuleAction` has `DontSave`, `Sensitive` and `AiOnly` (#367). A build from
  before #367 reads a `dont_save` rule as an entry it cannot read and writes it back unchanged.
- **Built-in switches.** A built-in rule's switch only affects a copy: an AI tool's read runs the
  three built-in checks whatever the list says, as `flagged` always did.
- **A rule whose pattern stops compiling** is kept as stored, shown with the reason and not in
  force; its `enabled` is not changed.
- **Snippet text over MCP (§8).** `Gate::snippet` answers `Open`, `Withheld(names)` or `Hidden`:
  a rule or built-in check matching the text withholds it (marker `[not shared: CPF]`, `withheld`
  in `snippet_get`, placeholders empty, `snippet_render` refused as `denied`); a rule matching the
  title or description makes the snippet not exist for a tool, as a history item that is withheld.
  A Don't save rule set in the list withholds a snippet's text and hides it by its title or
  description too, as AI only does; one migrated from the old list does neither (§14).
  Withheld and hidden snippets are not searched, not exported (they count in `withheld`), not
  grouped as duplicates, and an import compares nothing with them: the plan and the added snippets
  are the same as if they were not there (a copy of a withheld snippet is added, not skipped).
  `snippet_update` asks the person about a withheld snippet even when nothing would change, and
  "allow this tool's changes for a while" (#359) never covers that question (`Draft::always_ask`).
- **`{clipboard}` and history items** are also withheld when the text equals (or, with its
  placeholders filled in with no answers, is what a paste leaves of) a snippet in a folder kept
  away from AI tools. A paste that needed answers for `{ask:…}` cannot be matched this way.
  What a tool put there itself is never withheld for this reason, or a tool could copy a guess
  and see whether it vanished, an oracle on the kept folders (D7). That is decided by where the
  text came from, never by the text: `{clipboard}` holding a text a tool gave ClipCraft in this
  run (`clipboard_copy` with a text, `queue_load` with texts, a `history_pin` title; kept by hash
  in memory, the last 65,536) is filled in by what the text is alone (its length, the detector,
  the rules), never by what the person has (their items, their saved secrets, their kept
  snippets), since the tool already knows it; any other clipboard text is filled in only if the
  history shows it as an item and it is neither a saved secret's value nor a kept snippet's
  text; a history item a tool's copy made, and a pin title a
  tool chose, are the tool's own. A tool's copy (`clipboard_copy` with `keep: history` or
  `temporary`, `queue_load` with texts) lands only on an item an AI tool's copy made
  (found by its text among those items, whatever the history's order): never on the person's
  item, a hidden or a temporary one, kept text or not. Otherwise it makes an item of its own (a
  temporary one for `temporary`), as in a world with no kept folder and no such item. The
  person's own history item with a kept text stays withheld whatever a tool copies (adversarial
  review of 0.14.0 and its re-check).
- **Guessing a saved secret's value through writes** (adversarial review of 0.14.0 and its
  re-check). `snippet_create` and `snippet_update` refuse a text that is a saved secret's value
  before anyone is asked; `snippets_import` refuses a file holding one only after the person's
  yes, and such an import is always put to the person (`Draft::always_ask`: "allow this tool's
  changes for a while" never answers for it). Each refusal is one strike for the tool (an import
  is one, whatever it holds), counted in memory for the run; at three (`SECRET_GUESSES`) every
  snippet write and every import (not a plan) of that tool is refused with one sentence that says
  nothing of the request, until ClipCraft restarts, and the window says so once by the tool's
  name. The first strike still tells the tool its guess was right: the count stops a search,
  and the person is told.
- **`status`** carries `rules` (the catalogue rules that are on, in English) and `own_rules` (a
  number); the tool's `never_available` lists them.
- **Not done:** text read from pictures (OCR) still goes through the built-in checks only; "Test a
  text" is a closed disclosure that names the first rule (built-in checks first); a rule-made
  sensitive item shows the generic label "Sensitive text" (the rule's place in the list, not its
  name, is what `Sensitive::Rule` holds).

## 14. As built (#367: one list, three actions)

- **One list.** Settings → Privacy & secrets → **Text rules** (a group after "Sensitive text",
  which keeps the master switch, what happens to a sensitive copy and the mask). The list is
  `settings_ui/sensitive_rules.rs` over `Settings.sensitive_rules`; Exclusions
  (`settings_ui/exclude.rs`) has Apps and "Skip one copy" and one line saying where the text rules
  went. `IgnoreList` and its second `rules_list` state are gone; the tour step "Text you never
  want saved" now points at the Text rules group (`SettingKey::TextRules`).
- **The three actions, and their order.** A row's ⋯ menu offers Don't save, Sensitive and AI
  only (the form too; a new rule starts as Sensitive). The rows are shown in the order the rules
  apply (Don't save rules, then the built-in checks and Sensitive rules, then AI only, then what
  this build cannot read; each group in the file's order), and the group's note says the order.
  `rules::RuleSet` keeps the Don't save rules in a matcher of their own, asked first, about the
  whole trimmed text (`RuleSet::dont_save`; `Store::ignored_by_pattern` is that). A copy it catches
  is never saved; no other rule sees it.
- **The master switch** stops Sensitive only, as before. It does not touch Don't save (which was
  independent of it) or AI only; the note under the switch says so when it is off.
- **Don't save never shares more than AI only** (adversarial review of 0.14.0). A Don't save
  rule the person set in this list (a catalogue preset or a rule of their own) also withholds a
  snippet whose text it matches, with the marker and the rule's name like the other actions
  (`RuleSet::dont_save_snippet_names`, asked by `Gate::snippet`), and hides a snippet whose title
  or description it matches, exactly as an AI only rule does there
  (`RuleSet::dont_save_snippet_matches`; the snippet does not exist for a tool). It is asked as
  for a copy, about the whole trimmed field; `status` names such a preset in
  `rules` and counts such a rule of the person's own in `own_rules`. A rule made from the old
  `ignore_patterns` list carries `migrated: true` (`SensitiveRules::add_dont_save`, at reading a
  file and at a restore) and keeps doing only what that list did: a copy is never saved and a
  matching history item is withheld, but a snippet shared in 0.13.1 stays shared and the rule is
  not told to a tool. Editing the rule or choosing its action clears `migrated`; the action's label
  ("…and AI tools don't get a snippet with it") and the group's note say so. `Gate` asks
  `RuleSet::dont_save` first at read time for a history item, whatever the master switch says
  (D7).
- **A rule with no name.** A custom rule the migration made has an empty `name`; the list shows
  `Contains "word"` for a word (`(?i)` and the escaped word) and the pattern otherwise, and an
  edit pre-fills the name with that. To an AI tool it is "Your rule" if it ever got another
  action (its pattern is never told).
- **Tests.** `clipcraft-model` (the migration, idempotent reads, the old key derived), `rules/tests.rs`
  (every old pattern and preset blocks the same texts as 0.13 did, through the rules and through
  the old key alone; the order; the switch; the tool's read), `store.rs` (a real save and load),
  `settings_ui` (three actions, row order, Exclusions without the text group).
