# ClipCraft roadmap

**Stage:** released and used every day on macOS; Windows and Linux are supported and tested in CI but see less daily use. **Current version:** 0.23.0 (2026-12-22). **Last updated:** 2026-12-22 (0.23.0 released, 0.24.0 plan).

The plan lives on GitHub: [issues](https://github.com/MurilloMaia/clipcraft/issues), [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the [project board](https://github.com/users/MurilloMaia/projects/3), where each item has a Priority (P0 to P3, or Maintenance). This file is the readable summary of it. What shipped, version by version, is in [CHANGELOG.md](CHANGELOG.md). The design and usability review that started the work is [docs/archive/ux-review-2026-11.md](docs/archive/ux-review-2026-11.md); the "Slate" interface is in [docs/wireframes/](docs/wireframes/README.md) and [docs/specs/slate.md](docs/specs/slate.md).

## How work is ordered

1. **P0, P1, P2 first, in that order.** P0 is anything that deletes data or leaves a secret on screen; P1 is a broken first impression or an error that looks like success; P2 is consistency and fine accessibility. All P0, P1 and P2 items on the board are done; the last P2 item, #348, closed in 0.22.0 with the window's drawables let go while it is hidden ([docs/dev/performance.md](docs/dev/performance.md)).
2. **P3 is the backlog:** features and reach that nobody is blocked on. They come from the Maccy and Clipy comparison of 2026-12-02 and from translation requests. Within P3, the issue's effort label (S, M, L) and the "Done when" in its body decide the order.
3. **Maintenance** is upkeep of the project itself (CI and tooling).
4. **Privacy bounds every feature.** Nothing is added that sends clipboard contents anywhere, reads history from a script without an explicit decision, or weakens how secrets and sensitive text are handled ([docs/user/privacy.md](docs/user/privacy.md)). The decision about AI tools was taken on 2026-12-07 ([docs/dev/mcp.md](docs/dev/mcp.md)): off by default, a grant for each tool and each thing it may do, and secrets never.
5. **Needs a decision** means an owner call is open before work starts (labelled `needs-decision`).

## Open work

### Next version: 0.24.0

Milestone [0.24.0](https://github.com/MurilloMaia/clipcraft/milestone/24): the plan made for 0.23.0 on 2026-12-22, moved here when 0.23.0 shipped early with only the updater change for Developer ID. First comes the switch itself: [#55](https://github.com/MurilloMaia/clipcraft/issues/55), macOS releases signed with the publisher's Developer ID (team `7G847XD5U2`) and notarized, so macOS no longer warns on first open. It needs `APPLE_SIGNING_IDENTITY` in the `release` environment (the other Apple secrets are there), Apple's notary service working, and release notes saying macOS asks for the paste permission and keychain access once more; copies older than 0.23.0 update from the website. Then it checks the one possible bug, then adds small history improvements that use what the app already detects, and makes ClipCraft installable from Homebrew and winget. Items 2 to 4 came from a review of the history's kinds (2026-12-15) and each starts with a short go/no-go: the questions to answer are in the issue.

| Order | Item | Why now | Effort |
|---|---|---|---|
| 1 | ~~[#464](https://github.com/MurilloMaia/clipcraft/issues/464): macOS may miss pictures copied as PNG only~~ | Closed 2026-12-23: macOS adds the TIFF itself, so arboard reads PNG-only copies | S |
| 2 | [#461](https://github.com/MurilloMaia/clipcraft/issues/461): copied files by type, with a preview of pictures and PDF | Decided 2026-12-23: an icon and title from the extension, and a preview in the side panel after Check files or Show preview (PDF on macOS and Windows) | M |
| 3 | [#462](https://github.com/MurilloMaia/clipcraft/issues/462): search words `is:link`, `is:color`, `is:code` | Decided 2026-12-23: search words with chips, no new sidebar rows. The app already recognises the kinds | S |
| 4 | ~~[#468](https://github.com/MurilloMaia/clipcraft/issues/468): a "Formatted" mark and Paste as plain text~~ | Closed 2026-12-23: both already exist since #220. RTF on Windows and Linux moved to [#481](https://github.com/MurilloMaia/clipcraft/issues/481), in the backlog | S |
| 5 | ~~[#303](https://github.com/MurilloMaia/clipcraft/issues/303) Homebrew~~, then [#304](https://github.com/MurilloMaia/clipcraft/issues/304) winget | Reach for the launch plan. Homebrew is done: [`MurilloMaia/homebrew-tap`](https://github.com/MurilloMaia/homebrew-tap) updates its cask daily from the signed release checksums, with no token from this repository. winget needs the owner's fork of `winget-pkgs` and a token | S + S |

**Before the items, the open pull requests:** [#471](https://github.com/MurilloMaia/clipcraft/pull/471) (a contributor's review of the Polish translation, #434), [#470](https://github.com/MurilloMaia/clipcraft/pull/470) (Renovate's non-breaking updates; Build and test on Windows fails) and [#372](https://github.com/MurilloMaia/clipcraft/pull/372) (the 0.14 film for the website; conflicts with `main` since 2026-12-09, to update or close).

**Not in 0.24.0:** [#463](https://github.com/MurilloMaia/clipcraft/issues/463) tables, [#465](https://github.com/MurilloMaia/clipcraft/issues/465) e-mail, phone and date marks, [#466](https://github.com/MurilloMaia/clipcraft/issues/466) JSON on copy and [#305](https://github.com/MurilloMaia/clipcraft/issues/305) Linux packages come next; [#432](https://github.com/MurilloMaia/clipcraft/issues/432) shared snippets and then [#430](https://github.com/MurilloMaia/clipcraft/issues/430) sync after them; [#467](https://github.com/MurilloMaia/clipcraft/issues/467) PDF data only if #461 is not enough.

### P3: backlog

| Issue | What | Effort |
|---|---|---|
| [#429](https://github.com/MurilloMaia/clipcraft/issues/429) | Text expansion by typing an abbreviation (needs a decision: reads every key) | L |
| [#430](https://github.com/MurilloMaia/clipcraft/issues/430) | Sync snippets between computers, end-to-end encrypted and opt-in (decided: snippets only, after #432) | L |
| [#431](https://github.com/MurilloMaia/clipcraft/issues/431) | AI suggestions that run on the computer (needs a decision) | L |
| [#432](https://github.com/MurilloMaia/clipcraft/issues/432) | Shared snippet folders for teams (needs a decision) | L |
| [#433](https://github.com/MurilloMaia/clipcraft/issues/433) | Recorded macros (needs a decision) | L |
| [#305](https://github.com/MurilloMaia/clipcraft/issues/305) | Linux packages: AUR (`clipcraft-bin`) and `.rpm`, and evaluate Flathub and Snap | M |
| [#463](https://github.com/MurilloMaia/clipcraft/issues/463) | Tables copied from spreadsheets: recognise, preview, paste as Markdown (investigate) | M |
| [#465](https://github.com/MurilloMaia/clipcraft/issues/465) | E-mail, phone and date marks in the history list (investigate) | S |
| [#466](https://github.com/MurilloMaia/clipcraft/issues/466) | Recognise JSON when copied, opt-in (investigate) | S |
| [#467](https://github.com/MurilloMaia/clipcraft/issues/467) | Keep PDF data copied from apps, not only its picture (investigate; only if #461 is not enough) | L |
| [#267](https://github.com/MurilloMaia/clipcraft/issues/267) | Right-to-left languages (Arabic, Hebrew, Persian): research and prototype (needs a decision) | L |

### Maintenance and tech debt

| Issue | What | Effort |
|---|---|---|
| [#78](https://github.com/MurilloMaia/clipcraft/issues/78) | Dependency Dashboard (Renovate's own tracking issue) | |

### Help wanted

Native-speaker review of the Spanish ([#260](https://github.com/MurilloMaia/clipcraft/issues/260), started), German ([#261](https://github.com/MurilloMaia/clipcraft/issues/261)) and French ([#262](https://github.com/MurilloMaia/clipcraft/issues/262)) translations, and of the newer ones, among them Japanese ([#458](https://github.com/MurilloMaia/clipcraft/issues/458)) and Simplified Chinese ([#459](https://github.com/MurilloMaia/clipcraft/issues/459)). How to review: [crates/clipcraft-i18n/i18n/README.md](crates/clipcraft-i18n/i18n/README.md#reviews). Windows and Linux reports are especially welcome (see [SUPPORT.md](SUPPORT.md)).

## Decisions already taken

- **The Windows installer stays unsigned for now** ([#56](https://github.com/MurilloMaia/clipcraft/issues/56), closed as not planned): a certificate or Azure Trusted Signing account is the only missing piece, and the README explains the SmartScreen step. Reopen it when one is chosen.
- **macOS builds are signed with the project's own certificate**, not an Apple Developer ID, so the first launch still shows a warning ([docs/release/macos-signing.md](docs/release/macos-signing.md)). Updates are signed and checked against keys built into the app.
- **Cyrillic and Greek are covered by the bundled font, Japanese and Chinese by the system's fonts (#266, 0.22.0); right-to-left languages still wait for layout** (#267). The Inter subset (`scripts/make-inter-fonts.sh`) now keeps U+0370-03FF (Greek: 121 of 144 code points in Inter 3.019) and U+0400-04FF (Cyrillic: 254 of 256); Cyrillic Supplement (U+0500-052F) is left out because Inter has one glyph there. The three `.otf` files grew from 67,408 / 68,476 / 68,644 bytes (Regular / Medium / Semi Bold) to 100,272 / 102,072 / 101,972, and the release binary from 26,241,104 to 26,340,176 bytes (+99,072, about 97 KB, 0.4 %). The website's WOFF2 copies grew by 17 to 19 KB each (`site/assets.sh`). Ukrainian and Russian are the first Cyrillic languages (#265).
- **Scripts control, AI tools ask.** `clipcraft-cli` has control commands only (#233): no command prints the history or a secret. Reading is offered only to an AI tool the person paired, through `clipcraft-cli mcp`, under a grant for each thing it may do; AI tools are off by default, a secret's value never goes through MCP, and no tool presses the paste key. The 13 decisions are at the top of [docs/dev/mcp.md](docs/dev/mcp.md).
- **MCP works only while ClipCraft runs**, and only in the current MCP revision (2026-07-28). The `rmcp` SDK and `tokio` are in `clipcraft-cli` only; the app keeps no async runtime.

## Shipped

Releases ([CHANGELOG.md](CHANGELOG.md) has the full notes):

| Version | Date | What |
|---|---|---|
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
