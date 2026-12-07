# ClipCraft roadmap

**Stage:** released and used every day on macOS; Windows and Linux are supported and tested in CI but see less daily use. **Current version:** 0.10.0 (2026-12-07). **Last updated:** 2026-12-07.

The plan lives on GitHub: [issues](https://github.com/MurilloMaia/clipcraft/issues), [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the [project board](https://github.com/users/MurilloMaia/projects/3), where each item has a Priority (P0 to P3, or Maintenance). This file is the readable summary of it. What shipped, version by version, is in [CHANGELOG.md](CHANGELOG.md). The design and usability review that started the work is [docs/archive/ux-review-2026-11.md](docs/archive/ux-review-2026-11.md); the "Slate" interface is in [docs/wireframes/](docs/wireframes/README.md) and [docs/specs/slate.md](docs/specs/slate.md).

## How work is ordered

1. **P0, P1, P2 first, in that order.** P0 is anything that deletes data or leaves a secret on screen; P1 is a broken first impression or an error that looks like success; P2 is consistency and fine accessibility. All P0, P1 and P2 items on the board are done (5, 4 and 7).
2. **P3 is the backlog:** features and reach that nobody is blocked on. They come from the Maccy and Clipy comparison of 2026-12-02 and from translation requests. Within P3, the issue's effort label (S, M, L) and the "Done when" in its body decide the order.
3. **Maintenance** is upkeep of the project itself (CI and tooling).
4. **Privacy bounds every feature.** Nothing is added that sends clipboard contents anywhere, reads history from a script without an explicit decision, or weakens how secrets and sensitive text are handled ([docs/user/privacy.md](docs/user/privacy.md)).
5. **Needs a decision** means an owner call is open before work starts (labelled `needs-decision`).

## Open work

### P3: backlog

| Issue | What | Effort |
|---|---|---|
| [#220](https://github.com/MurilloMaia/clipcraft/issues/220) | Keep formatting: store rich text beside the plain text, paste with or without it | L |
| [#221](https://github.com/MurilloMaia/clipcraft/issues/221) | Copied files as an item kind | L |
| [#226](https://github.com/MurilloMaia/clipcraft/issues/226) | Smart details for common text: timestamps, numbers, emails, paths | M |
| [#227](https://github.com/MurilloMaia/clipcraft/issues/227) | Text from pictures (OCR): copy it, and find pictures by their text | L |
| [#233](https://github.com/MurilloMaia/clipcraft/issues/233) | A small command line for scripts (control only: pause, resume, skip next, show, clear; nothing that prints history) | M |
| [#234](https://github.com/MurilloMaia/clipcraft/issues/234) | Large histories: full-text index, size on disk, clean-up per kind | L |
| [#264](https://github.com/MurilloMaia/clipcraft/issues/264) | More languages, round 2: Italian, then Dutch, Polish, Turkish, Swedish | M |
| [#265](https://github.com/MurilloMaia/clipcraft/issues/265) | Cyrillic and Greek: check font coverage, then Ukrainian and Russian | M |
| [#266](https://github.com/MurilloMaia/clipcraft/issues/266) | Japanese and Chinese (CJK): system font fallback, then the languages | L |
| [#267](https://github.com/MurilloMaia/clipcraft/issues/267) | Right-to-left languages (Arabic, Hebrew, Persian): research and prototype (needs a decision) | L |

### Maintenance and not yet prioritised

| Issue | What | Effort |
|---|---|---|
| [#203](https://github.com/MurilloMaia/clipcraft/issues/203) | Fuzz workflow: build the fuzz targets on every pull request that touches `src/` (help wanted) | S |
| [#204](https://github.com/MurilloMaia/clipcraft/issues/204) | Fuzz workflow: pin the nightly toolchain to a date (good first issue) | S |
| [#278](https://github.com/MurilloMaia/clipcraft/issues/278) | Language drop-down: alphabetical order and search (grows in value with #264 to #267) | M |
| [#78](https://github.com/MurilloMaia/clipcraft/issues/78) | Dependency Dashboard (Renovate's own tracking issue) | |

### Help wanted

Native-speaker review of the Spanish ([#260](https://github.com/MurilloMaia/clipcraft/issues/260)), German ([#261](https://github.com/MurilloMaia/clipcraft/issues/261)) and French ([#262](https://github.com/MurilloMaia/clipcraft/issues/262)) translations. How to review: [crates/clipcraft-i18n/i18n/README.md](crates/clipcraft-i18n/i18n/README.md#reviews). Windows and Linux reports are especially welcome (see [SUPPORT.md](SUPPORT.md)).

## Decisions already taken

- **The Windows installer stays unsigned for now** ([#56](https://github.com/MurilloMaia/clipcraft/issues/56), closed as not planned): a certificate or Azure Trusted Signing account is the only missing piece, and the README explains the SmartScreen step. Reopen it when one is chosen.
- **macOS builds are signed with the project's own certificate**, not an Apple Developer ID, so the first launch still shows a warning ([docs/release/macos-signing.md](docs/release/macos-signing.md)). Updates are signed and checked against keys built into the app.
- **Languages beyond the Latin script wait for fonts and layout** (#265 to #267); the bundled font is a Latin subset of Inter.
- **No automation interface or MCP server yet.** #233 starts with control commands only; reading history from a script would let any local process read it, so it needs its own decision.

## Shipped

Releases ([CHANGELOG.md](CHANGELOG.md) has the full notes):

| Version | Date | What |
|---|---|---|
| 0.10.0 | 2026-12-07 | Paste one by one (a queue), folders inside snippet folders, pick several History items and paste them together, "Paste as", pins you can name and order, links and colours as items you can act on, hide ClipCraft from screen sharing, more snippet placeholders, Spanish, German and French, backup and import from other apps, snippets stored as one file per folder |
| 0.9.0 | 2026-12-04 | ⌘F (Ctrl+F) finds the search box everywhere, pick several snippets and paste them together, drag to order snippets, Coral as the default accent |
| 0.8.2 | 2026-12-02 | Fixes from an independent security review, signed updates, a stable macOS signing certificate, the new app icon |
| 0.8.0, 0.8.1 | 2026-11-29 | Public source, download and install an update from About, hardened CI, fuzzing and static analysis |
| 0.7.x | 2026-11-27 and 28 | In-app tours: 24 tours, offered when needed |
| 0.6.x | 2026-11-26 and 27 | The "Slate" redesign, then saving, data-safety and icon fixes |
| 0.4.x | 2026-11-25 | Accessibility and polish |
| 0.3.0 | 2026-11-25 | Clarity and consistency |
| 0.1.0 | 2026-11-24 | First release |

The first plan was a list of milestones named after the versions it expected: 0.1.1 Don't lose data (11 issues), 0.2 First impression (16), 0.3 Clarity and consistency (15), 0.4 Accessibility and polish (14), 0.5 Updates (3), 0.6 Slate redesign (12) and 0.7 In-app tours (13). All are closed and shipped, though the release numbers did not follow the plan exactly. The 0.10.0 milestone closed 27 issues. The original per-issue table is in the git history of `design/roadmap.md`.

## Following the Craft conventions

ClipCraft borrows the process and structure conventions of the Craft repositories ([AGENTS.md](AGENTS.md)) and keeps its own choices where aligning would mean a rewrite: egui and eframe used directly, `jiff` instead of `chrono`, translations in this repository, its own CI workflows, a smaller workspace, no MCP entry point yet. The list, with reasons, is under "Relation to the Craft standards" in [AGENTS.md](AGENTS.md#relation-to-the-craft-standards).
