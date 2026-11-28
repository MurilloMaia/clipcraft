# Screenshots and test hooks

ClipCraft can draw any screen, dialog or state into a PNG and exit, without taking focus and
without touching your real data. Use this to check a UI change, compare before and after, or
make pictures for a pull request.

```bash
cargo build
CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=light CLIPCRAFT_SIZE=900x600 \
  target/debug/clipcraft --screenshot /tmp/history.png
```

- `--screenshot <file.png>` renders the window with sample data, saves the PNG and exits.
  Without it, the app starts normally and stays open. If no picture has come 2 s (or 60
  frames) after asking, the run asks again; with none after 30 s it exits with status 2 and
  `screenshot timed out: …` on stderr instead of hanging (#150).
- `CLIPCRAFT_DATA_DIR=<folder>` points the app at another data folder. Always set it to a
  fresh temporary folder for test runs, so your own history, snippets and settings are never
  read or changed. The tests do this already. Unlike the variables below, this one also works
  without `--screenshot`.
- A `--screenshot` run shows built-in sample data, keeps the sample secrets in memory (never
  in the system keychain) and never checks for updates.

The README pictures in [docs/images/](images/) were made this way, at 2 pixels per point (on
a Retina display; a 1x display gives 1x pictures), so they stay sharp on high-density
screens. The README shows them at half their pixel size with `width` attributes:

| Picture | Variables | Size (points → pixels) |
| --- | --- | --- |
| `history-light.png`, `history-dark.png` | `CLIPCRAFT_THEME=light` or `dark`, `CLIPCRAFT_SELECT=text` | 1100×657 → 2200×1314 (the list ends on a whole row) |
| `snippets.png` | `CLIPCRAFT_THEME=light CLIPCRAFT_START_TAB=snippets` | 1100×680 → 2200×1360 |
| `appearance.png` | `CLIPCRAFT_THEME=dark CLIPCRAFT_START_TAB=settings:appearance` | 1100×680 → 2200×1360 |
| `popup.png` | `CLIPCRAFT_THEME=dark CLIPCRAFT_OPEN_POPUP=1 CLIPCRAFT_SELECT=temp` | 720×480 → 1440×960 |

Shrink them with `oxipng -o 4 --strip safe docs/images/*.png` before committing.

The variables below are read only together with `--screenshot`: without it, every one of them
is ignored, so one left in your environment can't change a normal session (#129). They are all
read through `src/hooks.rs`, and the test
`hooks::tests::every_clipcraft_variable_is_an_option_or_behind_the_screenshot_gate` scans the
source to keep it that way: a `CLIPCRAFT_*` variable read anywhere else fails it, unless it is
a real option listed in `hooks::OPTIONS` (today only `CLIPCRAFT_DATA_DIR`). Every variable must
also be listed on this page.

## Window and look

- `CLIPCRAFT_SIZE=WxH` opens the window at that size in points (e.g. `760x480`; the
  minimum window size still applies).
- `CLIPCRAFT_THEME=system|light|dark|midnight|sepia|forest|high-contrast` picks the theme
  card (the sample data is dark otherwise).
- `CLIPCRAFT_ACCENT=cyan|blue|violet|emerald|amber|rose` picks the accent (Light and Dark).
- `CLIPCRAFT_FX=on|off` turns glow, glass panels and the grid on or off.
- `CLIPCRAFT_DENSITY=compact|comfortable|spacious` sets the density.
- `CLIPCRAFT_SCALE=<factor>` sets Settings → Appearance → Interface size (`0.9`, `1.0`,
  `1.15`, `1.3`).
- `CLIPCRAFT_LANG=pt` shows the interface in Portuguese.
- `CLIPCRAFT_GALLERY=1` draws the components gallery (every control in every state) instead
  of the app.

## Which screen and which state

- `CLIPCRAFT_START_TAB=snippets|secrets|settings:<section>` opens that screen (`general`,
  `appearance`, `popup`, `menu`, `types`, `exclude`, `shortcuts`, `privacy`, `advanced`,
  `about`).
- `CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets` opens History on that filter.
- `CLIPCRAFT_SEARCH=<text>` types it into the screen's search field.
- `CLIPCRAFT_SELECT=text|image|temp|secret|color|link` opens History on the first item of that
  kind.
- `CLIPCRAFT_SELECT_CODE=1` starts History, Snippets and the pop-up on the first item shown
  as code.
- `CLIPCRAFT_DEMO_ITEMS=<n>` adds `n` older plain-text items to the sample history (e.g.
  `10000`, the largest history limit), to check a long History.
- `CLIPCRAFT_EMPTY=1` starts with nothing in History, Snippets or Secrets, to check the empty
  states.
- `CLIPCRAFT_PAUSED=1` starts with saving paused.
- `CLIPCRAFT_PRACTICE=1` starts in practice mode with no tour (docs/specs/tours.md §5.6): the
  practice banner, "Practice mode — sample items only" in the status bar, the Sample badges and
  read-only Settings.
- `CLIPCRAFT_PASTE_BLOCKED=1|open` acts as if macOS has not allowed pasting (no Accessibility
  permission), as after choosing an item without it: the History banner, Settings → General
  (with "Paste automatically" on) and About show the "Not allowed to paste yet" texts (`open`:
  the banner opened by "Fix…").
- `CLIPCRAFT_BANNER=shortcuts|tray` shows the "global shortcuts unavailable" or "tray icon
  couldn't be created" banner.
- `CLIPCRAFT_HISTORY=unreadable|newer` acts as if history.db couldn't be read, or was saved by
  a newer ClipCraft: the History banner with "Start fresh…", the start-up toast, and the
  "History file" group in Settings → Advanced. Nothing is renamed: the sample data has no
  data folder.
- `CLIPCRAFT_TOAST=success|info|error|undo` keeps a sample message of that kind showing.
- `CLIPCRAFT_SHOW_HINTS=1` shows the shortcut badges and the strip, as while ⌘ / Ctrl is held.
- `CLIPCRAFT_TAB=<n>` presses Tab `n` times before the picture is taken, to show the keyboard
  focus ring.
- `CLIPCRAFT_NOW=<unix seconds>|real` sets the clock of the run. Without it, a `--screenshot`
  run is pinned to 24 Nov 2026 20:37 UTC (`hooks::PINNED_NOW`), so the sample data's relative
  times ("32 s ago"), the temporary item's countdown and "Today 20:37" are the same in every
  run, and two pictures of the same screen can be compared byte for byte (`cmp a.png b.png`).
  `real` uses the real clock. The time zone is still the computer's: set `TZ` to compare
  pictures made on another machine. A normal session always uses the real clock (#131).

## Dialogs, pop-overs, the pop-up and the welcome

- `CLIPCRAFT_OPEN_DIALOG=clear|reset|reset-everything|secret|lower|old-items|still-running|change-value|replace-value|set-aside`
  opens that dialog ("Clear history", "Restore factory settings" and its "Everything" step,
  "Save to Secrets" for the selected item when it is text, "Lower the history limit?",
  "Remove old items?", "ClipCraft is still running", "Change value…" and its "Replace the
  saved value?" question, "Set the old history aside and start fresh?", which needs
  `CLIPCRAFT_HISTORY` too).
- `CLIPCRAFT_CHANGE_SECRET=1|confirm` opens "Change value…" on the selected secret, with
  `CLIPCRAFT_START_TAB=secrets` (`confirm`: at its "Replace the saved value?" question).
- `CLIPCRAFT_SHOW_SECRET=1` shows the selected secret's sample value.
- `CLIPCRAFT_OPEN_POPOVER=folder|folder-recording|type-shortcut` opens the Folder pop-over
  (recording its shortcut), or "Type the shortcut" in Settings → Shortcuts.
- `CLIPCRAFT_CONFIRM=delete-folder|delete-snippet|delete-secret` opens that in-place
  question.
- `CLIPCRAFT_OPEN_PICKER=1` opens "Choose apps to exclude".
- `CLIPCRAFT_OPEN_POPUP=1` opens the quick pop-up; `CLIPCRAFT_POPUP_DESC=1` starts it on a
  snippet with its description; `CLIPCRAFT_POPUP_PICTURES=small|medium|large|<points>` sets
  its picture size. `CLIPCRAFT_POPUP_PREVIEW=off` opens it without the preview panel
  (380 × 480).
- `CLIPCRAFT_OPEN_WELCOME=1` opens the welcome, and `CLIPCRAFT_WELCOME_PAGE=1|2|3` picks the
  page.
- `CLIPCRAFT_OPEN_TOUR=<tour>[:<step>]` starts that tour (docs/specs/tours.md §9.1) at that
  step: a 1-based number or the step's key, the first by default. Every earlier step's setup
  runs first, so any step renders on its own; a practice tour enters practice mode before
  them, so none of them touches the real store. The tours are `welcome` (steps `history`,
  `copy-something`, `open-anywhere`, `pick-one`, `pin`, `help`; with `CLIPCRAFT_BANNER=shortcuts`
  step 3 shows its "shortcuts unavailable" words, and with `CLIPCRAFT_PASTE_BLOCKED=1` step 4's
  success line says macOS doesn't let ClipCraft paste), `popup` (`open-popup`, `type-to-find`,
  `snippets-tab`, `paste-or-copy`; steps 2–4 in the pop-up), `history` (`choose-item`,
  `use-it`, `quick-numbers`, `every-key`), `search` (`search`, `letters-in-order`, `one-kind`,
  `clear-it`), `pins` (`pick-reused`, `pin-it`, `all-pins`), `temporary` (`spotted`, `peek`,
  `keep`, `you-decide`), `secrets` (`save-secret`, `your-secrets`, `show-secret`,
  `paste-secret`, `stored-in`), `snippets` (`make-folder`, `add-snippet`, `insert-date`,
  `paste-by-shortcut`, `snippets-anywhere`; step 5 has no shortcut to press without a Snippets
  shortcut), `delete` (`delete-one`, `undo`, `clear-all`, `on-a-schedule`; step 2 deletes a
  sample to have an Undo to show, and step 3 with `CLIPCRAFT_TOUR_PHASE=shown` opens "Clear
  history?"), `detail` (`everything-about-it`, `more-actions`, `code-as-code`, `tidy-it-up`;
  step 2 shown opens the More menu), `pictures` (`pictures-too`, `name-it`, `only-pictures`),
  the Real tours, which run on the app itself and never in practice mode: `privacy`
  (`pause-saving`, `skip-one`, `never-these-apps`, `text-never-saved`), `appearance`
  (`pick-theme`, `pick-accent`, `language`, `bigger-or-calmer`; step 2 is skipped for a theme
  with its own accent), `shortcuts` (`hold-to-see`, `keep-on-screen`, `change-any`), `tray`
  (`close-it`, `bring-it-back`, `quit-for-real`; steps 1 and 2 only with "keep running" on),
  `import-export` (`bring-in`, `take-out`, `history-file`, `before-reset`), `popup-options`
  (`where-it-opens`, `what-it-shows`, `popup-or-window`), `updates` (`new-versions`,
  `your-choice`), `health` (`is-it-working`, `fix-it`, `support-details`), `reset`
  (`a-little-or-a-lot`, `keep-a-copy`, `everything`), `start-fresh` (`couldnt-read`,
  `what-still-works`, `start-fresh`, `getting-it-back`; only with `CLIPCRAFT_HISTORY=unreadable`
  or `newer`, otherwise it doesn't open), `types` (`whats-saved`, `marked-private` on macOS,
  `spot-code`), `order` (`what-comes-first`, `copying-the-same`) and `menu` (`the-icon`,
  `how-much`, `snippets-in-menu`), and the overlay's `demo` (steps `list`,
  `pin`, `more-menu`, `clear-dialog`, `shortcut`, `popup`, `end`), which shows the card beside
  a row, a detail button, an item in the open More menu, a button inside "Clear history?", the
  status bar, the pop-up, and centred with no anchor.
  `CLIPCRAFT_TOUR_PHASE=waiting|done|shown` shows the step in that phase (`waiting` by
  default; `done` draws the success line as if the step's action had come, `shown` is after
  Show me). `CLIPCRAFT_OPEN_TOUR=hub` opens Settings → Help, the tours hub.
  `CLIPCRAFT_OPEN_TOUR=offer:<tour>` shows that tour's offer card (§3.6) on the screen its
  trigger names, as on a new install with offers on and the tour not started. For `welcome`
  it is the "Finish the welcome tour?" card of a welcome tour left unfinished in an earlier
  run (at step 2, or the step `CLIPCRAFT_TOURS=welcome=<n>` sets).
  `CLIPCRAFT_OPEN_TOUR=putback:<tour>` shows the last step of a settings tour (`appearance`,
  `shortcuts`, `popup-options`, `types`, `order`, `menu`) with its put-back card (§4.5), two of
  the tour's own settings changed since it started.
- `CLIPCRAFT_TOURS=<key>=<state>,…` seeds the tours' progress for the hub and the status bar's
  Help dot (docs/specs/tours.md §9.1): `done`, `skipped`, a step number (in progress at that
  step), `new` (a new install: every tour not started shows New) or `updated` (done before the
  tour was rewritten). For example `CLIPCRAFT_TOURS=welcome=3 CLIPCRAFT_OPEN_TOUR=hub`.
- `CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking` shows that update-check state in
  Settings → About and the quiet indicators (the dot on Settings and beside About), with no
  network: a newer 0.5.0 with sample notes, up to date, a check you asked for that failed,
  nothing published yet (404), or a check still running. Use it with
  `CLIPCRAFT_START_TAB=settings:about`.
- `CLIPCRAFT_TEST_RECORD=1` starts with the "Open Secrets" shortcut recorder listening (the
  `record` picture). Should a key combination reach the recorder before the picture is taken,
  it prints what it caught and quits.

## Read only by `cargo test`

These are read by test code alone (`#[cfg(test)]`), never by the app:

- `CLIPCRAFT_TEST_ZONE` and `CLIPCRAFT_TEST_PRINT` are set by the local-dates test for the
  copy of itself it runs in each time zone. Don't set them yourself.
- `CLIPCRAFT_TEST_X11_FRONT` is described under Linux below.

## Linux

- `CLIPCRAFT_TEST_X11_FRONT=<WM_CLASS>` runs the `reads_the_active_window` test against a
  real X server, expecting that window class in front (CI does this under Xvfb with an
  `xterm`). Without it, that test returns at once and checks nothing.

To render Linux screenshots on a Mac, run the build inside Docker under `xvfb-run`; see
[CONTRIBUTING.md](../CONTRIBUTING.md#linux-check-in-docker).
