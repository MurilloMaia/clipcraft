# ClipCraft roadmap

Tracked on GitHub: [issues](https://github.com/MurilloMaia/clipcraft/issues), [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the [project board](https://github.com/users/MurilloMaia/projects/3). Each issue's body is the matching section of [ux-review.md](ux-review.md) (the design and usability review of 2026-11-24).

**How it is ordered.** The review ranks findings by severity. The versions below follow a different rule:
1. Anything that deletes data or leaves a secret on screen comes first, whatever its severity in the review (so M3, M12, M18, M19 and L11 are in 0.1.1).
2. Then the first impression for people who don't program: onboarding, broken layout, errors that look like success, half-done Portuguese.
3. Then consistency across screens.
4. Then fine accessibility and polish.
5. Updates come after 0.4, because they depend on deciding where releases are published (#73) and on signing the apps (#55, #56).

Within each version, the table is in the suggested order of work. **Effort:** S = a few hours, M = about a day, L = several days. ✋ = found by reading the code: reproduce it by hand first, close it if it doesn't reproduce.

## 0.1.1 Don't lose data

Small, safe fixes for anything that deletes data or leaves a secret on screen. Ship soon.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R01 | [#1](https://github.com/MurilloMaia/clipcraft/issues/1) Changing "History limit" trims history while you type | H2 | bug, data-loss | S | ✋ |
| R02 | [#2](https://github.com/MurilloMaia/clipcraft/issues/2) Delete and Cmd+Backspace / Ctrl+Backspace in the search box delete the selected item | H3 | bug, data-loss, keyboard | S | ✋ |
| R03 | [#3](https://github.com/MurilloMaia/clipcraft/issues/3) Undo for deletions: "Deleted · Undo" toast for 5 s (history and snippets) | H5 | ux, data-loss | M | ✋ |
| R04 | [#4](https://github.com/MurilloMaia/clipcraft/issues/4) Ask before deleting a snippet, like folders and secrets already do | H5 | ux, data-loss | S |  |
| R05 | [#5](https://github.com/MurilloMaia/clipcraft/issues/5) Turn off Alt-click (delete) and Shift-double-click (paste and delete) by default | H5 | ux, data-loss | S |  |
| R06 | [#6](https://github.com/MurilloMaia/clipcraft/issues/6) Remove the bin icon from the search field: it clears the whole history | M3 | ux, data-loss | S |  |
| R07 | [#8](https://github.com/MurilloMaia/clipcraft/issues/8) Confirmation dialogs: mark the dangerous button, make Cancel safe, say "can't be undone" | M18 | ux, data-loss | S |  |
| R08 | [#9](https://github.com/MurilloMaia/clipcraft/issues/9) Welcome dialog: Enter applies Clipy's settings, which are pre-ticked | M19 | bug, data-loss, onboarding | S | ✋ |
| R09 | [#10](https://github.com/MurilloMaia/clipcraft/issues/10) A revealed secret stays revealed (no 10 s re-mask, not reset when the window hides) | M12 | privacy | M |  |
| R10 | [#11](https://github.com/MurilloMaia/clipcraft/issues/11) Ctrl+Alt+Backspace (clear history) can end the session on some Linux X11 setups | L11 | bug, linux | S |  |
| R11 | [#12](https://github.com/MurilloMaia/clipcraft/issues/12) "Saved" is translated twice: the date label reads "Salvos" | P2 | bug, i18n | S |  |

## 0.2 First impression

Make the app usable on day one for people who don't program: onboarding, layout, errors, Portuguese.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R12 | [#13](https://github.com/MurilloMaia/clipcraft/issues/13) Onboarding in three steps (shortcut, paste permission, privacy); Clipy only on macOS and only when found | H1 | ux, onboarding | M |  |
| R13 | [#14](https://github.com/MurilloMaia/clipcraft/issues/14) Say, the first time, that closing the window keeps ClipCraft running in the menu bar | M21 | ux, onboarding | S | ✋ |
| R14 | [#15](https://github.com/MurilloMaia/clipcraft/issues/15) Toast kinds (success, info, error): errors get a warning icon, more time, and failed export is shown | H8 | ux | M |  |
| R15 | [#16](https://github.com/MurilloMaia/clipcraft/issues/16) Snippets screen is clipped at the default 900x600 window | H4 | layout | S |  |
| R16 | [#17](https://github.com/MurilloMaia/clipcraft/issues/17) Layout breaks below about 840 px: raise the minimum now, adapt the tab bar later | H7 | layout | M |  |
| R17 | [#18](https://github.com/MurilloMaia/clipcraft/issues/18) History as one continuous list (folded groups of 10 hide items and the arrow keys walk into them) | H6 | ux, bug, keyboard | M | ✋ |
| R18 | [#19](https://github.com/MurilloMaia/clipcraft/issues/19) Empty states that guide: show the shortcut, an action button, "Clear search" | M16 | ux | S |  |
| R19 | [#20](https://github.com/MurilloMaia/clipcraft/issues/20) "Recording" / "Gravando" becomes "Saving copies" / "Paused" and looks like a button | M17, P5 | ux, i18n | S |  |
| R20 | [#21](https://github.com/MurilloMaia/clipcraft/issues/21) About 40 visible strings skip translation; add a test that stops regressions | P1 | i18n | M |  |
| R21 | [#22](https://github.com/MurilloMaia/clipcraft/issues/22) Portuguese: "Excluir apps" reads as "Delete apps"; use "Ignorar apps" | P3 | i18n | S |  |
| R22 | [#23](https://github.com/MurilloMaia/clipcraft/issues/23) Portuguese: translate "Secrets" and "Snippets" (owner to pick the words) | P4 | i18n, needs-decision | S |  |
| R23 | [#24](https://github.com/MurilloMaia/clipcraft/issues/24) Unticked checkboxes, radios and field borders are nearly invisible (contrast under 3:1) | H9 | a11y, visual | S |  |
| R24 | [#25](https://github.com/MurilloMaia/clipcraft/issues/25) Arrow glyphs (up/down) render as boxes on Linux | — | bug, linux | S |  |
| R25 | [#26](https://github.com/MurilloMaia/clipcraft/issues/26) Linux .desktop file says Categories=Office; use Utility | — | linux | S |  |

## 0.3 Clarity and consistency

Same words, buttons and shortcuts everywhere; settings without jargon.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R26 | [#27](https://github.com/MurilloMaia/clipcraft/issues/27) "Copy", "Paste" and "Use": the main button should do what Enter does | M2 | ux | M |  |
| R27 | [#28](https://github.com/MurilloMaia/clipcraft/issues/28) Preview panel: one fixed row of buttons plus "More"; code options only for code | M1 | ux, layout | M |  |
| R28 | [#29](https://github.com/MurilloMaia/clipcraft/issues/29) Reorganise Settings and drop the jargon (regex, Luhn, search modes, "0 days") | M14 | ux | L |  |
| R29 | [#30](https://github.com/MurilloMaia/clipcraft/issues/30) Settings pages don't show they scroll; the About card overflows sideways | M15 | layout | S |  |
| R30 | [#31](https://github.com/MurilloMaia/clipcraft/issues/31) Same shortcuts in the window and the pop-up (Cmd+P / Alt+P, Cmd+Backspace / Alt+Backspace) | M4 | ux, keyboard | S |  |
| R31 | [#32](https://github.com/MurilloMaia/clipcraft/issues/32) Shortcut overlay covers what it labels and cuts its own text; appears uninvited with Ctrl on Windows/Linux | M5 | ux, layout, keyboard | M | ✋ |
| R32 | [#33](https://github.com/MurilloMaia/clipcraft/issues/33) Pop-up: move "Clear history" out of the footer, ellipsis on titles, "No matches for ...", mark temporary rows | M6 | ux | M | ✋ |
| R33 | [#34](https://github.com/MurilloMaia/clipcraft/issues/34) Arrow keys and Enter should work from the Snippets and Secrets search boxes | M9 | ux, keyboard | S | ✋ |
| R34 | [#35](https://github.com/MurilloMaia/clipcraft/issues/35) The pin shown on hover can't be clicked: make it a real button or remove it | M10 | ux | S | ✋ |
| R35 | [#36](https://github.com/MurilloMaia/clipcraft/issues/36) One section-header style and one button style on every screen | M7 | visual | M |  |
| R36 | [#37](https://github.com/MurilloMaia/clipcraft/issues/37) Show more items: list spacing as in the spec, titles cut by real width | M8 | layout | S |  |
| R37 | [#38](https://github.com/MurilloMaia/clipcraft/issues/38) Dates per language: "Today 20:37", "24/11/2026" | M11 | i18n | S |  |
| R38 | [#39](https://github.com/MurilloMaia/clipcraft/issues/39) Readable countdown for temporary items; hide "Size" while content is masked | M20 | ux | S |  |
| R39 | [#40](https://github.com/MurilloMaia/clipcraft/issues/40) Smaller Portuguese wording fixes (plurals, "há 1 dia", "na barra de menus", ...) | P6 | i18n | S |  |

## 0.4 Accessibility and polish

Screen readers, focus, contrast and the low-priority findings.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R40 | [#41](https://github.com/MurilloMaia/clipcraft/issues/41) Screen-reader names and visible focus for hand-drawn controls; light-theme text contrast | M13 | a11y | L | ✋ |
| R41 | [#42](https://github.com/MurilloMaia/clipcraft/issues/42) Follow the system's reduce-motion setting on first run | L13 | a11y | S |  |
| R42 | [#43](https://github.com/MurilloMaia/clipcraft/issues/43) Screenshot hooks: CLIPCRAFT_THEME, CLIPCRAFT_EMPTY, CLIPCRAFT_SIZE, CLIPCRAFT_SELECT, CLIPCRAFT_OPEN_DIALOG | — | tests | S |  |
| R43 | [#44](https://github.com/MurilloMaia/clipcraft/issues/44) One spelling: "Behavior" next to "Colour" | L1 | copy | S |  |
| R44 | [#45](https://github.com/MurilloMaia/clipcraft/issues/45) Theme switch in the top bar is three bare icons | L2 | visual | S |  |
| R45 | [#46](https://github.com/MurilloMaia/clipcraft/issues/46) Details grid: right-aligned labels as in the spec | L3 | visual | S |  |
| R46 | [#47](https://github.com/MurilloMaia/clipcraft/issues/47) "(13 chars)" is hard-coded English | L4 | i18n | S |  |
| R47 | [#48](https://github.com/MurilloMaia/clipcraft/issues/48) Snippet placeholders ({date} ...) as buttons that insert them | L5 | ux | S |  |
| R48 | [#49](https://github.com/MurilloMaia/clipcraft/issues/49) Shortcut builder shows "ArrowLeft" instead of the arrow symbol | L6 | ux | S |  |
| R49 | [#50](https://github.com/MurilloMaia/clipcraft/issues/50) Unlabelled dropdown button next to each shortcut recorder | L7 | ux | S |  |
| R50 | [#51](https://github.com/MurilloMaia/clipcraft/issues/51) Status bar: show the paused state | L8 | ux | S |  |
| R51 | [#52](https://github.com/MurilloMaia/clipcraft/issues/52) Light theme: background grid too strong behind text | L9 | visual | S |  |
| R52 | [#53](https://github.com/MurilloMaia/clipcraft/issues/53) "Secret" badge has low contrast in the light theme | L10 | visual, a11y | S |  |
| R53 | [#54](https://github.com/MurilloMaia/clipcraft/issues/54) Vault errors show raw English system text | L12 | i18n | S |  |

## 0.5 Updates

Tell people when a new version is out, and help them install it.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R57 | [#73](https://github.com/MurilloMaia/clipcraft/issues/73) Decide where update information and downloads are published (the repo is private) | — | distribution, needs-decision | S |  |
| R58 | [#74](https://github.com/MurilloMaia/clipcraft/issues/74) Check for a new version: once a day and on demand, quiet indicator, no personal data | — | ux, privacy | M |  |
| R59 | [#75](https://github.com/MurilloMaia/clipcraft/issues/75) Download and install an update: verify SHA-256, hand off per platform, "Restart to update" (needs #55 on macOS) | — | ux, distribution | L |  |

## 0.6 Slate redesign

Implement the approved "Slate" interface from [docs/wireframes](../docs/wireframes/README.md), following the implementation spec [docs/specs/slate.md](../docs/specs/slate.md) ([milestone](https://github.com/MurilloMaia/clipcraft/milestone/6)). One PR per phase; each leaves the app working. After R62, R63, R64 and R65 can run in parallel; R66 starts after R63 and can run alongside R64 and R65.

| | Issue | Spec | Labels | Effort | |
|---|---|---|---|---|---|
| R60 | [#102](https://github.com/MurilloMaia/clipcraft/issues/102) Slate P1: tokens, theme engine and settings migration | [Phase 1](../docs/specs/slate.md#phase-1-tokens-theme-engine-and-settings-migration) | visual, a11y, tests | M |  |
| R61 | [#103](https://github.com/MurilloMaia/clipcraft/issues/103) Slate P2: components | [Phase 2](../docs/specs/slate.md#phase-2-components) | visual, a11y | L |  |
| R62 | [#104](https://github.com/MurilloMaia/clipcraft/issues/104) Slate P3: app shell, sidebar, rail and status bar | [Phase 3](../docs/specs/slate.md#phase-3-shell-and-sidebar) | ux, layout, keyboard, a11y | L |  |
| R63 | [#105](https://github.com/MurilloMaia/clipcraft/issues/105) Slate P4: History and the detail panel | [Phase 4](../docs/specs/slate.md#phase-4-history-and-the-detail-panel) | ux, visual | M |  |
| R64 | [#106](https://github.com/MurilloMaia/clipcraft/issues/106) Slate P5: Snippets and Secrets | [Phase 5](../docs/specs/slate.md#phase-5-snippets-and-secrets) | ux, visual | M |  |
| R65 | [#107](https://github.com/MurilloMaia/clipcraft/issues/107) Slate P6: Settings, About and the welcome | [Phase 6](../docs/specs/slate.md#phase-6-settings-about-and-the-welcome) | ux, visual, i18n | L |  |
| R66 | [#108](https://github.com/MurilloMaia/clipcraft/issues/108) Slate P7: pop-up, tray menu and the shortcut overlay | [Phase 7](../docs/specs/slate.md#phase-7-pop-up-tray-and-the-shortcut-overlay) | ux, visual, keyboard | M |  |
| R67 | [#109](https://github.com/MurilloMaia/clipcraft/issues/109) Slate P8: narrow layout and per-OS polish | [Phase 8](../docs/specs/slate.md#phase-8-narrow-layout-and-per-os-polish) | layout, i18n, linux, a11y | M |  |
| R68 | [#110](https://github.com/MurilloMaia/clipcraft/issues/110) Slate P9: final audit against FEATURES.md | [Phase 9](../docs/specs/slate.md#phase-9-final-audit-against-featuresmd) | ux, tests | M |  |

## Outside the versions: needs the owner

Credentials, certificates and the first CI run.

| | Issue | From review | Labels | Effort | |
|---|---|---|---|---|---|
| R54 | [#55](https://github.com/MurilloMaia/clipcraft/issues/55) Sign and notarize the macOS app (needs an Apple Developer account) | — | distribution, needs-decision | S |  |
| R55 | [#56](https://github.com/MurilloMaia/clipcraft/issues/56) Sign the Windows installer to avoid the SmartScreen warning (needs a certificate) | — | distribution, needs-decision | M |  |
| R56 | [#57](https://github.com/MurilloMaia/clipcraft/issues/57) First CI run: confirm Windows and the x86_64 Linux packages | — | distribution, tests | S |  |
