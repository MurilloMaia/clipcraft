# ClipCraft roadmap

**Stage:** released and used every day on macOS; Windows and Linux are supported and tested in CI but see less daily use. **Current version:** 0.25.0 (2026-12-29). **Last updated:** 2026-12-30 (backlog put in order; #512 first).

The plan lives on GitHub: [issues](https://github.com/MurilloMaia/clipcraft/issues), [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the [project board](https://github.com/users/MurilloMaia/projects/3), where each item has a Priority (P0 to P3, or Maintenance). This file is the readable summary of it. What shipped, version by version, is in [CHANGELOG.md](CHANGELOG.md). The design and usability review that started the work is [docs/archive/ux-review-2026-11.md](docs/archive/ux-review-2026-11.md); the "Slate" interface is in [docs/wireframes/](docs/wireframes/README.md) and [docs/specs/slate.md](docs/specs/slate.md).

## How work is ordered

1. **P0, P1, P2 first, in that order.** P0 is anything that deletes data or leaves a secret on screen; P1 is a broken first impression or an error that looks like success; P2 is consistency and fine accessibility. All P0, P1 and P2 items on the board are done; the last P2 item, #348, closed in 0.22.0 with the window's drawables let go while it is hidden ([docs/dev/performance.md](docs/dev/performance.md)).
2. **P3 is the backlog:** features and reach that nobody is blocked on. They come from the Maccy and Clipy comparison of 2026-12-02 and from translation requests. Within P3, the order is the one in the backlog table below (set with the owner on 2026-12-30): finish what is in flight, then small work that needs no decision, then reach, then the large features that each wait for a decision.
3. **Maintenance** is upkeep of the project itself (CI and tooling).
4. **Privacy bounds every feature.** Nothing is added that sends clipboard contents anywhere, reads history from a script without an explicit decision, or weakens how secrets and sensitive text are handled ([docs/user/privacy.md](docs/user/privacy.md)). The decision about AI tools was taken on 2026-12-07 ([docs/dev/mcp.md](docs/dev/mcp.md)): off by default, a grant for each tool and each thing it may do, and secrets never.
5. **Needs a decision** means an owner call is open before work starts (labelled `needs-decision`).

## Open work

### Next version: 0.26.0

Finishing what 0.25.0 started: each of these waits on App Review or on a step only the owner can take.

| Item | Why | Effort |
|---|---|---|
| [#475](https://github.com/MurilloMaia/clipcraft/issues/475) the Mac App Store | Build 0.25.0 (from `v0.25.0`) is waiting for App Review; after approval, the website points to the store listing and the issue closes | M |
| [#304](https://github.com/MurilloMaia/clipcraft/issues/304) winget | The release workflow sends each version; the first package waits for the owner's CLA in `microsoft/winget-pkgs` | S |
| [#305](https://github.com/MurilloMaia/clipcraft/issues/305) Linux packages | The `.rpm` ships from 0.25.0; the AUR package `clipcraft-bin` waits for the owner's first push | S |

**Open pull requests:** [#372](https://github.com/MurilloMaia/clipcraft/pull/372) (the 0.14 film for the website; left as it is by the owner).

### P3: backlog, in order

What comes after the 0.26.0 items above. Items marked *needs a decision* start only after the owner's go.

| Order | Issue | What | Effort |
|---|---|---|---|
| 1 | [#512](https://github.com/MurilloMaia/clipcraft/issues/512) | macOS: the website and Mac App Store editions share one data folder, with a lock so only one runs | L |
| 2 | [#481](https://github.com/MurilloMaia/clipcraft/issues/481) | RTF formatting on Windows and Linux: a copy offered only as RTF is kept, as on macOS | M |
| 3 | [#465](https://github.com/MurilloMaia/clipcraft/issues/465) | E-mail, phone and date marks in the history list (needs a decision) | S |
| 4 | [#466](https://github.com/MurilloMaia/clipcraft/issues/466) | Recognise JSON when copied, opt-in (needs a decision) | S |
| 5 | [#463](https://github.com/MurilloMaia/clipcraft/issues/463) | Tables copied from spreadsheets: recognise, preview, paste as Markdown | M |
| 6 | [#501](https://github.com/MurilloMaia/clipcraft/issues/501) | Flathub: decided as go in [docs/release/linux-stores.md](docs/release/linux-stores.md), after the portal changes; Snap is no-go for now | L |
| 7 | [#476](https://github.com/MurilloMaia/clipcraft/issues/476) | The Microsoft Store: an installer signed through the store would end the SmartScreen step (needs a decision) | M |
| 8 | [#432](https://github.com/MurilloMaia/clipcraft/issues/432) | Shared snippet folders: an external folder or a git repository | L |
| 9 | [#430](https://github.com/MurilloMaia/clipcraft/issues/430) | Sync snippets between computers, end-to-end encrypted and opt-in (decided: snippets only, after #432) | L |
| 10 | [#429](https://github.com/MurilloMaia/clipcraft/issues/429) | Text expansion by typing an abbreviation (needs a decision: reads every key) | L |
| 11 | [#433](https://github.com/MurilloMaia/clipcraft/issues/433) | Recorded macros (needs a decision) | L |
| 12 | [#431](https://github.com/MurilloMaia/clipcraft/issues/431) | AI suggestions that run on the computer (needs a decision) | L |
| 13 | [#467](https://github.com/MurilloMaia/clipcraft/issues/467) | Keep PDF data copied from apps, not only its picture (only if #461 is not enough) | L |
| 14 | [#267](https://github.com/MurilloMaia/clipcraft/issues/267) | Right-to-left languages (Arabic, Hebrew, Persian): research and prototype (needs a decision) | L |

### Maintenance and tech debt

| Issue | What | Effort |
|---|---|---|
| [#510](https://github.com/MurilloMaia/clipcraft/issues/510) | Tests: skip files that are not crate folders when walking `crates/` (a Finder `.DS_Store` fails four tests locally) | S |
| [#78](https://github.com/MurilloMaia/clipcraft/issues/78) | Dependency Dashboard (Renovate's own tracking issue) | |

### Help wanted

Native-speaker review of the Spanish ([#260](https://github.com/MurilloMaia/clipcraft/issues/260), started), German ([#261](https://github.com/MurilloMaia/clipcraft/issues/261)) and French ([#262](https://github.com/MurilloMaia/clipcraft/issues/262)) translations, and of the newer ones, among them Japanese ([#458](https://github.com/MurilloMaia/clipcraft/issues/458)) and Simplified Chinese ([#459](https://github.com/MurilloMaia/clipcraft/issues/459)). How to review: [crates/clipcraft-i18n/i18n/README.md](crates/clipcraft-i18n/i18n/README.md#reviews). Windows and Linux reports are especially welcome (see [SUPPORT.md](SUPPORT.md)).

## Decisions already taken

- **The Windows installer stays unsigned for now** ([#56](https://github.com/MurilloMaia/clipcraft/issues/56), closed as not planned): a certificate or Azure Trusted Signing account is the only missing piece, and the README explains the SmartScreen step. Reopen it when one is chosen.
- **macOS builds are signed with an Apple Developer ID and notarized** since 0.24.0 (#55), so the first launch shows no warning ([docs/release/macos-signing.md](docs/release/macos-signing.md)). Updates are signed and checked against keys built into the app.
- **Cyrillic and Greek are covered by the bundled font, Japanese and Chinese by the system's fonts (#266, 0.22.0); right-to-left languages still wait for layout** (#267). The Inter subset (`scripts/make-inter-fonts.sh`) now keeps U+0370-03FF (Greek: 121 of 144 code points in Inter 3.019) and U+0400-04FF (Cyrillic: 254 of 256); Cyrillic Supplement (U+0500-052F) is left out because Inter has one glyph there. The three `.otf` files grew from 67,408 / 68,476 / 68,644 bytes (Regular / Medium / Semi Bold) to 100,272 / 102,072 / 101,972, and the release binary from 26,241,104 to 26,340,176 bytes (+99,072, about 97 KB, 0.4 %). The website's WOFF2 copies grew by 17 to 19 KB each (`site/assets.sh`). Ukrainian and Russian are the first Cyrillic languages (#265).
- **Scripts control, AI tools ask.** `clipcraft-cli` has control commands only (#233): no command prints the history or a secret. Reading is offered only to an AI tool the person paired, through `clipcraft-cli mcp`, under a grant for each thing it may do; AI tools are off by default, a secret's value never goes through MCP, and no tool presses the paste key. The 13 decisions are at the top of [docs/dev/mcp.md](docs/dev/mcp.md).
- **MCP works only while ClipCraft runs**, and only in the current MCP revision (2026-07-28). The `rmcp` SDK and `tokio` are in `clipcraft-cli` only; the app keeps no async runtime.

## Shipped

Releases ([CHANGELOG.md](CHANGELOG.md) has the full notes):

| Version | Date | What |
|---|---|---|
| 0.25.0 | 2026-12-29 | The Mac App Store edition, sandboxed, built from the same code (#475); an `.rpm` for Fedora, openSUSE and RHEL-like systems (#305); macOS 27's paste permission named as System Settings shows it; one copyright line everywhere (#507) |
| 0.24.0 | 2026-12-23 | macOS signed with the publisher's Developer ID and notarized (#55); copied files show their kind, with a preview of pictures and PDFs (#461); search words `is:link`, `is:color`, `is:code` (#462); Homebrew tap (#303); the updater takes the publisher's new bundle identifier (#475) |
| 0.23.0 | 2026-12-22 | macOS: the in-app update accepts a version signed with the publisher's Developer ID (#55), the step before notarized releases |
| 0.22.0 | 2026-12-15 | ClipCraft in Japanese and Simplified Chinese (fourteen languages), drawn with the system's fonts; What's new in Settings → About, read from the changelog built in; less memory while hidden on macOS (#348); egui and eframe 0.38 and the other held-back dependencies; the welcome page's last buttons in two planned rows |
| 0.21.0 | 2026-12-14 | ClipCraft in Polish, Turkish, Swedish, Ukrainian and Russian (twelve languages), with Cyrillic and Greek in the interface font; a Symbols tab in the pop-up (emoji and symbols by name); Paste as ▸ Search and replace and converters (Base64, URL, SHA-256); History search by app and by date; screenshots saved as files into the history (macOS, off by default); the hidden pop-up no longer resized (#348) |
| 0.20.0 | 2026-12-13 | ClipCraft in Italian and Dutch (seven languages); German says *du* everywhere, with a test; a launch plan with ready-to-post texts (docs/release/launch-plan.md); the GPU surface options measured with the screen unlocked (#348: the drawable route is the candidate) |
| 0.19.0 | 2026-12-12 | The fixes from the 0.18.0 audit: the Insert picker and the `{` list stay inside a small window, the shortcuts strip shows every label whole in three columns, every Settings section reachable and the narrow page titled once, German punctuation and the language name, "Try a text" lined up, a welcome sheet as tall as its page; about 2.5 MB less memory while hidden on macOS (the Dock icon comes from the bundle); no empty More actions menu for a copied file; screenshot hooks for the pop-up's real size and the snippet More menu |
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
