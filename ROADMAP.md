# ClipCraft roadmap

**Stage:** released and used every day on macOS; Windows and Linux are supported and tested in CI but see less daily use. **Current version:** 0.18.0 (2026-12-11). **Last updated:** 2026-12-11.

The plan lives on GitHub: [issues](https://github.com/MurilloMaia/clipcraft/issues), [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the [project board](https://github.com/users/MurilloMaia/projects/3), where each item has a Priority (P0 to P3, or Maintenance). This file is the readable summary of it. What shipped, version by version, is in [CHANGELOG.md](CHANGELOG.md). The design and usability review that started the work is [docs/archive/ux-review-2026-11.md](docs/archive/ux-review-2026-11.md); the "Slate" interface is in [docs/wireframes/](docs/wireframes/README.md) and [docs/specs/slate.md](docs/specs/slate.md).

## How work is ordered

1. **P0, P1, P2 first, in that order.** P0 is anything that deletes data or leaves a secret on screen; P1 is a broken first impression or an error that looks like success; P2 is consistency and fine accessibility. All P0 and P1 items on the board are done; the last open P2 item, #348, is in the 0.19.0 plan.
2. **P3 is the backlog:** features and reach that nobody is blocked on. They come from the Maccy and Clipy comparison of 2026-12-02 and from translation requests. Within P3, the issue's effort label (S, M, L) and the "Done when" in its body decide the order.
3. **Maintenance** is upkeep of the project itself (CI and tooling).
4. **Privacy bounds every feature.** Nothing is added that sends clipboard contents anywhere, reads history from a script without an explicit decision, or weakens how secrets and sensitive text are handled ([docs/user/privacy.md](docs/user/privacy.md)). The decision about AI tools was taken on 2026-12-07 ([docs/dev/mcp.md](docs/dev/mcp.md)): off by default, a grant for each tool and each thing it may do, and secrets never.
5. **Needs a decision** means an owner call is open before work starts (labelled `needs-decision`).

## Open work

### 0.19.0: planned

Built on `release/0.19.0`, one change at a time, in this order ([milestone](https://github.com/MurilloMaia/clipcraft/milestone/19)). The first eight come from the 0.18.0 audit ([docs/archive/ui-density-audit-2026-12.md](docs/archive/ui-density-audit-2026-12.md)).

| Order | Issue | What | Effort |
|---|---|---|---|
| 1 | [#417](https://github.com/MurilloMaia/clipcraft/issues/417) | Screenshot hooks: the pop-up at its real size, the snippet More menu, a scroll that stops at the end (so the fixes below can be checked) | S |
| 2 | [#409](https://github.com/MurilloMaia/clipcraft/issues/409) | The pop-up at Large and Larger interface size: reproduce with the real size first, fix only if it overlaps | S |
| 3 | [#410](https://github.com/MurilloMaia/clipcraft/issues/410) | The Insert picker and the `{` list stay inside a small window | S |
| 4 | [#411](https://github.com/MurilloMaia/clipcraft/issues/411) | The keyboard shortcuts strip shows its labels whole | S |
| 5 | [#412](https://github.com/MurilloMaia/clipcraft/issues/412), [#413](https://github.com/MurilloMaia/clipcraft/issues/413) | Settings: every section reachable at the default height; no repeated title at the minimum size | S + S |
| 6 | [#414](https://github.com/MurilloMaia/clipcraft/issues/414), [#415](https://github.com/MurilloMaia/clipcraft/issues/415), [#416](https://github.com/MurilloMaia/clipcraft/issues/416) | German punctuation, "Try a text" labels, the welcome dialog's empty space | S × 3 |
| 7 | [#348](https://github.com/MurilloMaia/clipcraft/issues/348) | Inside the `.app`, hand the Dock icon back to the bundle after start-up: about 5 MB less while hidden (the owner's choice from the 0.18.0 measurements) | S |

### P3: backlog

| Issue | What | Effort |
|---|---|---|
| [#303](https://github.com/MurilloMaia/clipcraft/issues/303), [#304](https://github.com/MurilloMaia/clipcraft/issues/304) | Homebrew tap and winget, updated by the release workflow (the owner creates the tap, the fork and their tokens) | S + S |
| [#305](https://github.com/MurilloMaia/clipcraft/issues/305) | Linux packages: AUR (`clipcraft-bin`), and evaluate Flathub | M |
| [#306](https://github.com/MurilloMaia/clipcraft/issues/306) | Launch plan: checklist and ready-to-post texts | S |
| [#264](https://github.com/MurilloMaia/clipcraft/issues/264) | More languages, round 2: Italian, then Dutch, Polish, Turkish, Swedish | M |
| [#265](https://github.com/MurilloMaia/clipcraft/issues/265) | Cyrillic and Greek: check font coverage, then Ukrainian and Russian | M |
| [#266](https://github.com/MurilloMaia/clipcraft/issues/266) | Japanese and Chinese (CJK): system font fallback, then the languages | L |
| [#267](https://github.com/MurilloMaia/clipcraft/issues/267) | Right-to-left languages (Arabic, Hebrew, Persian): research and prototype (needs a decision) | L |

### Maintenance and tech debt

| Issue | What | Effort |
|---|---|---|
| [#78](https://github.com/MurilloMaia/clipcraft/issues/78) | Dependency Dashboard (Renovate's own tracking issue) | |

### Help wanted

Native-speaker review of the Spanish ([#260](https://github.com/MurilloMaia/clipcraft/issues/260), started), German ([#261](https://github.com/MurilloMaia/clipcraft/issues/261)) and French ([#262](https://github.com/MurilloMaia/clipcraft/issues/262)) translations. How to review: [crates/clipcraft-i18n/i18n/README.md](crates/clipcraft-i18n/i18n/README.md#reviews). Windows and Linux reports are especially welcome (see [SUPPORT.md](SUPPORT.md)).

## Decisions already taken

- **The Windows installer stays unsigned for now** ([#56](https://github.com/MurilloMaia/clipcraft/issues/56), closed as not planned): a certificate or Azure Trusted Signing account is the only missing piece, and the README explains the SmartScreen step. Reopen it when one is chosen.
- **macOS builds are signed with the project's own certificate**, not an Apple Developer ID, so the first launch still shows a warning ([docs/release/macos-signing.md](docs/release/macos-signing.md)). Updates are signed and checked against keys built into the app.
- **Languages beyond the Latin script wait for fonts and layout** (#265 to #267); the bundled font is a Latin subset of Inter.
- **Scripts control, AI tools ask.** `clipcraft-cli` has control commands only (#233): no command prints the history or a secret. Reading is offered only to an AI tool the person paired, through `clipcraft-cli mcp`, under a grant for each thing it may do; AI tools are off by default, a secret's value never goes through MCP, and no tool presses the paste key. The 13 decisions are at the top of [docs/dev/mcp.md](docs/dev/mcp.md).
- **MCP works only while ClipCraft runs**, and only in the current MCP revision (2026-07-28). The `rmcp` SDK and `tokio` are in `clipcraft-cli` only; the app keeps no async runtime.

## Shipped

Releases ([CHANGELOG.md](CHANGELOG.md) has the full notes):

| Version | Date | What |
|---|---|---|
| 0.18.0 | 2026-12-11 | Typing `{` in a snippet suggests the placeholders; every unit test moved to `<module>/tests.rs` with a lint that keeps it so; `Store`'s internals split into modules; the hidden window's memory options measured (#348, decision pending); a visual audit of densities, interface and window sizes that opened #409 to #417 |
| 0.17.0 | 2026-12-11 | The Snippets panel laid out like History's (header and actions that stay put, More actions with Paste as… and Move to folder, a Details list), "Show as" and a Details heading in History and the pop-up too; an Insert picker that explains every placeholder (formats, offsets, ask labels) with a reference; Duplicate for snippets; submenus that open beside their menu; installers under names without the version, for links to the latest release; the updater's checks and the Snippets screen split into their own crate and modules |
| 0.16.0 | 2026-12-10 | A pop-up opened from a ClipCraft field pastes into that field; AI tools can save up to 50 snippets in one call (`snippets_create`, one question, one Undo); XML in Show as code, and unknown languages read as plain text; linked snippets filled in at their turn when pasting several or one by one; the source app's icon in History too; pictures and app icons let go while the window stays hidden; `{selection}` on Linux checked against Exclusions; installers built once on `main` and published by the tag; faster CI; fixes from the 0.16.0 review |
| 0.15.0 | 2026-12-09 | Every shortcut can be changed (Settings → Shortcuts, with clash warnings and the right keys on any keyboard layout), a `{selection}` placeholder for snippets, pasted snippets kept in the history and pasting as the snippet again, a gallery of AI apps with setup for each, a bigger text-rule catalogue with tags, search and "Try a text", a solid-clipboard menu-bar mark, and fixes from the 0.14.0 and 0.15.0 reviews |
| 0.14.0 | 2026-12-09 | AI tools: setup without folders and a guide in Settings, approve several changes at once and trust a tool for a while, delete snippets (always asking), folders kept away from AI tools, sensitive-text rules (CPF, CNPJ, IBAN, phone, your own) in one Text rules list with Don't save, Sensitive and AI only; Settings regrouped under four headings; automatic backups; a notice and a tray clock when a copy becomes temporary; tray folders as a tree; lower idle CPU |
| 0.13.1 | 2026-12-08 | Everything in 0.13.0 (tagged, never published), plus a new default menu-bar and tray icon (a monochrome ClipCraft mark on macOS, the colour ClipCraft icon on Windows and Linux), and a picker of marks (#344) |
| 0.13.0 | 2026-12-08 | (Tagged, not published; shipped as 0.13.1.) `clipcraft-cli` in every download: a command line for scripts and an MCP server for AI tools (pairing, a grant for each thing a tool may do, your yes in the app and Undo for changes, secrets never), the website in five languages, one import button that detects the format |
| 0.12.1 | 2026-12-08 | A smaller history file, text from pictures retried after an engine error, formatting kept only with its own text |
| 0.12.0 | 2026-12-08 | Text from pictures (copy it, and find pictures by their text), copied files as an item kind, keep formatting, large histories (a full-text index, size on disk, clean-up by kind), a splash screen |
| 0.11.0 | 2026-12-07 | Smart details for common text, a searchable language drop-down, no panics in shipped code |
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

ClipCraft borrows the process and structure conventions of the Craft repositories ([AGENTS.md](AGENTS.md)) and keeps its own choices where aligning would mean a rewrite: egui and eframe used directly, `jiff` instead of `chrono`, translations in this repository, its own CI workflows, a smaller workspace, and an MCP entry point (`clipcraft-cli mcp`) that is only a bridge to the running app. The list, with reasons, is under "Relation to the Craft standards" in [AGENTS.md](AGENTS.md#relation-to-the-craft-standards).
