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
- A debug build refuses to start without `CLIPCRAFT_DATA_DIR`, or with it naming the real data
  folder (symlinks and, on macOS and Windows, letter case are resolved): it prints
  `CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft` to stderr and exits with status 2
  before it opens a file, the keychain, the clipboard or a window (#288). A `--screenshot` run
  needs no data folder (it never opens one), but still may not name the real one.
  `CLIPCRAFT_ALLOW_REAL_DATA=1` lifts the guard for the owner's own debug build; agents and
  contributors never set it. A release build is not guarded. `clipcraft --version` (or `-V`)
  prints `ClipCraft <version>` and exits in every build, starting nothing.
  `apps/clipcraft/tests/data_guard.rs` runs the debug binary with `HOME`, `APPDATA`,
  `LOCALAPPDATA` and `XDG_*` set to a fresh folder and checks both cases create nothing; a test
  that starts the binary does the same.
- A `--screenshot` run shows built-in sample data, keeps the sample secrets in memory (never
  in the system keychain) and never checks for updates. It never starts the control channel
  either (below).
- `--headless` (tests only, #233) starts the app with no window, no clipboard watcher, no
  tray, no hotkeys and an in-memory vault. It loads `CLIPCRAFT_DATA_DIR`, never saves, serves
  the control channel there and waits. It ends with status 0 when a `shutdown` request tells it
  to (only a headless run accepts one), with status 3 when `--headless-timeout <seconds>` (60 by
  default, at most 600) runs out, and with status 1 when the channel cannot be made. The guard
  refuses it in every build without `CLIPCRAFT_DATA_DIR`, or with the real data folder, and
  `CLIPCRAFT_ALLOW_REAL_DATA` does not lift that. Details below, in "Control channel and
  `--headless`".

The README pictures in [docs/images/](../images/) were made this way, at 2 pixels per point (on
a Retina display; a 1x display gives 1x pictures), so they stay sharp on high-density
screens. The README shows them at half their pixel size with `width` attributes:

| Picture | Variables | Size (points → pixels) |
| --- | --- | --- |
| `history-light.png`, `history-dark.png` | `CLIPCRAFT_THEME=light` or `dark`, `CLIPCRAFT_SELECT=text` | 1100×657 → 2200×1314 (the list ends on a whole row) |
| `snippets.png`, `snippets-dark.png` | `CLIPCRAFT_THEME=light` or `dark`, `CLIPCRAFT_START_TAB=snippets` | 1100×680 → 2200×1360 |
| `appearance.png` | `CLIPCRAFT_THEME=dark CLIPCRAFT_START_TAB=settings:appearance` | 1100×680 → 2200×1360 |
| `popup.png`, `popup-light.png` | `CLIPCRAFT_THEME=dark` or `light`, `CLIPCRAFT_OPEN_POPUP=1 CLIPCRAFT_SELECT=temp` | 720×480 → 1440×960 |

A picture is 2x only when the window opens on a Retina display; check the PNG size, and on a
setup with a 1x display first, render on the built-in screen. The Default theme has the Coral
accent unless `CLIPCRAFT_ACCENT` says otherwise.

Shrink them with `oxipng -o 4 --strip safe docs/images/*.png` before committing. The website
shows its own WebP copies of them, and the link-preview card `social-preview.png` is drawn from
`history-dark.png`: after changing a picture, run `site/assets.sh` (and
`python3 scripts/make-social-preview.py` for that one) and commit the results; `site/check.py`
fails when a copy is behind its picture.

The variables below are read only together with `--screenshot`: without it, every one of them
is ignored, so one left in your environment can't change a normal session (#129). They are all
read through `apps/clipcraft/src/hooks.rs`, and the test
`hooks::tests::every_clipcraft_variable_is_an_option_or_behind_the_screenshot_gate` scans the
source to keep it that way: a `CLIPCRAFT_*` variable read anywhere else fails it, unless it is
a real option listed in `hooks::OPTIONS` (today `CLIPCRAFT_DATA_DIR`, `CLIPCRAFT_ALLOW_REAL_DATA` and
`CLIPCRAFT_STARTUP_TIMING`, see "Startup time" below). Every variable must also be listed on this page.

## Window and look

- `CLIPCRAFT_SIZE=WxH` opens the window at that size in points (e.g. `760x480`; the
  minimum window size still applies).
  With `CLIPCRAFT_OPEN_POPUP` the picture is the pop-up's own size: `popup_size()` in points (720 x
  480, or 380 x 480 without the preview) times `CLIPCRAFT_SCALE`, so `CLIPCRAFT_SCALE=1.3` gives
  936 x 624, as the real window is at that interface size (#417). `CLIPCRAFT_SIZE=WxH` still wins
  when given.
- `CLIPCRAFT_THEME=system|light|dark|midnight|sepia|forest|high-contrast` picks the theme
  card (the sample data is dark otherwise).
- `CLIPCRAFT_ACCENT=coral|cyan|blue|violet|emerald|amber|rose` picks the accent (Light and Dark).
- `CLIPCRAFT_FX=on|off` turns glow, glass panels and the grid on or off.
- `CLIPCRAFT_DENSITY=compact|comfortable|spacious` sets the density.
- `CLIPCRAFT_SCALE=<factor>` sets Settings → Appearance → Interface size (`0.9`, `1.0`,
  `1.15`, `1.3`).
- `CLIPCRAFT_LANG=pt|es|de|fr|it|nl|pl|tr|sv|uk|ru|en` shows the interface in that language (the codes of
  `translated_languages!` in `crates/clipcraft-i18n/src/lib.rs`).
- `CLIPCRAFT_GALLERY=1` draws the components gallery (every control in every state) instead
  of the app.

## Which screen and which state

- `CLIPCRAFT_START_TAB=snippets|secrets|settings:<section>` opens that screen (`general`,
  `appearance`, `popup`, `menu`, `shortcuts`, `history`, `types`, `pasting`, `privacy`, `exclude`,
  `aitools`, `data`, `help`, `about`: the fourteen sections of
  [docs/specs/settings-ia.md](../specs/settings-ia.md), where `types` is Content types, `exclude`
  is Exclusions and `data` is Backup & data). `advanced`, a section until 0.13.0, still works and
  opens Backup & data, where its reset went.
- `CLIPCRAFT_FILTER=all|text|images|files|pinned|temporary|secrets` opens History on that filter.
- `CLIPCRAFT_SEARCH=<text>` types it into the screen's search field. A filter (#424) followed by a space becomes a chip, as typed: `CLIPCRAFT_SEARCH="app:Safari 7d "` shows two chips under History's box, or under the pop-up's with `CLIPCRAFT_OPEN_POPUP=1`. The sample items come from Notes, Safari and Terminal; the clock is the pinned one.
- `CLIPCRAFT_MARKS=1` turns on "Show spaces and line breaks at the ends" and adds a link with tracking parameters and texts with blanks at their ends; `CLIPCRAFT_SELECT=marks` selects the first of those.
- `CLIPCRAFT_CJK=1` adds Japanese, Simplified and Traditional Chinese and Korean texts to the history, newest first, to check that the system's fonts draw them (#266).
- `CLIPCRAFT_UPDATED=1` shows the one-time "Updated to …" notice of a first start after an update (#445), which a `--screenshot` run otherwise leaves out.
- `CLIPCRAFT_COLORS=1` adds colours in each spelling, with and without opacity, newest first, and turns on the hex-without-`#` and colour-name spellings; `CLIPCRAFT_SELECT=color` selects the first.
- `CLIPCRAFT_SMART=1` adds a Unix time, an ISO date with an offset, a number, an email address with a name, a file path and a JSON text, newest first (#226); `CLIPCRAFT_SELECT=time|number|email|path|json` selects the first of that kind.
- `CLIPCRAFT_FILES=1` adds a copied file and a copy of three files (#221), newest first; `CLIPCRAFT_SELECT=files` selects the first.
- `CLIPCRAFT_FILE_PREVIEW=1` writes a PDF and a picture into the run's data folder and adds them as two copied files, the picture newest (#461). `CLIPCRAFT_SELECT=files` selects the picture and `CLIPCRAFT_SELECT=pdf` the PDF, and the selected one shows its preview, as after Show preview (a PDF's on macOS and Windows).
- `CLIPCRAFT_SHIFT_DELETES=1` turns on Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it" (#326), so the key lists and Settings → Shortcuts say "Paste and delete" for ⇧⏎.
- `CLIPCRAFT_XML=1` adds a prompt written in custom XML tags, shown as XML code (#381); `CLIPCRAFT_SELECT=xml` selects it.
- `CLIPCRAFT_RICH=1` adds a text that kept HTML and RTF and one that kept HTML only (#220), newest first; `CLIPCRAFT_SELECT=rich` selects the first.
- `CLIPCRAFT_SNIPPET_ITEMS=1` adds two items pasted from the first two sample snippets and one whose snippet no longer exists (#373), newest first; `CLIPCRAFT_SELECT=snippet` selects the first of the pasted ones and `CLIPCRAFT_SELECT=snippet-gone` the plain one.
- `CLIPCRAFT_SELECT=text|image|temp|secret|color|link` opens History on the first item of that
  kind.
- `CLIPCRAFT_PICK=3,1,2` opens Snippets with those rows of the list (counted from 1) picked, in
  that order: the number badges, the "3 snippets selected" panel. With `CLIPCRAFT_OPEN_POPUP=snippets`
  it picks rows of the pop-up's Snippets tab instead.
- `CLIPCRAFT_PICK_HISTORY=3,1,2` opens History with those rows of the list (counted from 1, pinned
  items first) picked, in that order: the number badges and the "3 items selected" panel. With
  `CLIPCRAFT_OPEN_POPUP=history` it picks rows of the pop-up's History tab instead.
- `CLIPCRAFT_PINS=1` pins five more items of the sample history, three of them with a title
  (Build, Thanks, Home address), in the order Build, Order, Thanks, Home address, SELECT.
- `CLIPCRAFT_DRAG_PIN=3,1` opens History with the 3rd pinned row held in a drag, the drop line
  before the 1st (leave the second number out for the end of the pins): the lifted row and the
  line.
- `CLIPCRAFT_OPEN_DIALOG=edit-text` opens "Edit text" for the selected item (use
  `CLIPCRAFT_SELECT=text`).
- `CLIPCRAFT_OPEN_DIALOG=paste-as` opens the "Paste as" chooser (⇧⌘A) for the selected item, and
  `CLIPCRAFT_OPEN_DIALOG=replace-form` the form of "Search and replace…" (#425), empty;
  `replace-form:filled` (a word and its replacement), `replace-form:regex` (a pattern with
  groups) and `replace-form:error` (a pattern that is not valid) show it with a made-up pair. Use
  `CLIPCRAFT_SELECT=text`. The same list is in the More actions menu: `CLIPCRAFT_START_TAB=snippets
  CLIPCRAFT_OPEN_POPOVER=snippet-more:paste-as`.
- `CLIPCRAFT_DRAG=2,4` opens Snippets with the 2nd row held in a drag, the drop line before the
  4th row (leave the second number out for the end of the list): the lifted row and the line.
- `CLIPCRAFT_NESTED=1` adds folders in folders (a folded one too) and snippets in no folder to the
  sample snippets. `CLIPCRAFT_FOLDER=3` opens Snippets on the 3rd folder of the sidebar's list
  (counted from 1; `all` for All snippets).
- `CLIPCRAFT_SELECT_CODE=1` starts History, Snippets and the pop-up on the first item shown
  as code.
- `CLIPCRAFT_DEMO_ITEMS=<n>` adds `n` older plain-text items to the sample history (e.g.
  `10000`, the largest history limit), to check a long History.
- `CLIPCRAFT_EMPTY=1` starts with nothing in History, Snippets or Secrets, to check the empty
  states.
- `CLIPCRAFT_PAUSED=1` starts with saving paused.
- `CLIPCRAFT_AI_SNIPPETS=1` marks the first two sample snippets as made by AI tools (#316), one of
  them edited since, to check the "AI" badge in the Snippets list and "Made by AI" in the editor
  (`CLIPCRAFT_START_TAB=snippets`).
- `CLIPCRAFT_KEPT_FROM_AI=1` keeps the first sample folder away from AI tools (#360); `=duplicate`
  also adds a folder an AI tool made with the same name beside it, with the notice about it under the
  folder's header (and the "AI" mark in the sidebar and the header): its crossed-out
  eye in the sidebar, "Don't share with AI tools" ticked in its options
  (`CLIPCRAFT_OPEN_POPOVER=folder`), and the list under Settings → AI tools
  (`CLIPCRAFT_START_TAB=settings:aitools`).
- `CLIPCRAFT_AI_CONFIRM=1` shows the question an AI tool's change of a snippet puts to the person
  (#316): Deny has the focus, the text changes and the snippet moves to another folder.
  `CLIPCRAFT_AI_CONFIRM=import` shows the question for adding the snippets of a file, and
  `CLIPCRAFT_AI_CONFIRM=delete` the one for deleting history items (#319), and
  `CLIPCRAFT_AI_CONFIRM=create` the one for `snippets_create`, a batch of new snippets (#380).
  `CLIPCRAFT_AI_CONFIRM=batch` shows four changes from one tool as one list (#359), with the
  "Also allow this tool's changes for 10 minutes" checkbox.
  `CLIPCRAFT_AI_CONFIRM=snippets` shows the question for deleting two snippets, `folder` the one
  for deleting a folder with its snippets and sub-folder, and `deletions` three deletions from one
  tool as one list, with no trust checkbox (#362).
- `CLIPCRAFT_AI_TOOLS=on|empty|trust` sets up Settings → AI tools (#314), for
  `CLIPCRAFT_START_TAB=settings:aitools`: `on` turns it on with two paired tools (one with a grant
  that has 1 day 2 hours left, one with 40 minutes left, others Always and Never), a pairing request
  waiting (it asks for three scopes) and four activity entries; `empty` is on with nobody paired,
  no request and no activity; `trust` is `on` with "Claude Desktop" allowed to save snippets and trusted
  for ten minutes (#359). The two tools also show how their file tools find files (#358: one by its app's folders, one with the file window after a refused folder). Without the hook the page shows its default: off. Nothing is
  written: the sample data has no data folder.
- `CLIPCRAFT_AI_GALLERY=found|none|steps:<id>|confirm:<id>|ok:<id>|error:<id>|sent:<id>` draws the gallery of AI apps in Settings → AI tools "Connect an AI tool" (#370), for `CLIPCRAFT_START_TAB=settings:aitools` (and `CLIPCRAFT_SETTINGS_SCROLL=<points>` to reach it). A `--screenshot` run never looks at the machine, never starts a program and never opens a link: the apps found are samples and the path of `clipcraft-cli` is a fixed one, so a picture is the same everywhere and shows no home folder. `found` (also what a run without the hook shows) has Claude Code, Grok Build and Zed under "On this computer"; `none` finds nothing (the empty line). The other values also open the dialog of the app with that catalogue id (`claude-code`, `claude-desktop`, `cline`, `codex`, `copilot-cli`, `devin-desktop`, `gemini-cli`, `goose`, `cursor` (Grok Build), `lm-studio`, `opencode`, `vscode`, `zed`, `other`) at a view: `steps` (its steps), `confirm` (the question with the full program and each argument), `ok` or `error` (a command that finished, with the program's sample output; for a CLI that was found, `claude-code`), `sent` (the app's own link was opened). With `CLIPCRAFT_AI_TOOLS=on` the two sample paired tools show their "Paired" mark.
- `CLIPCRAFT_RULES=on|all` fills the one list of text rules (#360, #367) for `CLIPCRAFT_START_TAB=settings:privacy` (Text rules; Exclusions has only apps and "Skip one copy"): `on` has CPF and IBAN (AI only), a rule of your own ("Order IDs", sensitive), the Passwords check switched off, and three "Don't save" rules (the 6-digit preset, a word, a pattern); `all` adds a rule this build can't read, one whose pattern doesn't compile, and a "Don't save" pattern that doesn't compile. Without it the list shows its defaults. Nothing is written.
- `CLIPCRAFT_COUNTRY=<code>|none` sets the country that orders the rule catalogue (#369: the person's country first, then Global, then the rest) in a `--screenshot` run, instead of the system's, so two machines draw the same picture. Unset, it is Brazil for `CLIPCRAFT_LANG=pt` and none otherwise.
- `CLIPCRAFT_OPEN_DIALOG=rules-search|rules-tags|rules-try` open the catalogue of the Text rules list (#369) with the words "tax brazil" ("fiscal brasil" in Portuguese) typed (the first row selected), with the tags Brazil and Tax ID chosen, or in "Try a text" with a made-up text that two rules find.
- `CLIPCRAFT_OPEN_DIALOG=rules-catalogue|rules-form|rules-test` open the catalogue, the form for a new rule (filled with a pattern that matches too much, to show the warning) or "Test a text" (opened, with a text in it) of the Text rules list (#360). The `ignore-catalogue|ignore-form|ignore-test` names from when Exclusions had a list of its own still work and open the same list (the test text is a 6-digit code).
- `CLIPCRAFT_FOLDERS_ELSEWHERE=1` sets the backup folder and the screenshot folder to sample paths with no bookmark, as if picked in the website edition (#512), and turns on "Add screenshots saved as files". In a build with `--features app-store`, Settings → Backup & data and the screenshot folder in Settings → Types then say the folder has to be picked again there; other builds show the paths as usual.
- `CLIPCRAFT_SETTINGS_SCROLL=<points>` starts the Settings page that many points down, to picture a part below the first screen. A value past the end of the page is kept at its last position (the page is measured on the first frame; #417), so a large number such as `9999` always shows the foot of a page. `CLIPCRAFT_OPEN_DIALOG=rules-test` (and `ignore-test`) opens the Text rules list's "Test a text" part, which is in the middle of Privacy & secrets, not at its top: with `CLIPCRAFT_START_TAB=settings:privacy` and `CLIPCRAFT_SIZE=900x600` use `CLIPCRAFT_SETTINGS_SCROLL=800` (the page's top, scroll 0, shows nothing of it; other sizes need another value).
- `CLIPCRAFT_KEYMAP=changed|listening|blocked|clash|advice|restore` shows Settings → Shortcuts
  (`CLIPCRAFT_START_TAB=settings:shortcuts`) with a few shortcuts changed (Open history, Pause, Go
  to tab 1 and Clear history without a key; #366). `listening` also has the box under Pause
  recording; `blocked` has it refusing ⌘V (Ctrl+V); `clash` has the question for giving Pause's
  keys to Open settings; `advice` the warning for a key the system uses (⌘H, Alt+Space or Alt+F2,
  by system); `restore` the question *Restore defaults…* asks. Nothing is written. Add
  `CLIPCRAFT_SIZE=900x1100` to see the groups.
- `CLIPCRAFT_AUTO_BACKUP=on|failed` turns on Settings → Backup & data → Automatic backups
  (#328), for `CLIPCRAFT_START_TAB=settings:data`: `on` is weekly, keep 5, everything ticked, with
  the last one two days ago; `failed` is the same with the last attempt failed. Without the hook
  the page shows its default: off. Nothing is written.
- `CLIPCRAFT_PASTE_BLOCKED=1|open` acts as if macOS has not allowed pasting (no permission to
  paste), as after choosing an item without it: the History banner, Settings → Pasting
  (with "Paste automatically" on) and About show the "Not allowed to paste yet" texts (`open`:
  the banner opened by "Fix…").
- `CLIPCRAFT_QUEUE=1` starts "Paste one by one" with the first five History items and moves to the
  second, so the indicator reads "2 of 5" (drawn over the window; the real one is a window of its
  own).
- `CLIPCRAFT_SPLASH=1` draws the splash screen's window (#294) in the middle of the main window,
  as it looks over the app; `CLIPCRAFT_SPLASH=opaque` draws the square card Linux gets. The real
  splash is a window of its own, shown only for a start that takes 300 ms or more by hand, so
  a picture needs this hook.
- `CLIPCRAFT_BANNER=shortcuts|tray` shows the "global shortcuts unavailable" or "tray icon
  couldn't be created" banner.
- `CLIPCRAFT_HISTORY=unreadable|newer` acts as if history.db couldn't be read, or was saved by
  a newer ClipCraft: the History banner with "Start fresh…", the start-up toast, and the
  "History file" group in Settings → Backup & data. Nothing is renamed: the sample data has no
  data folder.
- `CLIPCRAFT_TOAST=success|info|error|undo` keeps a sample message of that kind showing; `temporary` shows the message of "In ClipCraft" for a sample card number (#364).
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

- `CLIPCRAFT_OPEN_DIALOG=clear|reset|reset-everything|secret|lower|old-items|still-running|change-value|replace-value|set-aside|restore|import|unrecognized|clipy-settings`
  opens that dialog ("Clear history", "Restore factory settings" and its "Everything" step,
  "Save to Secrets" for the selected item when it is text, "Lower the history limit?",
  "Remove old items?", "ClipCraft is still running", "Change value…" and its "Replace the
  saved value?" question, "Set the old history aside and start fresh?", which needs
  `CLIPCRAFT_HISTORY` too). `restore` and `import` open Settings → Backup & data's preview of a
  made-up backup and of a made-up Maccy history; `unrecognized` opens "ClipCraft couldn't recognise this file"; `clipy-settings` opens
  "Bring Clipy's settings over" with made-up settings (it never reads Clipy's file; Settings →
  Backup & data shows the button that opens it only on macOS when
  `Library/Preferences/com.clipy-app.Clipy.plist` exists in `HOME`, so point `HOME` at a
  temporary folder, never the real one); `CLIPCRAFT_START_TAB=settings:data` shows the section.
- `CLIPCRAFT_CHANGE_SECRET=1|confirm` opens "Change value…" on the selected secret, with
  `CLIPCRAFT_START_TAB=secrets` (`confirm`: at its "Replace the saved value?" question).
- `CLIPCRAFT_SHOW_SECRET=1` shows the selected secret's sample value.
- `CLIPCRAFT_OPEN_POPOVER=folder|folder-recording|type-shortcut|language` opens the Folder pop-over
  (recording its shortcut), or "Type the shortcut" in Settings → Shortcuts.
  `CLIPCRAFT_OPEN_POPOVER=insert` opens the Insert picker of the snippet's text and
  `insert-help` its "?" reference (#403), for `CLIPCRAFT_START_TAB=snippets` (a text snippet; try
  `CLIPCRAFT_SELECT_CODE=1` for a code one); with `CLIPCRAFT_TAB=<n>` the first row shows its focus.
  `CLIPCRAFT_OPEN_POPOVER=autocomplete` puts a `{` at the end of the snippet's text, with the caret
  after it, and opens the list of placeholders that typing it offers (#408); `autocomplete:da` types
  "da" after the brace, which filters the list. Plain text only: with `CLIPCRAFT_SELECT_CODE=1` the
  list stays off. The text is changed in the sample data only.
  `CLIPCRAFT_OPEN_POPOVER=snippet-more` opens the More actions menu (`···`) of the selected snippet
  (Paste as, Duplicate, Move to folder; #417), for `CLIPCRAFT_START_TAB=snippets`;
  `snippet-more:paste-as` and `snippet-more:folder` also open that submenu.
  `CLIPCRAFT_OPEN_POPOVER=language` opens the language drop-down's menu with its search field
  (Settings → Appearance with `CLIPCRAFT_START_TAB=settings:appearance`, or the welcome with
  `CLIPCRAFT_OPEN_WELCOME=1`); `language:ger` also types "ger" in the search.
- `CLIPCRAFT_CONFIRM=delete-folder|delete-snippet|delete-secret` opens that in-place
  question.
- `CLIPCRAFT_OPEN_PICKER=1` opens "Choose apps to exclude".
- `CLIPCRAFT_OPEN_TRAY_ICON_STYLE=1` opens the menu-bar icon style drop-down in Settings → Menu bar.
- `CLIPCRAFT_OPEN_POPUP=1` opens the quick pop-up (`=snippets` on its Snippets tab, `=symbols` on
  the Symbols tab, #428; there `CLIPCRAFT_SYMBOLS=<group>` picks the group: `smileys`, `animals`,
  `food`, `travel`, `activities`, `objects`, `signs`, `arrows`, `math`, `currency`, `marks`,
  `shapes`, `keys`, `greek`, or `recent`, which also seeds a few recent characters, and
  `CLIPCRAFT_SEARCH=<text>` types a search); `CLIPCRAFT_POPUP_DESC=1` starts it on a
  snippet with its description; `CLIPCRAFT_POPUP_PICTURES=small|medium|large|<points>` sets
  its picture size. `CLIPCRAFT_POPUP_PREVIEW=off` opens it without the preview panel
  (380 × 480).
- `CLIPCRAFT_OPEN_WELCOME=1` opens the welcome, and `CLIPCRAFT_WELCOME_PAGE=1|2|3` picks the
  page.
- `CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking` shows that update-check state in
  Settings → About and the quiet indicators (the dot on Settings and beside About), with no
  network: a newer 0.5.0 with sample notes, up to date, a check you asked for that failed,
  nothing published yet (404), or a check still running. Use it with
  `CLIPCRAFT_START_TAB=settings:about`. `CLIPCRAFT_UPDATE=downloading|verifying|ready|manual|install-failed|cancelled`
  shows the same newer version with "Download and install" (#75) at that point: a download
  part way, checking it, ready to restart, handed to the person (the `.deb` on Linux, a
  read-only Applications folder elsewhere), a checksum mismatch, or cancelled. Nothing is
  downloaded.
- `CLIPCRAFT_TEST_RECORD=1` starts with the "Open Secrets" shortcut recorder listening (the
  `record` picture). Should a key combination reach the recorder before the picture is taken,
  it prints what it caught and quits.

## Tours and practice mode

The in-app tours (docs/specs/tours.md §9.1, ARCHITECTURE.md "In-app tours") have their own
hooks. Like every hook here they work only with `--screenshot`, on the sample data: a
practice tour enters practice mode on a second sample store, and a Real tour acts on the
first one, so no tour hook ever reads or writes your data folder.

- `CLIPCRAFT_OPEN_TOUR=<tour>[:<step>]` starts that tour at that step: a 1-based number or the
  step's key, the first step by default. Every earlier step's setup runs first, in order, so
  any step renders on its own. A practice tour enters practice mode before those setups, so
  none of them touches the real store. An unknown tour or step prints
  `CLIPCRAFT_OPEN_TOUR: no tour "…"` or `… has no step "…"` on stderr, and the picture shows
  the app without a tour. The tours and their steps, in order:

  | Tour | Kind | Steps |
  | --- | --- | --- |
  | `welcome` | practice | `history`, `copy-something`, `open-anywhere`, `pick-one`, `pin`, `help` |
  | `popup` | practice | `open-popup`, `type-to-find`, `snippets-tab`, `paste-or-copy` |
  | `history` | practice | `choose-item`, `use-it`, `quick-numbers`, `every-key` |
  | `search` | practice | `search`, `letters-in-order`, `one-kind`, `clear-it` |
  | `pins` | practice | `pick-reused`, `pin-it`, `all-pins` |
  | `temporary` | practice | `spotted`, `peek`, `keep`, `you-decide` |
  | `secrets` | practice | `save-secret`, `your-secrets`, `show-secret`, `paste-secret`, `stored-in` |
  | `snippets` | practice | `make-folder`, `add-snippet`, `insert-date`, `paste-by-shortcut`, `snippets-anywhere` |
  | `delete` | practice | `delete-one`, `undo`, `clear-all`, `on-a-schedule` |
  | `detail` | practice | `everything-about-it`, `more-actions`, `paste-another-way`, `code-as-code`, `tidy-it-up` |
  | `pictures` | practice | `pictures-too`, `name-it`, `only-pictures` |
  | `files` | practice | `files-too`, `find-them`, `only-files` |
  | `privacy` | real | `pause-saving`, `skip-one`, `never-these-apps`, `text-never-saved`, `hide-from-sharing` |
  | `ai-tools` | real, look only | `off-until-you-say`, `connect-a-tool`, `stays-private`, `what-it-may-do`, `activity` |
  | `appearance` | real, settings | `pick-theme`, `pick-accent`, `language`, `bigger-or-calmer` |
  | `shortcuts` | real, settings | `hold-to-see`, `keep-on-screen`, `change-any` |
  | `tray` | real | `close-it`, `bring-it-back`, `quit-for-real` |
  | `import-export` | real, look only | `from-another-app`, `bring-in`, `take-out`, `history-file`, `before-reset` |
  | `backups` | real, look only | `back-up-now`, `automatic`, `restore`, `storage` |
  | `popup-options` | real, settings | `where-it-opens`, `what-it-shows`, `popup-or-window` |
  | `updates` | real | `new-versions`, `your-choice` |
  | `health` | real | `is-it-working`, `fix-it`, `support-details` |
  | `reset` | real, look only | `a-little-or-a-lot`, `keep-a-copy`, `everything` |
  | `start-fresh` | real, look only | `couldnt-read`, `what-still-works`, `start-fresh`, `getting-it-back` |
  | `types` | real, settings | `whats-saved`, `marked-private`, `spot-code` |
  | `order` | real, settings | `what-comes-first`, `copying-the-same` |
  | `menu` | real, settings | `the-icon`, `how-much`, `snippets-in-menu` |
  | `demo` | the overlay's own | `list`, `pin`, `more-menu`, `clear-dialog`, `shortcut`, `popup`, `end` |

  Steps that depend on the state or the system:

  - `welcome`: with `CLIPCRAFT_BANNER=shortcuts`, step 3 shows its "shortcuts unavailable"
    words; with `CLIPCRAFT_PASTE_BLOCKED=1`, step 4's success line says macOS doesn't let
    ClipCraft paste.
  - `popup`: steps 2–4 are in the pop-up. Add `CLIPCRAFT_POPUP_PREVIEW=off` for the narrow
    pop-up (380 × 480), which always docks the card.
  - `snippets`: step 5 has no shortcut to press while no Snippets shortcut is set.
  - `delete`: step 2 deletes a sample to have an Undo to show, and step 3 with
    `CLIPCRAFT_TOUR_PHASE=shown` opens "Clear history?". `detail`: step 2 shown opens the
    More menu.
  - `appearance`: step 2 is passed over for a theme with its own accent. `tray`: steps 1 and
    2 only with "keep running" on. `types`: `marked-private` is macOS only.
  - `start-fresh` opens only with `CLIPCRAFT_HISTORY=unreadable` or `newer`. Otherwise stderr
    says `tour start-fresh: not shown in this state` and no tour is shown.
  - `demo` is never offered or listed. It shows the card beside a row, a detail button, an
    item in the open More menu, a button inside "Clear history?", the status bar, the pop-up,
    and centred with no anchor.

- `CLIPCRAFT_TOUR_PHASE=waiting|done|shown` shows the step in that phase: `waiting` (the
  default), `done` (the success line, as if the step's action had come) or `shown` (after
  Show me).
- `CLIPCRAFT_OPEN_TOUR=hub` opens Settings → Help, the tours hub.
- `scripts/tour-video.sh <tour> [out.mp4]` makes a short video of one tour from these hooks:
  every step as it waits and, when the screen changes, as it is after Show me, joined by
  FFmpeg with a cross-fade. `TOUR_LANG`, `TOUR_THEME` and `TOUR_SIZE` choose the language, the
  theme and the window; `--list` prints the table above. It runs on sample data in a temporary
  folder, and the video is not committed.
- `CLIPCRAFT_OPEN_TOUR=offer:<tour>` shows that tour's offer (§3.6) as on a new install with
  offers on and the tour not started: the card on the screen its trigger names for `popup`,
  `temporary`, `secrets`, `snippets`, `pictures` and `appearance`; "Show me how it works" in
  "ClipCraft is still running" for `tray`; "What happened?" on the Start fresh banner for
  `start-fresh` (with `CLIPCRAFT_HISTORY=unreadable`). For `welcome` it is the "Finish the
  welcome tour?" card of a welcome tour left unfinished in an earlier run, at step 2 or the
  step `CLIPCRAFT_TOURS=welcome=<n>` sets. The other tours have no offer of their own, so the
  picture shows whatever offer the screen would make anyway (on History, the `temporary`
  card).
- `CLIPCRAFT_OPEN_TOUR=putback:<tour>` shows the last step of a settings tour (`appearance`,
  `shortcuts`, `popup-options`, `types`, `order`, `menu`) with its put-back card (§4.5), two of
  the tour's own settings changed since it started. Any other tour prints
  `CLIPCRAFT_OPEN_TOUR: "<tour>" changes no settings`.
- `CLIPCRAFT_TOURS=<key>=<state>,…` seeds the tours' progress for the hub and the status bar's
  Help dot: `done`, `skipped`, a step number (in progress at that step), `new` (a new install:
  every tour not started shows New) or `updated` (done before the tour was rewritten). A part
  it can't read is printed as `CLIPCRAFT_TOURS: can't read "…"`. For example
  `CLIPCRAFT_TOURS=welcome=3,pins=done,search=skipped,popup=updated CLIPCRAFT_OPEN_TOUR=hub`.
- `CLIPCRAFT_PRACTICE=1` starts in practice mode with no tour (§5.6): the practice banner,
  "Practice mode — sample items only" in the status bar, the Sample badges, and read-only
  Settings (with `CLIPCRAFT_START_TAB=settings:<section>`).
- `CLIPCRAFT_POPUP_PREVIEW=off` (also listed with the pop-up above) turns the pop-up's
  preview off, for the narrow pop-up steps.

### Rendering any step

```bash
cargo build
# One step, after its action, in Light:
CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=light CLIPCRAFT_SIZE=1100x680 \
  CLIPCRAFT_OPEN_TOUR=pins:2 CLIPCRAFT_TOUR_PHASE=done \
  target/debug/clipcraft --screenshot "$TMPDIR/tour-pins-2-done.png"

# The same step by key, in Portuguese, in the narrow window (the icon rail):
CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_LANG=pt CLIPCRAFT_SIZE=760x480 \
  CLIPCRAFT_OPEN_TOUR=pins:pin-it target/debug/clipcraft --screenshot "$TMPDIR/tour-pins-2-pt.png"

# Every step of one tour, in Light and Dark:
for theme in light dark; do
  for step in pick-theme pick-accent language bigger-or-calmer; do
    CLIPCRAFT_DATA_DIR=$(mktemp -d) CLIPCRAFT_THEME=$theme CLIPCRAFT_SIZE=1100x680 \
      CLIPCRAFT_OPEN_TOUR=appearance:$step \
      target/debug/clipcraft --screenshot "$TMPDIR/tour-appearance-$step-$theme.png"
  done
done
```

The window size is `CLIPCRAFT_SIZE`; there is no `CLIPCRAFT_WINDOW_SIZE`, and a variable the
app doesn't read is silently ignored. The test `tour_keys_are_stable` in
`apps/clipcraft/src/tour_catalogue/tests/batch_a.rs` lists every tour's step keys, as the table above does. A step waits
up to half a second for its anchor to scroll into view, so `tour …: step … has none of its
anchors on screen` on stderr means the anchor really is missing: worth a look, except after
Show me on the four steps whose anchor goes away then (`GONE_ONCE_SHOWN` in the tests; the
card shows centred).

The geometry of every step (card inside the window and off its anchor and the toasts, no
content wider than the card, the ring whole, no warning) is checked in `cargo test` by the
`every_<tour>_step_anchor_is_drawn` tests, in both languages, both window sizes, the pop-up
with and without its preview, and every phase. Run those first; render to look at what they
can't judge. docs/specs/tours.md §12 lists what the T11 audit looked at.

### How the data-safety tests work

These run in `cargo test` with no window (headless `egui::Context` and `ShelfApp`). They never
use your data folder or the system keychain.

- **A real store to protect.** `real_store(name)` (in `practice.rs` and `tour_catalogue/tests/`
  tests) loads a `Store` from a fresh temporary folder, gives it a memory vault, adds text
  items (one pinned), a picture, the starter snippet folders and a secret, turns on the
  settings that would wipe the clipboard, and saves it. The test then records the folder's files byte for byte
  (`files`) and the store in memory, secret values included (`snapshot`, `data`).
- **Run the tour.** The test starts the tour as the app does (`start_tour`), and walks it
  through the state machine: once doing each step with its real key or click (Save to
  Secrets, a new folder, a deletion, Clear everything included), once with Show me, with Back
  and Next along the way. At every step it asserts that practice mode is on, that `store` is
  not the real `Arc`, and that the practice vault is a memory vault of its own.
- **Check nothing leaked.** After leaving, it saves the real store and asserts the files are
  the same byte for byte, the store in memory is the same (only the tour's own progress in
  `settings.tours` may change), and counters stayed at 0: `ClipboardState::writes` (every
  clipboard write and clear), `snippets_ui::FILE_DIALOGS` (every file dialog asked for) and
  `app::UPDATE_CHECKS`.
- **The tests:** `practice_mode_leaves_real_data_byte_for_byte` (and a real copy mid-tour
  lands in the real history), one `the_whole_<tour>_tour_leaves_real_data_and_the_clipboard_alone`
  per practice tour, `the_hook_replays_batch_a_setups_in_practice_mode` (and `…_batch_b_…`)
  and `the_hook_replays_batch_c_setups_without_touching_data` for `CLIPCRAFT_OPEN_TOUR`, `the_look_only_tours_never_touch_data`,
  `a_tours_own_code_cannot_reset_set_aside_import_export_or_check`,
  `put_back_restores_only_the_tours_own_settings_byte_for_byte`,
  `undo_never_crosses_the_swap`, `practice_ids_never_meet_real_ids`,
  `every_switch_resets_item_state`, `practice_mode_never_writes_the_clipboard`,
  `egui_copy_never_reaches_the_clipboard_in_practice`,
  `practice_items_expire_without_touching_the_clipboard`,
  `quitting_mid_tour_saves_the_real_store` and `hotkeys_and_tray_use_the_real_store`.
- **The source scan.** `guarded_calls_stay_guarded` fails on any call that reaches outside
  the window (clipboard, files, browser, keychain, login item, factory reset) in a function
  that neither checks `practising()` first nor is listed with a reason. ARCHITECTURE.md
  ("The guard scan, and adding a guarded call") says how to add one.

Run them alone with `cargo test --locked practice` or `cargo test --locked tour`.

## Control channel and `--headless`

The running app serves a small channel for scripts (#233): a Unix domain socket,
`control.sock` in the data folder (the folder 0700, the socket 0600), on macOS and Linux, and a
named pipe for the current user on Windows (its name has a random part and is written to
`control.pipe` in the data folder). `clipcraft-cli` is the client. The protocol, its framing and the
authorization point are the `clipcraft-bridge` crate; the app's half is `apps/clipcraft/src/control.rs`.

- It runs whenever the real app does, never in a `--screenshot` run. A `--headless` run serves
  the same protocol with its own executor (`headless.rs`), over the store alone: `show` only
  answers, and `copy` keeps the temporary item and says `clipboard: false` (it never touches
  the system clipboard).
- Most tests are in one process: `clipcraft-bridge` (messages, framing, the authorizer, a call
  against a server over buffers), `control.rs` (the commands against a `Store`, the window's side
  against `test_app`, a real socket in a temporary folder with its modes) and `clipcraft-cli`
  (arguments, output, the guard). The decoder is fuzzed: `crates/clipcraft-bridge/fuzz`, target
  `decode`.
- `apps/clipcraft-cli/tests/headless.rs` starts the real app with `--headless` and drives every
  command through the real `clipcraft-cli` binary, with `CLIPCRAFT_DATA_DIR`, `HOME`, `APPDATA`,
  `LOCALAPPDATA` and the `XDG_*` folders in a fresh temporary folder. It builds the app itself
  when `cargo test -p clipcraft-cli` runs alone, ends the app it started (never one it did not),
  and checks the exit statuses (0, 1, 2, 64), that `status` counts hide temporary items, and the
  modes of the folder and the socket.
- MCP (#315): `ai_bridge/tests/mod.rs` runs every command and every grant decision (off, not
  paired, never, expired, a wrong token, removed) through the real authorizer and executor, with
  the activity log checked for rows and for the absence of content. `apps/clipcraft-cli/src/mcp/tests.rs`
  drives the MCP server with raw JSON-RPC over an in-memory stream against a fake app (the tool
  list and its schemas, every output checked against its output schema, pairing, stale tokens,
  "Open ClipCraft"). `apps/clipcraft-cli/tests/mcp.rs` is the two-process test: a headless app, the
  real `clipcraft-cli mcp`, a pairing approved with the test-only `test_approve` command, the
  token file's mode, the log, and that standard output holds only JSON-RPC.
- `test_approve` approves every waiting pairing request. It exists only in a `--headless` run:
  the authorizer refuses it everywhere else and the app's own executor does not implement it
  (both are tested). A headless run reads its data folder only, so a test that needs AI tools on
  or snippets writes `settings.json` (`{"ai_tools":{"enabled":true}}`) and `snippets/<Folder>.json`
  before starting it. There is no clipboard in a headless run, so `{clipboard}` stays as written
  there.
- Snippet writes (#316): `ai_bridge/tests/write.rs` runs every write tool through the real
  authorizer and the headless executor (grants, the question and its three answers, limits, Undo,
  the log), `ai_confirm_ui.rs` drives the question's dialog by keyboard and by AccessKit, and
  `tests/mcp.rs` has a second two-process test for them. `test_confirm` answers every waiting
  question an AI tool's call put to the person (a change of a snippet, an import), yes or no; like `test_approve` it exists only in a
  `--headless` run (a headless run has no window to ask in, so without it the question times out
  after `ConfirmQueue::wait`, 30 s, as a no). The file-format tests are in
  `crates/clipcraft-snippets/src/files/tests.rs`, with fixtures in `src/files/testdata/`.
- History reads (#317): `ai_bridge/history/tests.rs` (what may leave, item by item, the search
  modes and its time budget, paging past hidden items, the log) and `mcp/tests/history.rs` (the two
  tools and the resource `clipcraft://history/recent`), with a two-process test in `tests/mcp.rs`.
- The clipboard tools (#318): `ai_bridge/tests/clipboard.rs` (grants, one answer for every item
  that may not be shared, limits, the log), `ai_clipboard.rs` (the window's half against the real
  app, and the source test that no call of these tools can reach a key press), `mcp/tests/clipboard.rs`
  and a two-process test.
- Files and tidy-up (#319): `ai_bridge/tests/file.rs` (export, the import plan and its question,
  `cleanup_plan`, `history_delete`), `mcp/roots.rs` (every path rule), `mcp/tests/files.rs` and a
  two-process test that exports and imports only inside the two roots. A headless run has no
  window and so no Undo: `history_delete` answers `unsupported` there.
- The tool arguments are fuzzed: `apps/clipcraft-cli/fuzz`, target `tool_args`; the bridge's
  `decode` seeds include the MCP methods and `auth`; and the history search an AI tool types is
  fuzzed against a store with hidden items: `fuzz/`, target `history_search`.
- To try it by hand:

  ```bash
  export CLIPCRAFT_DATA_DIR=$(mktemp -d)
  target/debug/clipcraft --headless --headless-timeout 120 &
  target/debug/clipcraft-cli status
  target/debug/clipcraft-cli pause
  ```

  A debug `clipcraft-cli` refuses to run without `CLIPCRAFT_DATA_DIR`, or with the real folder,
  as the app does, so a test run can never pause or clear your own ClipCraft.

## Which tests run where

`cargo test --locked` from the repository root runs every workspace member: the app's tests
(`apps/clipcraft`), those of `clipcraft-cli` (`apps/clipcraft-cli`, with its two-process tests in `tests/`),
and those of `crates/clipcraft-color`, `-text`, `-model`, `-import`, `-update` and `-bridge` (which also run their fuzz seeds, as `clipcraft-cli` does),
`clipcraft-selection`, `clipcraft-snippets`, `clipcraft-search` and `clipcraft-i18n`, which need no window. One member alone: `cargo test --locked -p clipcraft-text`.
Tests that read repository files (`docs/dev/testing.md`, `crates/clipcraft-i18n/locales/`, `crates/clipcraft-i18n/i18n/template.yml`,
`fuzz/corpus/`, `scripts/package-macos.sh`) find them from the app's folder as `../../<path>`.

### Where a test goes

One layout for every crate. The tests of a module `foo.rs` are in `foo/tests.rs`, declared at
the end of `foo.rs`:

```rust
#[cfg(test)]
mod tests;
```

`tests` is still a child of `foo`, so `use super::*` reaches its private items. When that file
grows, it becomes a folder: `foo/tests/mod.rs` and one `foo/tests/<topic>.rs` per subject (as in
`tour_catalogue/tests/`). A test that starts a binary (the two-process tests, the data guard)
is in the crate's own `tests/`, and fixtures are in a `testdata/` beside the code.

Tools match these names: CodeQL leaves `**/tests.rs`, `**/tests/**` and `**/testdata/**` out of
its analysis (`.github/codeql/codeql-config.yml`), so an assertion message that prints test data
raises no alert.

No test is inline: the `no-inline-test-module` rule of ast-grep (`docs/dev/lint.md`) reports a
`mod name { … }` that carries `#[cfg(test)]`, so a new test goes to `tests.rs` or `tests/` as above
([#407](https://github.com/MurilloMaia/clipcraft/issues/407) moved the older ones). When a module has
several test modules, `foo/tests/mod.rs` declares one file per topic and a topic file reaches the
module with `super::super::`.

### Draft pull requests

Every workflow that runs on pull requests skips a draft: its jobs show as skipped and nothing
is built or tested. "Ready for review" starts the run (the `ready_for_review` event), and from
then on every push runs it as usual. Turning a pull request back into a draft starts nothing
and leaves the last results in place; the next push is skipped again. Pushes to `main`, the
scheduled runs and manual runs (`workflow_dispatch`) are not affected, so a manual run still
works for a draft's branch where a workflow allows it. On a draft the skipped test job shows
under its unexpanded name, `Build and test (${{ matrix.os }})`; the per-system checks that
`main` requires appear once the pull request is ready.

### What CI runs, and when

The rule (#347): each tree is tested once, in its pull request. What runs after the merge
reuses that result instead of building and testing the same files again.

| When | What runs |
|---|---|
| Pull request that changes code | `CI` (formatting, cargo-deny, minimum Rust, build, clippy and tests on Linux and Windows, the CI scripts' tests), `ast-grep`, CodeQL (Rust and the workflows). The fuzz crates the change reaches, the keyring check and the macOS job run only when their files changed (below). |
| Docs-only pull request | The same required checks, which report success without building; CodeQL analyses only the workflows. No fuzzing, keyring check or macOS job. |
| Draft pull request | Nothing ([Draft pull requests](#draft-pull-requests)). |
| Push to `main`, tree already tested | The installers (Windows and Linux from `ci.yml`, the `.dmg` from `macos.yml`), CodeQL for the workflows, `ast-grep`, Scorecard, and a build for the cache when the cache has no entry for the new manifests. No formatting check, cargo-deny, clippy, tests, fuzzing, CodeQL for Rust, keyring check or macOS tests. |
| Push to `main`, anything else | Everything `CI`, CodeQL and `macos.yml` ran before, and the installers. |
| Docs-only push to `main` | The required jobs report success without building; CodeQL analyses only the workflows. |
| Weekly | Every fuzz target (Wednesday), CodeQL for Rust and the workflows (Thursday), the keyring check (Tuesday), macOS build, tests and `.dmg` (Monday), Scorecard, the advisories check. |
| By hand (`workflow_dispatch`) | The whole workflow, nothing skipped. |
| Push to `main` that changes `version` (the release commit) | The usual checks, but no unsigned installers: `release.yml` builds, signs and attests them once and drafts the release (the owner approves the `release` environment). |
| Tag `v<version>` | `publish.yml` only: it checks that the tag, the draft release's commit and `version` agree, and publishes the draft. It builds nothing. |

**"Already tested"** is decided by `scripts/ci-tree-tested.sh` in the first job of `ci.yml`,
`codeql.yml` and `macos.yml`, with the run's read-only token. It answers yes only when all of
this holds:

1. exactly one merged pull request into `main` has the pushed commit as its squash commit;
2. the commit has one parent and that parent is an ancestor of the pull request's head, so
   the pull request was up to date and what its checks built (GitHub tests the merge of the
   head with `main`) was the head's own tree;
3. the commit's tree is the head's tree (the same tree SHA);
4. on the head, the newest run of every required check (`scripts/ci-required-checks.txt`, the
   list in the `main` ruleset) ended in success. CodeQL also asks for "Analyze (rust)";
5. on the head, the newest run of the marker "Tested tree is the head's (main)" passed. `ci.yml`
   reports it (job `head-tree`, not a required check) only on a pull request into `main`
   whose run tested the head's own tree, and skips it otherwise. Without it, a run made while
   the pull request was behind `main`, or had another base (a pull request opened against
   another branch and then retargeted to `main`, which starts no new run), would count for a
   tree it did not build.

Anything else runs everything, as before: a pull request that was behind `main` when it was
merged, a commit pushed straight to `main`, a check that did not pass, a request to GitHub
that failed. So the saving depends on merging pull requests that are up to date with `main`
(merge `main` into the branch first, or turn on "Require branches to be up to date before
merging" in the ruleset). The job log says which answer it got and why.

What a tested push still does, and why:

- **The installers**, on every push to `main` that changes code. Nothing else builds them
  before a release tag, and they have caught packaging bugs the tests cannot see.
- **A build for the cache.** Only runs on `main` write the build cache that pull requests
  read. The "Build and test" and "Minimum supported Rust" jobs restore it; when it has no
  entry for exactly these manifests and lockfiles they build (and `cargo check`) to fill
  it, without clippy or tests, and otherwise they do nothing. Either way they report success.
  The tests in `apps/clipcraft-cli/tests/` start the app and first run `cargo build -p
  clipcraft`, which resolves the dependencies' features for the app alone: other compiled
  crates than `cargo build --all-targets` makes. On Windows the job builds them too
  ("Build the app alone"), so they are in the cache; otherwise `Test` spent about 340 s of
  its 430 s compiling them (#347). Changing what the job builds needs a new `key:` on its
  cache action, because `main` saves only when it finds no exact entry.
- **Why the tests are not split into parallel jobs, and why not nextest:** measured on the
  hosted runners (#347), the whole Windows `Test` step takes about 72 s once nothing is
  compiled in it, of which the 87 tour tests are about 43 s; `cargo nextest` took the same
  time as `cargo test` there, and was slower on Linux (226 s against 121 s in one run, which
  also recompiled ring and the app). A second job would pay a runner, an
  archive and a checkout (over a minute) to save under 45 s.

Checks that run only when their files change, each with a weekly run on `main` as the net:

- **Fuzzing** (`fuzz.yml`): `scripts/ci-fuzz-targets.sh` reads from the manifests which
  packages each fuzz crate is built from, and a pull request builds and runs the fuzz crates
  that a changed file reaches. A change to the root `Cargo.toml` or `Cargo.lock`, to the
  workflow, or to a file it cannot place runs every target ([fuzz/README.md](../../fuzz/README.md)).
- **Keyring compatibility** (`keyring-compat.yml`): when `apps/clipcraft/src/secrets.rs`, the
  helper in `apps/clipcraft/keyring-compat/` or the workflow changes, or when the keyring
  crates locked in `Cargo.lock` differ from the base branch's (`scripts/ci-keyring-changed.sh`).
- **macOS** (`macos.yml`): on a pull request that changes `platform.rs`, `shortcuts.rs`,
  `ocr*.rs`, `tray.rs`, `app_icon.rs`, `clip_rich.rs`, `keys.rs`, `update_install.rs`,
  `packaging/macos/`, `scripts/package-macos.sh`, `Cargo.lock` or the workflow. A macOS build
  break from another file shows when `main` builds the `.dmg`; a macOS test failure from
  another file shows on `main` only when the push was not already tested, and otherwise in the
  weekly run. Nothing there is a required check.
- **CodeQL for Rust** on `main`: only for a push that was not analysed in its pull request.
  The results shown for `main` in the Security tab can therefore be up to a week behind (the
  weekly run refreshes them); a pull request still reports what it adds.

The six required checks are unchanged and report on every pull request, as before. The
scripts have tests with fixtures: `scripts/tests/ci-scripts.sh` (needs `jq`, and `cargo` for
the fuzz part), which the "CI scripts" job runs.

## Large histories (#234)

`apps/clipcraft/src/synthetic.rs` makes a repeatable history of any size. The benchmark (`CLIPCRAFT_BENCH_ITEMS` sets the number of items, default 100,000) times
saving, opening, loading and searching it (every mode, with the full-text index and without):

```sh
CLIPCRAFT_BENCH_ITEMS=100000 cargo test --release -p clipcraft --bin clipcraft \
  large_history_benchmark -- --ignored --nocapture
```

It writes only under `apps/clipcraft/target/test-tmp`. Run it on an otherwise idle machine:
the timings are wall-clock.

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
[CONTRIBUTING.md](../../CONTRIBUTING.md#linux-check-in-docker).

## Startup time

`CLIPCRAFT_STARTUP_TIMING=1` (read in any real run, not only `--screenshot`) prints one line to
stderr at the creation callback, when the store is loaded, when `ShelfApp` is built and at the
first frame, in ms since `main` began. Use it only with a throw-away data folder (and `HOME`):

```sh
CLIPCRAFT_DATA_DIR=$(mktemp -d) HOME=$(mktemp -d) CLIPCRAFT_STARTUP_TIMING=1 target/release/clipcraft
```

For a large history, fill a folder first: `CLIPCRAFT_SYNTH_DIR=<new empty dir> cargo test -p
clipcraft write_synthetic_data_folder -- --ignored` (10 000 History items and 50 folders of 20
snippets; `CLIPCRAFT_SYNTH_CLIPS` and `CLIPCRAFT_SYNTH_FOLDERS` change that), then copy it to a
fresh data folder for each run. The app stays open: stop it yourself.
