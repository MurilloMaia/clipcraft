# ClipCraft documentation

Every document in the repository, with one line each. Start from who you are.

| You are | Start here |
| --- | --- |
| Using ClipCraft | [README](../README.md) (install, usage, data files), then [user/](#for-people-who-use-clipcraft) |
| Contributing code | [CONTRIBUTING](../CONTRIBUTING.md), [ARCHITECTURE](../ARCHITECTURE.md), [dev/testing.md](dev/testing.md) |
| Translating | [CONTRIBUTING → Add a language](../CONTRIBUTING.md#add-a-language), the [glossary](../crates/clipcraft-i18n/i18n/GLOSSARY.md) |
| Reviewing security | [SECURITY](../SECURITY.md), [user/privacy.md](user/privacy.md), [user/updates.md](user/updates.md), [release/macos-signing.md](release/macos-signing.md) |
| Packaging or releasing | [release/packaging.md](release/packaging.md), the release steps at the top of the [CHANGELOG](../CHANGELOG.md) |

## How this folder is laid out

- `user/`: how ClipCraft behaves, for the people who use it and the people who check it.
- `dev/`: how to work on the code.
- `release/`: how installers are built, signed and published, and the launch plan.
- `specs/`: the design specs the code cites by section (`docs/specs/tours.md §4.1`).
- `wireframes/`: the "Slate" design proposal, and the colour tokens a test reads.
- `images/`: the pictures the README and the website show.
- `archive/`: dated history. Nothing there is kept up to date.

A new document goes into one of these folders and gets a line on this page. Documents that
describe one crate or folder live next to it as its `README.md`.

## At the root of the repository

| Document | What it is |
| --- | --- |
| [README.md](../README.md) | What ClipCraft is, how to install and use it, `clipcraft-cli` for scripts, connecting an AI tool (MCP), where its data lives, backup and import |
| [CHANGELOG.md](../CHANGELOG.md) | What changed in each version, and the release steps |
| [ROADMAP.md](../ROADMAP.md) | What comes next, how work is ordered, decisions already taken |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | Set-up, the checks a pull request must pass, translations, database changes, the design system |
| [ARCHITECTURE.md](../ARCHITECTURE.md) | The map of the code: workspace, modules, threads, data flow, persistence, tours, testing strategy |
| [AGENTS.md](../AGENTS.md) | The rules for coding agents (and the short version of CONTRIBUTING); `CLAUDE.md` points to it |
| [SECURITY.md](../SECURITY.md) | How to report a vulnerability, the threat model in short (the control channel and AI tools included), how builds are signed |
| [SUPPORT.md](../SUPPORT.md) | Where questions, bugs and ideas go |
| [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) | The Contributor Covenant |
| [ATTRIBUTION.md](../ATTRIBUTION.md), [NOTICE](../NOTICE) | Every bundled asset and font with its source and licence; the notices that travel with the app |
| [LICENSE-MIT](../LICENSE-MIT), [LICENSE-APACHE](../LICENSE-APACHE) | The two licences ClipCraft is offered under |
| [CITATION.cff](../CITATION.cff) | How to cite ClipCraft |

## For people who use ClipCraft

| Document | What it is |
| --- | --- |
| [user/privacy.md](user/privacy.md) | How passwords, card numbers and keys are spotted, what temporary items and secrets are, what is left on disk, text from pictures, what a paired AI tool (MCP) and a script can and cannot reach |
| [user/search.md](user/search.md) | Narrowing the search by app, by date and by kind (`app:Safari`, `today`, `7d`, `since:2026-12-01`, `is:link`): the words, the chips under the box, how to remove one, and what a filter never shows |
| [user/updates.md](user/updates.md) | The update check and "Download and install": what is sent, what is verified, the release signing keys and how they are rotated |

Installing, the shortcuts, the data folder, backup and import are in the
[README](../README.md#usage), and so are [`clipcraft-cli` for scripts](../README.md#from-a-script)
and [connecting an AI tool](../README.md#connect-an-ai-tool-mcp). Verifying a download by hand is in
[README → Verifying downloads](../README.md#verifying-downloads).

## For contributors

| Document | What it is |
| --- | --- |
| [dev/testing.md](dev/testing.md) | `--screenshot` and every `CLIPCRAFT_*` hook: render any screen, dialog or state to a PNG without touching real data (a test checks this list is complete); `--headless` and the control channel of `clipcraft-cli` |
| [dev/text-rules.md](dev/text-rules.md) | Adding a ready-made text rule: the entry's fields, the default action, the check digits, the boundary rule, the two examples, the translations, the fuzz corpus, and the bar a rule must pass |
| [dev/lint.md](dev/lint.md) | ClipCraft's own ast-grep source rules (`args-os`, `string-error`, `no-script-host`, `no-shell-c`): run them locally, add a rule |
| [dev/performance.md](dev/performance.md) | How to measure idle CPU and memory on macOS, the December 2026 measurements, and what has already been tried |
| [dev/app-store.md](dev/app-store.md) | The plan for a Mac App Store edition (#475): what the sandbox and App Review allow, the features, the phases and the owner's steps in App Store Connect |
| [dev/symbols.md](dev/symbols.md) | The pop-up's Symbols tab (#428): how emoji are drawn and why in one colour, the sizes, where the names come from (CLDR, Emoji 15.1), the fonts, the keys, what is kept |
| [dev/mcp.md](dev/mcp.md) | The MCP server (`clipcraft-cli mcp`, built in 0.13.0): the owner's decisions, the 20 tools and their scopes, what each phase built and left undone, and the survey behind it |
| [specs/slate.md](specs/slate.md) | The "Slate" interface: tokens, components, layout and accessibility rules (built in 0.6) |
| [specs/tours.md](specs/tours.md) | In-app tours and practice mode (built in 0.7) |
| [specs/settings-ia.md](specs/settings-ia.md) | How Settings is organised: the four sidebar headings, the fourteen sections, what moved where and why |
| [specs/sensitive-text-rules.md](specs/sensitive-text-rules.md) | Sensitive-text rules and folders kept away from AI tools (#360): built-in checks, a short catalogue (CPF, CNPJ, IBAN, phone, card in text) and the person's own rules in Privacy & secrets, and what MCP withholds (built in 0.14.0; the catalogue grew with tags in 0.15.0, #369) |
| [specs/shortcuts.md](specs/shortcuts.md) | Shortcuts: the inventory of every key, the collisions found, remapping with clash warnings, and the central keymap (#366 and #376: built in 0.15.0, every shortcut can be changed; §10 says what changed and what needs real hardware) |
| [specs/detail-panels.md](specs/detail-panels.md) | One detail panel: History and Snippets drawn from the same parts (header, action row, language row, content, details), with the components to extract and a three-PR plan; decided, ready to build |
| [specs/splash/](specs/splash/README.md) | The splash screen (#294): direction A chosen, window, timing, motion and platform notes (built in 0.12.0; a note at the top says what differs) |
| [wireframes/](wireframes/README.md) | The Slate proposal: 104 frames as PNGs, the FigCraft document, and `tools/tokens.py`, the source of the colour values |
| [wireframes/CONTRAST.md](wireframes/CONTRAST.md) | The contrast ratio of every checked colour pair in every theme, generated by `tokens.py` |
| [apps/clipcraft/README.md](../apps/clipcraft/README.md) | The app crate: what is in it and how to run it safely |
| [apps/clipcraft-cli/README.md](../apps/clipcraft-cli/README.md) | The `clipcraft-cli` crate: the commands for scripts, the MCP server, its guard and its tests |
| [crates/clipcraft-bridge/README.md](../crates/clipcraft-bridge/README.md) | The control protocol between the app and `clipcraft-cli`: messages, framing, scopes, the one authorization point |
| [crates/clipcraft-color](../crates/clipcraft-color/README.md), [-text](../crates/clipcraft-text/README.md), [-selection](../crates/clipcraft-selection/README.md), [-snippets](../crates/clipcraft-snippets/README.md), [-import](../crates/clipcraft-import/README.md), [-search](../crates/clipcraft-search/README.md), [-model](../crates/clipcraft-model/README.md), [-i18n](../crates/clipcraft-i18n/README.md) | The internal crates: logic with no window and no platform call (the snippet files, in `-snippets`, and Maccy's database copy, in `-import`, reach the data folder's rules through a trait the app implements) |
| [apps/clipcraft/keyring-compat/README.md](../apps/clipcraft/keyring-compat/README.md) | The CI-only check that secrets saved with keyring 3 still open with keyring 4 |
| [fuzz/README.md](../fuzz/README.md) | The fuzz targets for parsers of outside input, how to run them, what to do with a crash |
| [site/README.md](../site/README.md), [site/video/README.md](../site/video/README.md) | The website and its film: build, check, render |
| [Pull request template](../.github/PULL_REQUEST_TEMPLATE.md) | What a pull request description contains |

## For translators

| Document | What it is |
| --- | --- |
| [CONTRIBUTING → Translations](../CONTRIBUTING.md#translations-every-visible-string-needs-every-language) | The rules for visible text, and the five steps to add a language |
| [crates/clipcraft-i18n/i18n/README.md](../crates/clipcraft-i18n/i18n/README.md) | The translation files, how to review a language, credits, the next languages |
| [crates/clipcraft-i18n/i18n/GLOSSARY.md](../crates/clipcraft-i18n/i18n/GLOSSARY.md) | The clipboard words Spanish, German and French use, and where they come from |

## For maintainers and packagers

| Document | What it is |
| --- | --- |
| [release/packaging.md](release/packaging.md) | Building the installers for each system, what CI and the release workflow do, the app icon |
| [release/linux-stores.md](release/linux-stores.md) | Flathub and the Snap Store: what their sandboxes allow a clipboard manager, what would change, and the recommendation (#305) |
| [release/macos-signing.md](release/macos-signing.md) | The four macOS signing modes, the project's release certificate and how to check it, the local identity, troubleshooting paste permission, Developer ID set-up |
| [release/launch-plan.md](release/launch-plan.md) | The launch plan (#306): a pre-launch checklist checked against the repository, ready-to-post texts for Show HN, Reddit, Product Hunt, Mastodon, Bluesky and LinkedIn, and prepared answers (secrets, AI tools, the unsigned Windows installer, updates, telemetry); the owner posts |
| [packaging/README.md](../packaging/README.md) | The files the installers are built from |

The release signing keys and their rotation are in
[user/updates.md](user/updates.md#release-signing-keys).

## Archive

Dated records, kept for history and not maintained. Each says so at its top. File names and
line numbers in them are those of their day.

| Document | Date | What it is |
| --- | --- | --- |
| [archive/redesign-brief-2026-11.md](archive/redesign-brief-2026-11.md) | 2026-11-24 | The brief for the first redesign |
| [archive/cryo-console-design-2026-11.md](archive/cryo-console-design-2026-11.md) | 2026-11-24 | The "Cryo Console" design, replaced by Slate |
| [archive/ux-review-2026-11.md](archive/ux-review-2026-11.md) | 2026-11-24 | The design and usability review that started the roadmap |
| [archive/code-review-2026-11.md](archive/code-review-2026-11.md) | 2026-11-26 | A code review of 0.6.0 |
| [archive/ui-density-audit-2026-12.md](archive/ui-density-audit-2026-12.md) | 2026-12-11 | The 0.18.0 visual audit of densities, interface sizes, window sizes and German (#339), with the issues it opened |
| [archive/slate-audit-2026-11.md](archive/slate-audit-2026-11.md) | 2026-11-27 | The check that the Slate redesign lost no feature |
| [archive/public-readiness-checklist-2026-11.md](archive/public-readiness-checklist-2026-11.md) | 2026-11-26 | The checklist for making the repository public |
| [wireframes/CRITIQUE.md](wireframes/CRITIQUE.md) | 2026-11-26 | A critique of the first draft of the Slate proposal (kept beside the frames it refers to) |
| [wireframes/FEATURES.md](wireframes/FEATURES.md) | 2026-11-26 | The feature inventory of 0.4.3 the redesign was checked against (kept beside the frames) |
