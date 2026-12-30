# Changelog

All notable changes to ClipCraft are written down here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

To release (#356: the installers are built once, on `main`, and the tag only publishes them;
[docs/release/packaging.md](docs/release/packaging.md) has the details and the one-time setup):

1. In the version's pull request, move the notes from "Unreleased" under a new version heading,
   set the same `version` in the root `Cargo.toml` (`[workspace.package]`) and in `CITATION.cff`
   (with `date-released`), refresh `Cargo.lock`, `fuzz/Cargo.lock` and `crates/*/fuzz/Cargo.lock`
   (`cargo update --workspace`, and the same with `--manifest-path fuzz/Cargo.toml` and each
   `crates/*/fuzz/Cargo.toml`: the workspace crates carry the version). The version change is
   the last commit of the pull request, and the pull request is squash-merged.
2. The merge into `main` is the release commit (the push that changes `version`). The **Release**
   workflow (`release.yml`) builds every installer once, makes `SHA256SUMS.txt`, its minisign
   signature and the build-provenance attestations in that run, and keeps them in a **draft**
   release `v<version>`. Nothing asks for approval: the `release` environment hands its secrets
   to jobs from `main` only, and the tag in step 4 is what publishes.
3. Look at the draft (files, notes), and install it if you like. To build it again from a later
   commit of `main`, run **Release** by hand on `main` (it replaces the draft's files); a
   published version is never built again.
4. Push the tag on the release commit: `git tag v<version> <commit> && git push origin
   v<version>`. The **Publish release** workflow (`publish.yml`) checks that the tag's commit,
   the draft's commit and `version` agree (and that the changelog has the section), and
   publishes the draft. It builds nothing. If anything differs it fails and publishes nothing.
5. Nothing to do for the website: its download links point at `releases/latest/download/`,
   so they move to the new version as soon as it is published.
6. winget follows by itself: `publish.yml` then opens the pull request in
   `microsoft/winget-pkgs` (#304; [packaging.md](docs/release/packaging.md#winget-304)).

## [Unreleased]

### Changed

- Only one ClipCraft runs on a data folder at a time. A second copy says that ClipCraft is already open and quits before it writes anything, so two copies can no longer save the history and settings over each other (#512).
- macOS: the website edition and the Mac App Store edition use one data folder (#512). Once the store edition has run on a Mac, the website edition copies its data into the store edition's folder at start, and uses that folder from then on. If both editions already have data, it asks which to use. Nothing is deleted: the website edition's own folder is kept as it was, so an older ClipCraft still opens it, and App Store data you don't choose is kept in a dated folder.
- Mac App Store edition: a backup or screenshot folder picked in the website edition can't be opened until you pick it again in the App Store edition, and Settings now says so (#512). Until then, backups are saved in ClipCraft's own folder instead of failing, and the website edition no longer drops the App Store edition's access when you pick the same folder again.

## [0.25.0] - 2026-12-29

### Added

- Linux: each release has an `.rpm` for Fedora, openSUSE and RHEL-like systems, with the same files as the `.deb`; install it with `sudo dnf install ./clipcraft-<version>-1.x86_64.rpm`. The app tells you about a new version, and `dnf` installs it (#305).
- macOS: the groundwork of a Mac App Store edition (#475), a sandboxed ClipCraft that pastes with the permission macOS gives for sending ⌘V, or copies only and says to press it.
- Mac App Store edition (#475): what the sandbox does not allow is left out (the `{selection}` placeholder, AI tools and `clipcraft-cli`), and starting at login goes through the system's login items (macOS 13 or later).
- Mac App Store edition (#475): you choose its backup and screenshot folders, and it keeps access to them after a restart.

### Changed

- The copyright line in the installers and in the app's file information reads "Copyright © 2026 ClipCraft", the same as the store listings (#507). The licence files still name the copyright holders.

### Fixed

- macOS 27 and later: the messages about allowing ClipCraft to paste name the list System Settings really shows, "Device Control and Data Access" on 27.0 to 27.2 and "System & App Protection Override" on 27.3 and later, instead of "Accessibility".
- Japanese and Simplified Chinese: a few words follow what the app does (#458, #459). In Japanese, the Paste button's tip says the window is hidden, not closed; and Reveal on a file says 場所を表示, no longer the same word as Show. In Chinese, a count of texts uses 条, and "picture" is 图像 in every text.

## [0.24.0] - 2026-12-23

### Added

- History: copied files show what they are from their name (PDF, picture, document, spreadsheet, archive, audio, video, app), and a copied picture or PDF can be previewed in the side panel (a PDF's first page on macOS and Windows) with Show preview (⌘Y; Ctrl+Shift+P on Windows and Linux) or Check files. The file is read only then, and the preview stays in memory (#461).
- Search: `is:link`, `is:color` and `is:code` narrow History and the pop-up to links, colour codes or code, as chips like `app:` and the dates, with the words translated (#462).
- macOS: install with Homebrew, `brew install --cask murillomaia/tap/clipcraft`, from the project's own tap, which follows each release once its signed checksums check out (#303).

### Changed

- **macOS: ClipCraft is now signed with Apple's Developer ID and notarized (#55).** macOS no longer warns that it "cannot be checked for malicious software" when you first open it. Because the signature changed, macOS asks once more for the paste permission (Accessibility, or Device Control and Data Access on newer systems) and for access to ClipCraft's keychain items after this update: allow both, and ClipCraft works as before. Copies older than 0.23.0 don't take this update in the app; download it from the website.
- macOS: updates can now come under the publisher's bundle identifier, `br.com.zairon.clipcraft`, signed with its Developer ID only, the step before a later version moves to it (#475).

## [0.23.0] - 2026-12-22

### Changed
- **macOS: updates can now come signed with Apple's Developer ID (#55).** A later version will be signed and notarized by Apple, so macOS stops warning that ClipCraft "cannot be checked for malicious software". This version teaches the in-app update to accept that signature from ClipCraft's publisher, and still refuses any other.

## [0.22.0] - 2026-12-15

### Added
- **ClipCraft in Japanese and Simplified Chinese (#266).** Both are drawn with your system's own fonts, so the download does not grow, and the Han characters take the forms of the language you pick: Japanese forms in Japanese, Chinese forms in Chinese. Dates read year first ("2026年12月15日"). A Traditional Chinese system (Taiwan, Hong Kong, Macau) stays in English until there is a Traditional translation. On Linux, the Japanese and Chinese letters need a CJK font such as `fonts-noto-cjk`. Neither translation has been reviewed by a native speaker yet.
- **What's new, in Settings → About (#445).** Every released version, newest first, with its date and what it added, changed and fixed; the installed one is marked and open. It is read from the changelog built into the app, so it works offline and sends nothing. The notes are in English, as they are written; the page around them is translated. The first time ClipCraft opens after an update, it says once that it was updated and where to read what changed.

### Changed
- **Building from source now needs Rust 1.100 or later.** Installers are not affected.
- **macOS: less memory while ClipCraft is hidden (#348).** The pictures the window is drawn into are let go when it hides and made again when it shows, with no slower opening. On a Retina screen that is up to 16 MB less while hidden; the mean over the runs measured is about 5 MB less.

### Fixed
- **Welcome: the last page's buttons no longer wrap into a half-empty row (#446).** In Portuguese, Spanish, French, Italian, German and Dutch, "Start using ClipCraft" and "Show me around" now share the top row, with Skip and Back below them.

## [0.21.0] - 2026-12-14

### Added
- **A Symbols tab in the pop-up (#428).** Next to History and Snippets: 1,377 emoji and 441 symbols (arrows, math, currency, ™ ©, keyboard keys, Greek letters and more) to search by name in your language and in English (CLDR names, 12 languages), browse by group and paste into the app in front, the recently used first (the last 24 are kept in `settings.json`). It works from the keyboard alone: arrows move over the grid, ⏎ pastes, ⌘⏎ copies only, ⌘[ ⌘] change group, Tab goes round the three tabs (so does `h` / `l` with Vim keys), and the cursor has the focus ring. The emoji are drawn in one colour, the same on every system, because egui cannot draw colour emoji (the app that gets the paste draws them in colour); flags, skin tones and other emoji made of several characters are not offered yet. Adds 1.3 MB to the app (27.1 to 28.4 MB on macOS; the names are stored deflated and read only when the tab is first used) ([docs/dev/symbols.md](docs/dev/symbols.md)).
- **Paste as ▸ Search and replace… (#425).** Find a word or a pattern and paste the text with
  something else in its place, without editing the item. The small form has Find, Replace with,
  a "Regular expression" switch (`$1` is the first group, `\n` a line break in the replacement)
  and a preview of the first lines of the result; Enter pastes, Esc cancels, and the last pair
  comes back next time you open it (until you quit; it is never saved). A pattern that is not valid is said in the form and pastes nothing. It
  works for several items joined, too (key R in the ⇧⌘A list).
- **Paste as ▸ Convert: Base64, URL and SHA-256 (#426).** Base64 encode and decode (B and D),
  URL encode and decode (W and X) and the SHA-256 of a text as hexadecimal (H), all computed on
  this computer. A decode that is not valid Base64 or `%` escapes, or that does not give text,
  says so and pastes nothing. The list now has the headings Change and Convert; the older
  letters did not move. The item's Details count characters as a person sees them (an emoji or
  an accented letter is one) and always show the lines.
- **Search History by app and by date (#424).** Type `app:Safari` (a name that starts with it,
  any case; `app:"Google Chrome"` for spaces), `today`, `yesterday`, `7d`, `30d`,
  `since:2026-12-01` or `until:2026-12-31` in the search box of History or the pop-up, then a
  space: the filter becomes a chip under the box, and Backspace in the empty box (or its x)
  takes it away. Filters combine with the words, with the kind filter and with each other, use
  your time zone's days, and never show hidden items or secrets by their app. The English words
  work in every language, and each language has its own (`heute`, `gestern`, `7t`, ...). Written
  in [docs/user/search.md](docs/user/search.md).
- **Screenshots saved as files can go into the history (#427).** On macOS, Settings → Content
  types → "Add screenshots saved as files" (off by default) adds each new screenshot from your
  system's screenshot folder as a picture, with its text and search like any copied picture.
  Only that folder is looked at, only while this is on, only files made after you turn it on,
  Pause and Exclusions apply, and a screenshot that was also copied is one item. Nothing is
  sent anywhere; Windows and Linux do not have it yet.
- **The app in Ukrainian and Russian, and Cyrillic and Greek letters in the interface font
  (#265).** Pick Українська or Русский in Settings → Appearance → Language, or let "Match
  system" follow your computer. The bundled Inter subset now has Cyrillic and Greek (about
  97 KB more in the program), counts have Ukrainian and Russian's three forms ("1 файл",
  "2 файли", "5 файлів"), and searching works whatever the case you type. Both were written
  with Maccy's and Clipy's clipboard words as a guide and have not been read by a native
  speaker yet; reviews are welcome.
- **The app in Polish, Turkish and Swedish (#264).** Pick Polski, Türkçe or Svenska in Settings →
  Appearance → Language, or let "Match system" follow your computer. Polish counts have their
  three forms ("1 plik", "2 pliki", "5 plików"), and searching the shortcuts finds Turkish text
  whether you type İ, I, i or ı. The three were written with Maccy's clipboard words as a guide
  and have not been read by a native speaker yet; reviews are welcome.

### Changed
- **Less memory while the pop-up is hidden (#348).** Dismissing the pop-up no longer resizes the
  hidden window back to the full size, nor widens it to the full window's minimum, which made
  its drawing surface grow again (once 18 MB instead of 3 MB on a Retina display). The full
  window's size and place come back on the next show, before it appears.

### Fixed
- **Spanish and Portuguese: the reset help names the word to type.** It said "RESET" while the
  dialog asks for RESTABLECER and RESTAURAR.

## [0.20.0] - 2026-12-13

### Added
- **The app in Italian and Dutch (#264).** Pick Italiano or Nederlands in Settings → Appearance
  → Language, or let "Match system" follow your computer. Both were written with the clipboard
  words of Maccy and Clipy as a guide and have not been read by a native speaker yet; reviews
  are welcome.

### Fixed
- **German: the last strings that said Sie now say du (#419).** Six texts (the Rules tester,
  its empty states, "Your rules" and the note about snippets in the history) used the formal
  address; they now follow the glossary, like the rest of the German translation. A test fails
  if a German text addresses you with Ihr, Ihnen or "... Sie" again.

## [0.19.0] - 2026-12-12

### Changed
- **macOS: about 2.5 MB less memory while ClipCraft sits hidden (#348).** Inside the installed
  `.app`, the Dock icon is handed back to the system after start-up, so the Dock shows the
  bundle's own icon instead of a copy of the picture that ClipCraft held in memory. The icon
  looks the same; a build run outside an `.app` (for example `cargo run`) is unchanged, and so
  are Windows and Linux.

### Fixed
- **A copied file no longer has an empty More actions menu.** History's More actions holds
  only text actions (Paste as, formatting, Save to Secrets, Make temporary, Edit text, Add to
  snippets), so for a file it opened empty. The button is gone when the item has nothing for it
  and the row has room for every other button; in a narrow row it stays for Copy only and Delete.
- **The welcome sheet is as tall as its page (#416).** Pages of two or three lines no longer
  leave about 200 points of empty room above the buttons; the sheet keeps its width and its
  400-point limit (longer pages and small windows still scroll), stays centred, and the buttons
  sit a little higher or lower from one page to the next.
- **"Try a text" in the rule catalogue lines its values up and says what it means (#415).** A
  row shows "In your text" (the match underlined), then, when opened, "Example" and "Not a
  match", in one table so every value starts at the same place; and when none of your rules
  finds the text but catalogue rules do, the line reads "None of your rules match this text; 2
  in the catalogue do." instead of "No rule matches this text." above "2 found".
- **German (and the other languages) no longer put a space before "…" or name the language in English (#414).**
  "Regel hinzufügen …" and five more German labels now close up like the rest, and the Appearance
  note about the system language reads "Sprache dieses Computers: Deutsch" instead of "auf English
  eingestellt" (the same fix in Spanish, French and Portuguese); a test keeps every language
  free of a space before an ellipsis.
- **The Insert picker, its "?" reference and the `{` list stay inside a small window (#410).** They
  end above the status bar at every window size and interface size. The picker's rows scroll in
  a bar you can see, while the offset's result and its Insert button stay at the bottom of the
  picker (the "Move the date or time" form is now its last section); its format choices go onto
  another line when they do not fit. The `{` list opens above the caret when the status bar is in
  the way, and is cut short with a scroll when neither side has room.
- **The keyboard shortcuts strip shows every label whole (#411).** It cut five labels with "…"
  (more in German). A long label now wraps onto more lines and makes only its own cell taller,
  the three columns stay at the default window (two or one only when the room is under 200
  points a column), and the strip may take up to 40% of the window (it was 25%), so about
  17 to 21 shortcuts show at once instead of 12. A narrow window or a larger interface size
  gets fewer columns, and the list under the strip keeps room for three items.
- **Settings sections stay reachable at the default height, and the narrow layout says the section once (#412, #413).**
  The sidebar's section list is longer than a 680-point window, so it now fades at its foot while
  there is more below, and a section opened with its keys (or a link) scrolls its row into view,
  so Backup & data, Help and About are never lost off the bottom. Below 860 points the section
  menu is the page's title: the title under it is gone, which gives the first setting about 40
  points back at the 760 x 480 minimum.

## [0.18.0] - 2026-12-11

### Added
- **Typing `{` in a snippet's text suggests the placeholders (#408).** A small list opens under
  the caret with the same entries, names and today's values as the Insert picker: date, time,
  clipboard, selected text, ask and cursor. Typing narrows it, ↑ ↓ move through it, Enter or Tab
  puts the highlighted one in (an `{ask:}` with its label selected) and Esc closes it, leaving
  the `{` as typed. A second `{` (a literal brace), a space, a `}` and a snippet shown as code
  leave the text alone, and while the list is closed the text box's keys are unchanged.

## [0.17.0] - 2026-12-11

### Added
- **Duplicate in a snippet's More actions (#402).** It makes a copy in the same folder, right
  after the original, and selects it so it can be edited at once. The title, text, description,
  language and a picture are copied as "Title (copy)", then "(copy 2)" and so on; the shortcut
  is not (two snippets cannot share one), and the copy starts with fresh dates, no uses and no
  "Made by AI" mark. One Undo takes the copy away.
- **Installers under names without the version (#396).** Every release also carries
  `Install-ClipCraft-macOS.dmg`, `Install-ClipCraft-Windows-x64.exe`,
  `Install-ClipCraft-Linux-x86_64.AppImage` and `Install-ClipCraft-Linux-amd64.deb`, listed in
  `SHA256SUMS.txt` and attested like the others, so a link to the latest release's download
  always works. The in-app updater keeps using the versioned files.

### Changed
- **The Snippets panel is laid out like History's (#398).** The header and the action row stay in
  place while the rest scrolls. The row reads Paste, Copy only, More actions and Delete: "Paste
  as" (the same submenu as in History) and "Move to folder" are in More actions, and the delete
  question shows under the row. "Show as" and Format come first, then Description, the text (it
  grows to half the panel, then scrolls) with its Insert button, then Title, Shortcut and Folder. A new Details list holds
  Created, Times used, Dimensions of a picture and who made a snippet an AI tool wrote. A long
  folder name in the header is cut, with the whole name in a tooltip. History and the pop-up
  follow: the code item's language menu is now called "Show as" too, and their facts, and those
  of a secret in History, sit under a "Details" heading.
- **An Insert picker with explanations replaces the placeholder chips (#403).** Under a
  snippet's text, "Insert ▾" opens a grouped list (Date and time, From your computer, Ask when
  pasting, Cursor): each row has a name, one sentence on what it does, today's value for a date or
  a time ("→ 11 December 2026") and the code in quiet text. It puts the code where the caret
  was, as the chips did, and works from the keyboard alone: ⌘I (Ctrl+I) opens it, the arrows move,
  Enter chooses and Esc closes it (the key can be changed in Settings → Shortcuts). The formats
  that were only in a tooltip, `{date:short}`, `{date:long}`, `{date:iso}` and `{time:long}`, are
  rows, a form builds offsets such as `{date+7d}` or `{time-30m:long}` (a number, later or
  earlier, a unit and how it is written), and "Ask when pasting" takes the label of
  `{ask:Label}`. A "?" beside the button lists every placeholder, `{{` and the rule that any
  other braces are pasted as written. How a snippet is expanded does not change.

### Fixed
- **A More actions menu is as wide as its content, and a submenu opens beside its row.** The
  menus of the detail panels were as wide as the window allowed, so "Paste as" and "Move to
  folder" opened over the menu they came from; they now open to the right of the row, or to the
  left when there is no room.

## [0.16.0] - 2026-12-10

### Added
- **AI tools can save several snippets in one call (#380).** With "Save snippets", a tool has
  `snippets_create`: 1 to 50 snippets, each with the fields of `snippet_create`, checked together
  and saved all or none (a refused item is named by its index). ClipCraft asks you once for the
  whole batch, listing each snippet's folder and title; one Undo takes the batch back and the
  activity log has one row. `snippet_create` is unchanged. The MCP server now has 20 tools.
- **The History list shows the app each item came from.** The small app icon over a row's
  tile, until now only in the quick pop-up, is now drawn by the shared list row, so the History
  list of the window shows it too. The same setting (Settings → Pop-up, now worded for both)
  turns it on and off; secrets never show one (#383).
- **The pop-up opened from one of ClipCraft's own fields pastes into that field.** With a text
  field of the window focused (the snippet editor, a search box, a rule's field), the pop-up's
  shortcut now puts the picked text or snippet into that field at the cursor, replacing a
  selection, and the window comes back as it was, with the focus in the field. Snippets keep their
  fields and placeholders; `{selection}` is empty there. Several items picked, or Paste one by
  one, go in together when all are text. A picture, files, a secret or a hidden item is only
  copied, and a notice says so. With no field focused, nothing changes (#382).

- **Show as code knows XML (#381).** XML is a language of its own in the Language menu, with
  colours for tags, attributes and their values, comments, CDATA, `<?xml ?>` declarations and
  entities. Text is read as XML when it opens with an `<?xml` declaration or when its first tag is
  not an HTML element (`<role>`, `<task>`: what prompts for AI tools are written in), and as HTML
  only when it starts with a real HTML element. A language name ClipCraft does not know (in a
  history item, a snippet file, the settings or an AI tool's `lang`) now reads as plain text
  instead of failing; Format only tidies spaces for XML. A copied text that looks like XML is now
  detected as XML on its own, so history, snippets and settings can come to hold XML without you
  choosing it; an older ClipCraft cannot read a history, a snippets file or settings that hold
  it.

### Changed
- **Less memory while the window is hidden.** After the window has been hidden for 30 seconds,
  ClipCraft lets go of the pictures and app icons it kept for the lists, in memory and on the
  graphics card; they load again, a few at a time, the next time the window opens (#348). The
  lists also stop rebuilding the names of secrets and pasted snippets on every frame (#384).

### Fixed
- **`{selection}` on Linux checks Exclusions → Apps against the app in front (#387).** The primary selection belongs to the system, so text selected in an excluded app could reach a snippet. When you choose a snippet, ClipCraft now looks up the app in front at that moment (X11) and reads the selection only if that app is known and not excluded. Where the app can't be told (Wayland), nothing is read: `{selection}` is empty and a message says why. This does not cover text selected in an excluded app and read while another app is in front: the primary selection is still the system's, as the privacy notes say.
- **A stuck `ioreg` can no longer stop the clipboard watcher (macOS).** The computer's id for
  automatic backups is read with `ioreg`, which is now given 2 seconds and then stopped; an
  answer that does not come is treated like an unreadable id (#385).
- **Paste together and Paste one by one fill in an item pasted from a snippet when its turn
  comes.** Such an item (#373) used to go as the text it was stored with, so `{date}`,
  `{clipboard}` and `{selection}` were stale and its fields never asked. Now, as when it is
  pasted alone, its fields are asked at its turn (together: one sheet for all of them, and Esc
  pastes nothing; one by one: when the queue reaches it, and Esc leaves the queue where it was)
  and the placeholders are filled then. An item whose snippet was deleted still goes as stored,
  and a queue an AI tool starts still puts every item as stored (#386).

## [0.15.0] - 2026-12-09

### Added
- **Three new tours, and the others brought up to date.** Settings → Help has a tour of **AI
  tools** (what a tool gets only after you turn it on, pair it and choose, what no tool ever
  gets, and the activity log; it changes nothing, and is offered the first time you open that
  section), of **Copied files** (the Files item, Reveal, Copy path, Check files and the Files
  filter, on a sample; offered the first time you copy files) and of **Back up and restore**
  (Back up now, automatic backups, Restore and Storage; it presses none of them). "Bring things
  in, take them out" now starts at *Import from another app…*, and "Everything about an item"
  shows Paste as and pasting with or without formatting. The tours also say what changed since
  they were written: text rules, the notice for a temporary copy, Copy text for pictures,
  copied files in Content types, and snippet folders kept away from AI tools. The new and
  changed tours show as New or Updated in the hub.
- **A `{selection}` placeholder for snippets (#375).** A snippet can now hold the text selected in
  the app you were in when you chose it: wrap it in a template, quote it, turn it into a link. It
  is read through the system's accessibility reading (Accessibility on macOS, UI Automation on
  Windows, the primary selection on Linux), with no key pressed. A new setting, off by default
  (Settings → Pasting → Snippets), lets ClipCraft press ⌘C / Ctrl+C in apps that share no
  selection, and put your clipboard back after; the watcher saves neither copy. With nothing
  selected, in an excluded app, in a password field or for a confidential copy, `{selection}` is
  empty and a short message says why. AI tools never get it. It is in the editor's Insert chips.
- **A pasted snippet goes into the history, marked as a snippet (#373).** Settings → History has
  *Keep pasted snippets in the history*, on by default. A snippet you paste or copy adds an item
  with its filled-in text, shown with the snippet's icon, the word *Snippet* and its name. Using
  that item (Enter, a click, the number keys) acts as the snippet **as it is now**: its current
  text, its `{ask:…}` fields asked again, `{date}` and the like filled in again. If the snippet is
  deleted, the item is plain text that pastes what it held, and says the snippet no longer exists.
  Several snippets pasted together add one item each. The item is kept like a copy of the same
  text (nothing while saving is paused, nothing a *Don't save* rule matches, a hidden item for a
  sensitive text). A snippet that takes in the clipboard (`{clipboard}`) is kept only when that
  clipboard text is an ordinary item of the history itself, so a password from a password manager,
  a copy from an excluded app or a secret's value is never saved by being pasted inside a snippet.
  The item never reaches an AI tool when its snippet is in a folder kept from AI tools or is kept
  from them by a text rule, also after the snippet is deleted. `history.db` stores the link as one
  more field, so older builds open it and read the item as plain text.
- **A gallery of AI apps in Settings → AI tools (#370).** *Connect an AI tool* is now a gallery:
  pick Claude Code, Claude Desktop, Cline, Codex, Copilot CLI, Devin Desktop (formerly Windsurf),
  Gemini CLI, Goose, Grok Build (formerly Cursor), LM Studio, OpenCode, VS Code or Zed, or *Another
  app*, and see its exact steps, with this computer's path to `clipcraft-cli`, the settings file
  for this system and a Copy button. The apps ClipCraft finds on this computer (it only checks
  whether their usual folder or program exists; it starts nothing and reads none of their files)
  are listed first, and a paired tool shows *Paired*. For a command-line app that has its own add
  command, *Set up automatically…* runs that command after you have seen the full program path and
  each argument; Grok Build, LM Studio and VS Code can also open their own add link. ClipCraft never
  edits another app's files. Use the arrow keys to move between the cards.
- **A bigger catalogue of text rules (#369).** *Add a rule…* now offers 21 more ready-made rules,
  each checked by its check digits or its written rules, in these regions: Brazil (PIS/PASEP/NIT,
  CNH, voter ID, Renavam, SUS card, PIX copy-and-paste code, boleto and utility-bill line, Mercosul
  plate, CEP), Portugal (NIF), Spain (DNI/NIE), Mexico (CURP, RFC), Argentina (CUIT/CUIL), Chile
  (RUT), the United States (Social Security number), Canada (SIN), the United Kingdom (National
  Insurance number), Germany (Steuer-ID), France (NIR) and an email address. The PIX code and the
  boleto line start as *Sensitive*; the rest start as *AI only*. The email address, the Mercosul
  plate and the CEP have no check digits and catch a lot of ordinary text: they are marked as broad
  and never start as *Sensitive*. Rules you already added keep their ids and their settings. Every
  rule has tags (a country or *Global*, and kinds such as *Tax ID* or *Payments*): the dialog filters
  by them, searches their names too, lists your country first, and has *Try a text*, which shows
  which rules, yours and the catalogue's, find a text you paste, and where. Nothing typed there is
  saved. It all works from the keyboard.
- **Change any shortcut that works in the window or from any app (#366).** Settings → Shortcuts
  now lists every shortcut that can be changed, with up to three keys each: the tab keys, Settings,
  Help, pause saving, clear history, quit (not on a Mac, where ⌘Q is the system's), the Settings
  sections, the pop-up's History / Snippets key and preview key, and the six that work from any
  app. Click a key and press the new one, or choose *Type the keys…*. If the keys are already
  used, it says by what and where, and you choose: swap, take it, other keys or cancel; a key the
  system or a common app uses (such as Ctrl+Shift+V, which pastes in most Linux terminals, or
  Ctrl+Alt+arrows on GNOME) is allowed after a warning. *Restore default* works per shortcut and
  for all, and *Undo* takes back the last change. Everything on the page works from the keyboard
  and is named for a screen reader. The changes are kept per system and travel with backups.
- **Every shortcut can be changed (#376).** The keys of History, Snippets, Secrets, the rest of the
  pop-up, the *Fill in* and *Edit text* sheets, the tour card and *Paste the picked items one by
  one* are on the Shortcuts page too, with up to three keys each: *Use item 1* to *9* are one row
  each. Esc, Tab, Enter and the arrows on a focused control, the text fields' own keys and the
  letters of the *Paste as* list stay as they are, and the page says why. The keys shown in the
  strip, the badges, the menus, the tour steps and the help sentences are the ones you set, and
  *Restore this group*, *Find by keys* and a filter help to find your way. On Linux the key that is
  called Win elsewhere is called Super.

### Changed
- **Shift+Enter in the pop-up pastes as plain text (#366)**, as it does in History. Before, it was an
  ordinary Enter.
- **Shift+Space picks and unpicks items on every system (#366).** On Windows and Linux it was
  Ctrl+Space in the window, which input methods use to switch. The pop-up's preview panel moved off
  Ctrl+Space (⌃Space on a Mac) to ⇧⌘Y (Ctrl+Shift+Y).
- **Every shortcut matches its keys exactly (#376).** ⌘P pins, but ⇧⌘P no longer does either;
  the same for ⌘T, ⌘S, ⌘I, ⌘⏎, ⇧⏎ with the setting off and the rest of the lists' keys. A key
  nobody listed that happened to work (⌥⏎ using an item, ⇧⌘Z undoing a delete) stops working.
  Delete (fn+⌫ on a Mac) now deletes in Snippets and Secrets too, as in History, after asking.
- **The window's own shortcuts match their keys exactly (#366).** ⌥⌘P pauses, but ⇧⌥⌘P no longer
  does; the same for the tab keys, Settings, Help, clear history, quit and the Settings sections.
  The Settings sections have a second key on Windows and Linux, Ctrl+Page Up and Ctrl+Page Down. The
  pop-up's Tab key no longer also answers to Shift+Tab, which now moves back between controls.
- **The monochrome menu-bar mark is now a solid clipboard**, drawn larger: the clip sits in a notch
  at the top, and the selected row (a check and a dash) and two text lines are cut out. Before, it
  was a solid tile with the clipboard cut out; that tile stays in Settings → Menu bar as
  *ClipCraft tile (monochrome)*.

### Removed
- **The lined, detailed and checked clipboard marks** are gone from Settings → Menu bar. A
  setting that chose one now shows the ClipCraft mark.

### Fixed
- **A shortcut recorded on a non-US keyboard fires (#376).** On a Mac, ⌘A on an AZERTY keyboard was
  recorded as ⌘Q and never worked, and a key such as ⇧⌘1 (typed as "!") could be recorded but never
  fired. Recording and matching name a key the same way now, also for a key whose character has no
  key of its own (⌘ and the key printed 1 on AZERTY, which types &), and the /? key of a Brazilian
  keyboard can be recorded. The recorder on Linux says Super, not Win.
- **A pasted snippet could turn up in the history as plain text (#374).** When ClipCraft pasted a
  snippet (or an item or a secret) at the moment the clipboard watcher was reading, the watcher
  took ClipCraft's own copy for a new one and saved the filled-in text. It now checks again
  before saving.
- **The Claude Code line adds ClipCraft for you, not for one folder (#370).** The command shown
  in *Connect an AI tool* now has `--scope user`; without it Claude Code added ClipCraft to the
  project in the current folder only.
- **Smaller fixes from the 0.14.0 review (#368).** An AI tool can no longer tell from a count, a
  cleanup plan or a folder deletion that a snippet hidden by its title exists. A tool whose file
  window you cancelled waits 30 seconds before asking again, and a question waiting behind
  another tool's keeps its 30 seconds until you see it. *Delete* in the warning about a
  tool-made folder with the same name as one you keep away offers Undo, and importing your own
  file no longer marks its folders as made by a tool. The notice that a copy became temporary
  names the rule that matched, has no buttons when it covers several items (a click opens
  ClipCraft), is said in the window when the system cannot show it, and an old macOS banner can no
  longer act on a newer item. Automatic backups make a new mark when the data folder is copied to
  another place or computer, so two installs do not remove each other's backups, and their error
  line follows the language in use.

## [0.14.0] - 2026-12-09

### Added
- **Sensitive-text rules (#360).** Settings → Privacy & secrets → *Sensitive text* is now a list of
  rules: the built-in card, password and secret-key checks (each can be switched off), a short
  catalogue (CPF, CNPJ, IBAN, a card number inside a text, a phone number, each checked by its check
  digits) and rules of your own (a name and a pattern, with checks and a warning when a pattern
  matches most ordinary texts). A rule either makes a copy sensitive like a password, or is *AI only*:
  the copy stays in your history and no AI tool gets it. *Test a text* shows which rule matches.
  *Don't save text like this* in Exclusions uses the same list and matcher. For AI tools every enabled
  rule also applies to snippets: a snippet whose text matches is listed by title with a marker, not
  searched, rendered, exported or compared, and changing it always asks you; history items that match
  are withheld as before. `status` names the catalogue rules that are on and counts yours.
  `settings.json` gets `sensitive_rules` (older files read as before). Going back to ClipCraft 0.13.x
  writes `settings.json` without it, so the rules, and the protection, would be gone.
- **One list of text rules (#367).** Privacy & secrets → *Text rules* is now the only place for
  rules about texts, and each rule has an action, in the order they apply: *Don't save* (a copy that
  matches is never saved, and no other rule sees it), *Sensitive* and *AI only*. What was *Don't save
  text like this* in Exclusions moved into it with nothing lost: every pattern and preset you had
  (6-digit codes, long numbers, words, your own patterns) is now a Don't save rule that blocks exactly
  the same copies, and the two presets are in the catalogue. Exclusions keeps the apps and *Skip one
  copy*. AI tools still do not get a history item a Don't save rule matches. A Don't save rule you
  add or set in the list also keeps a snippet whose text it matches from AI tools, as AI only does
  (and `status` names or counts it); a rule brought over from the old list keeps your snippets shared
  as before until you edit it or choose its action. Going back to ClipCraft 0.13.x: it still does not save what your Don't save rules say
  (`settings.json` keeps the old `ignore_patterns` list, made from them), but it drops the Sensitive
  and AI only rules and the catalogue when it saves, so add those again after you update.
- **AI tools: `snippet_delete` (#362).** An AI tool can ask to delete snippets by id, or a folder with
  its snippets and sub-folders. It always asks you, even for a snippet the tool made itself, and
  "allow this tool's changes for 10 minutes" never covers it. The question names each snippet (title,
  folder, a short preview) and says how many snippets and sub-folders go with a folder; Deny is
  selected, Esc denies, no answer in 30 seconds is a no. Deletions from one tool are one list you
  answer together, and Undo brings back the snippets, and the folder with its sub-folders, in one
  step. A tool only deletes what it could see (the rest is answered as if it did not exist). A
  folder that holds a folder you keep away from AI tools stays, with it, and is kept away from AI
  tools too. The server now has 19 tools.
- **Tell me when a copy becomes temporary (#364).** Settings → Privacy & secrets → Temporary
  items → *When something becomes temporary, tell me*: *System notification* (the default), *In
  ClipCraft* or *Off*. The notice says only the kind ("Card number") and the time left, never the
  text, and has *Keep it*, *Delete now* and *Save to Secrets…* where the system has buttons;
  clicking it opens ClipCraft on the item. A burst is one notice; a copy a password manager marked
  confidential is not announced. On macOS the permission is asked when you choose it (or at the
  first notice), never at launch; a build that isn't the installed app uses the message in the
  window and says so. The menu-bar and tray icon shows a small clock in its bottom-right corner
  while a temporary item is waiting.
- **Snippet folders kept away from AI tools (#360).** A folder's options in Snippets have
  *Don't share with AI tools*. The folder, its sub-folders and their snippets then do not exist for
  an AI tool: not listed, read, searched, counted, exported, changed or saved into, and not even
  named; the sidebar shows the folder with a crossed-out eye, and Settings → AI tools lists them
  with *Share again*. You use them as always. Going back to ClipCraft 0.13.x loses the mark (it
  writes the files without it), so the folders would be shared again. A folder an AI tool creates is
  marked "AI" in the sidebar and the folder header until you rename it; if a tool creates a folder
  with the name of one you keep away from AI tools, Snippets tells you and offers Rename or Delete.
  `clipcraft-cli status` still counts all your snippets.
- **MCP: the person's time zone (#361).** `status`, `history_search` and `history_get` now carry
  `time_zone` (an IANA name such as `America/Sao_Paulo`, the zone `since` and `until` dates are
  read in), so a client can show the times it is given. Every time stays UTC.
- **Automatic backups (#328).** Settings → Backup & data → *Automatic backups*, off until you
  turn it on: choose how often (every day, week or month), how many to keep, and what goes in
  (snippets, settings, history; secrets never). Backups are the same files as *Back up now*, in
  an `auto` folder inside the backup folder, so Restore reads them (and says which parts a backup
  leaves out). Only the oldest automatic backups beyond the number you chose are removed. A
  failure is shown in Settings and tried again later.
- **Connecting an AI tool needs no folders.** `clipcraft-cli mcp` now starts with no options. The two
  file tools find their file in this order: the folders given by `--automation-read-root` and
  `--automation-write-root` (unchanged), the folders the tool's own app works in (its MCP roots; never
  your home folder, a folder that holds it, a whole drive, a hidden folder, a folder under a hidden one unless it is a git project such as a worktree, or ClipCraft's data folder), or the system's
  Save or Open window, where you choose the file and the tool is never told where. Settings → AI tools
  has a new "Connect an AI tool" guide with the command for Claude Code and the `mcpServers` block, each
  with a Copy button and this computer's path to `clipcraft-cli`, and shows how each paired tool finds
  its files. (#358)
- **AI tools: answer several changes at once, and trust a tool for a while (#359).** When an AI
  tool asks to change several snippets (or import files) together, the question is one list:
  a row per change with what it does in a line, *Details* for the full before and after, *Allow*
  and *Deny* on each row, and *Allow all* or *Deny all* (Deny all has the focus; Esc denies;
  nothing can be allowed in the first second). Allowing them all is one Undo. Up to 30 questions
  can wait together. Ticking *Also allow this tool's changes for 10 minutes*
  lets that tool's next snippet changes through without a question until then (the
  ones already on screen still wait for your answer); it shows
  in Settings → AI tools with its end time and *Revoke*, ends when ClipCraft quits or you
  remove the tool, never covers an import of a file or a deletion, and every change is still
  logged and can be undone.

### Changed
- **An AI tool's copy is an item of its own.** When a tool puts a text on the clipboard and keeps it
  in the history (`clipboard_copy`, `queue_load`), it no longer lands on an item of yours with the
  same text (which moved it to the top): it lands only on an item a tool's copy made, or makes one.
  So what a tool is told never depends on your own items, hidden ones and folders kept away from AI
  tools included.
- **MCP: folders and sources in clearer replies (#363).** `folder_path` in `snippets_list`,
  `snippet_get` and the write tools now has the form the tools take (`"python/io"`, not the
  screen's `"python › io"`), and a new `folder` list (`["python", "io"]`) is unambiguous for a
  folder name that has a `/` in it. A tool still cannot make such a folder: a `/` in a path
  always starts the next level, and a path that could mean such a folder (or two folders whose
  names differ only in case) is refused with a request for the `folder_id`. `history_search` and `history_get` always send `source_app`, as
  `null` with a `source_app_reason` (`unknown` or `unnamed`) when the app has no name. A client
  that split `folder_path` on ` › ` should read `folder` instead.
- **Settings is regrouped: fourteen sections under four headings.** The sidebar (and the section
  menu of the narrow window) now reads App (General, Appearance, Pop-up, Menu bar or Tray menu,
  Shortcuts), Copy and paste (History & clearing, Content types, Pasting), Privacy and access
  (Privacy & secrets, Exclusions, AI tools) and Data and help (Backup & data, Help, About). Things
  that were spread out are together: the history's limit, order, automatic deletion and "Clear
  history…" with its two options are in **History & clearing**; paste automatically, formatting,
  what goes between several items and `{cursor}` are in **Pasting**; confidential copies are in
  Privacy & secrets; the ⌥ and ⇧ keys while choosing are in Shortcuts; "Check for updates
  automatically" is in About beside the button; "Export history…" and "Restore factory
  settings…" are in **Backup & data**. "Types" is now Content types, "Exclude apps" is Exclusions,
  "Backup & import" is Backup & data, and Advanced is gone (everything in it moved). No setting
  changed its meaning and `settings.json` is the same; the tours point at the new places, and
  `CLIPCRAFT_START_TAB=settings:advanced` still works. The map is in
  [docs/specs/settings-ia.md](docs/specs/settings-ia.md).
- **Lower idle CPU.** While the clipboard has not changed, the watcher no longer reads it, decodes a
  picture on it or hashes it every half second: on macOS and Windows it skips the read when the
  system's change counter is the same (one full read at least every 30 s, and at once when a
  setting it depends on changes). Linux reads as before. (#346)

### Fixed
- **Undo of a deleted history item never removes another item.** Undoing the deletion of an item
  removed every other item with the same text (when the history keeps one copy of each), even one
  that was there before, pinned or named; now it replaces only a copy made after the deletion.
- **A folder kept away from AI tools stays kept when it is merged.** Restoring a backup or importing
  your own snippets file merges a folder into one of the same name you already have; when the file's
  folder was kept away from AI tools and yours was not, yours is now kept away too (its snippets
  never become shared by the merge), and the preview and the result say so.
- **AI tools cannot keep guessing a Secret through snippet writes.** `snippet_update`,
  `snippet_create` and `snippets_import` refuse a text that is the value of one of your Secrets,
  which told a tool its guess was right. After three such refusals (an import counts once)
  ClipCraft takes no more snippet changes or imports from that tool until it restarts, says so in a
  message (with the tool's name, never the value), and the refusals are in the activity log. An
  import whose file holds a Secret's value is always put to you, even while you allow the tool's
  changes for a while.
- `tools/list` no longer waits up to 25 seconds for you to approve a new tool, which made
  `claude mcp list` report a timeout: until you approve it answers at once with `status` alone, and the
  tool is told to list again when you do. (#358)
- **The tray menu shows snippet folders as a tree.** A sub-folder was listed beside its parent as
  "Folder › Sub-folder". Now each folder is a menu named by its own name, holding its snippets
  and then its sub-folders as menus, in the order of the Snippets sidebar. (#365)
- **A tour's card no longer jumps between two places.** When the row a step points at sat
  where the card fitted beside it only at its shorter, docked height, the card moved beside
  the row, grew, docked again, and so on every frame. The docked height no longer decides
  where the next frame puts it.

## [0.13.1] - 2026-12-08

0.13.0 was tagged but never published: its release build stopped on a wrong check of the Linux
`.deb` package, which was correct. Release tags cannot be moved, so everything listed under
0.13.0 below reaches you with 0.13.1.

### Changed
- **A new default menu-bar / tray icon.** On macOS the default is now a monochrome ClipCraft
  mark: the app icon's rounded tile with the clipboard cut out, tinted by macOS for a light or
  dark bar (it was the monochrome clipboard until now). On Windows and Linux the default is the
  colour ClipCraft icon again (the hand-tuned 48 px icon, with the green dot for a saved copy),
  in place of the blue mask of the clipboard. Both ClipCraft icons (colour and monochrome) and
  the other marks (lined, detailed and checked clipboard, paper clip, scissors, page stacks,
  bookmark) are choices in Settings → Menu bar. Existing choices are kept: whoever never chose a
  mark gets the new default for their system, a chosen page stack or bookmark stays, and the
  lined clipboard is saved as a choice. Older releases still read the settings file, and see the
  clipboard style.

### Added
- **Choose the menu-bar or tray mark visually (#344).** Settings → Menu bar shows the
  marks with their names, and the tray uses the chosen mark on all three systems.
  New choices keep the setting readable to older releases.

## [0.13.0] - 2026-12-08

### Changed
- **One "Import from another app…" button, and Clipy's settings moved (#342).** Settings →
  Backup & import no longer lists a source and a "Choose file…" button for each. You pick a file,
  and ClipCraft decides from its content what it is: Maccy's database (only with Maccy's tables),
  a ClipCraft backup (it opens Restore), other JSON, Clipy's snippets XML, a CSV or TSV, or plain
  text lines. The preview says what it read the file as, and offers "Read it as…" when a second
  reader fits (text lines or CSV); it never picks between two silently. A file nothing reads
  gets a message that lists what ClipCraft can read and how to export each. Bringing Clipy's
  *settings* over is now the separate action "Bring Clipy's settings over…" in the same place
  (macOS, only when Clipy's preferences file exists); nothing is ticked until you tick it. The
  "Bring over from Clipy" group in Settings → Advanced is gone; the welcome on first start is as
  before.

### Added
- **`clipcraft-cli` is in every download (#332).** It sits next to the app: inside the .app on
  macOS (`Contents/MacOS/clipcraft-cli`, universal, signed before the app with the same
  certificate), in the install folder on Windows, in `/usr/bin` in the .deb and inside the
  AppImage. It is not put on your `PATH`; the README says where it is and how to link it. No new
  release asset: the checksums, signature and attestations cover it through the installers.
- **Settings → AI tools (#314).** Off by default. It holds the pairing requests that wait
  for your answer (you pick the access, or deny), the paired tools with a grant for each thing
  they can do (status and pause, read snippets, save snippets, read history, put text on the
  clipboard, pin and delete history items, use files in its folders: always, never, or for 1 hour,
  1 day or 1 week, with the time left shown), and an activity log
  (the tool, the client, when, how many items and which, and the text searched for, never an
  item's content) kept 7 days and deletable. Exclude apps still applies. The log is the file
  `ai_activity.jsonl` in the data folder, outside `history.db`, backups and exports, and
  restoring a backup never turns AI tools on or pairs a tool. README and `docs/user/privacy.md`
  explain it.
- **An MCP server for AI tools: `clipcraft-cli mcp` (#315).** An assistant in a chat app or a
  code editor can now read and fill in your snippets, see ClipCraft's status and pause or resume
  saving, through MCP (the official `rmcp` SDK, over standard input and output, current
  revision 2026-07-28 only). It needs ClipCraft to be running ("Open ClipCraft" otherwise), the
  switch in Settings → AI tools, and your approval of each tool: the tool asks to connect, the
  page opens, you choose what it may do. ClipCraft makes a token for it and keeps only a hash;
  Remove in Settings ends the tool's access at once, and every call, refused ones too, is in the
  activity log. Snippet text is marked as data. `{clipboard}` in a snippet is filled only if you
  also gave the tool "Read history", and only with text your history shows (never a copy from an
  excluded app or one a password manager marked). Never offered: secrets, hidden and temporary
  items; the history only with its own grant (#317, below). The README shows how to add it to a
  tool; the program comes with the downloads. There are 18 tools in all, listed in
  `docs/dev/mcp.md`; the entries below describe the others.
- **AI tools can search and read your history, if you let them (#317).** With "Read history"
  set to Always or a limited time (it starts on Never), a tool gets `history_search` (a preview of
  200 characters, the time, the app, the language and the pin, found by text in ClipCraft's own
  search modes, newest first), `history_get` (the text, 4000 characters by default and 16000 at
  most, with the cut said) and the resource `clipcraft://history/recent`. It is never given, nor
  told about: saved secrets, hidden and temporary items, text that looks like a password, a key
  or a card number (checked again on every read, a long text a window at a time and each word on
  its own), pictures and the text read from them, copies of files, and copies from the apps in
  Exclude apps (an app you add later is withheld too), text a "Don't save text like this"
  rule matches (one added later too), a pinned item whose title looks like a key or a card number,
  and texts over 256 KiB. Counts and pages leave them out, "Pause saving" does not stop reads, a
  pattern search is size- and time-limited and lets the window in every 10 ms, and every call is in
  the activity log with its ids and search text and never the text. What a tool reads goes to its
  provider: README and `docs/user/privacy.md` say so, and that tokens keep tools apart but not
  other programs of your account.
- **AI tools can export and import snippets, suggest a tidy-up and delete history items, each
  with your yes and Undo (#319).** Two new grants, both starting on Never: "Use files in its
  folders" and "Pin and delete history items" (which `history_pin` now needs too, instead of the
  clipboard grant). `snippets_export` writes your text snippets (never the
  history, secrets, shortcuts or pictures; a snippet that is a saved secret or looks like a
  password or key is left out and counted) as a new `.json` file, and `snippets_import` adds the
  snippets of a ClipCraft export, a backup (its snippets only) or Clipy's XML. Both work only
  inside the two folders the AI tool was started with (`--automation-read-root` and
  `--automation-write-root`): no `..`, no link that leaves them, nothing in ClipCraft's data
  folder, only `.json` for a new file, and never over a file that is there. An import is a plan
  first; adding asks you in ClipCraft, makes a safety backup, marks the snippets as made by AI
  and can be undone for a few seconds. `cleanup_plan` only suggests (copies of a snippet, empty
  folders, snippets never used) and changes nothing. `history_delete` deletes only items the
  tool could read, shows them to you, deletes only what you allow, and Undo brings them back.
- **AI tools can save and change snippets, marked as made by AI (#316).** With the new grant
  "Save snippets" (it starts on Never), a tool has three more MCP tools: `snippet_create`,
  `snippet_update` and, with "Read history" as well, `snippet_from_history` (only an item
  `history_get` would give the tool, by the same ids and the same rule). A snippet a tool
  saves goes to the folder it names (made if it is not there, two levels at most) and carries an
  `origin` in its file, with an "AI" badge in the Snippets list and "Made by AI" in the editor;
  snippets you made have no `origin`, so older files load and are written back unchanged. Saving
  asks nothing; **changing a snippet the tool did not make, or one you edited since, asks you in
  ClipCraft first**, with Deny selected, Esc to deny, and no answer in 30 seconds counting as no.
  Undo takes back what a tool saved or changed for a few seconds, never in place of an Undo of
  your own, and nothing is saved for a tool while you take a practice tour. A tool without "Read
  snippets" can change only the snippets it made. Text with hidden characters and a
  saved secret's value are refused, a tool may save 30 snippets in 10 minutes, and every call is in
  the activity log (ids only).
- **AI tools can load the clipboard and the paste queue, pin, and ask you to open a Secret (#318).**
  With the grant "Put text on the clipboard" (it starts on Never), a tool has four more MCP
  tools: `clipboard_copy` (some text, or an item `history_get` would give it, goes on the
  clipboard; the text is kept in the history, kept hidden for a while, or not kept, as the tool
  asks), `queue_load` (2 to 20 items or texts for "paste one by one"; refused while you run a
  queue of your own), `history_pin` (it needs "Read history" and, since #319 above, "Pin and
  delete history items" instead of this grant) and `secret_open`, which only
  shows a Secret's entry in ClipCraft, found by the name you gave it, with the value still hidden:
  the value never goes through MCP, and neither the reply nor the activity log holds the
  secret's name or id. **No tool presses the paste key, sends a key or types into another
  program**: ClipCraft only loads, and you paste (a test follows every call these tools make and
  proves no key press is reachable). A toast names the tool each time. An item is named only by
  an id `history_get` would accept: anything else is answered like an id nobody has. Nothing is
  done during a practice tour. A tool adds at most 30 items to the history in 10 minutes, and
  unpins only what it pinned itself, never one of your pins. Settings → AI tools says what the
  grant now allows.
- **A small command line for scripts: `clipcraft-cli` (#233).** It talks to the running ClipCraft
  over a channel only you can open (a socket in the data folder on macOS and Linux, a named
  pipe for your account on Windows) and does one thing: `pause`, `resume`, `skip-next`,
  `status` (saving or paused, and counts), `show`, `clear --keep-pinned`, or `copy --temporary`
  (the text from standard input goes on the clipboard and is kept as a temporary item, for
  copying a secret from a script). No command prints your history or a secret. With ClipCraft
  closed it exits with status 2. It comes with every download (#332, above), and `cargo build
  --release -p clipcraft-cli` builds it from source. The channel is always on while ClipCraft runs
  and serves only your own account.

### Fixed
- **The macOS app icon no longer turns to coloured noise at small sizes.** Its 16 and 32 px
  images were stored as PNGs in ICNS types that current macOS reads only as ARGB, so Finder's
  list view and Force Quit showed garbage. The icon file is now laid out as Apple's `iconutil`
  writes it.
- **A slow or silent program can no longer hold the control channel for ever.** A request now has
  one deadline of its own (30 seconds in all, not 30 seconds again with every byte), on Windows
  too, where a connection had no time-out at all. A very large request is read without being
  copied into a general JSON tree first.
- **AI tools: "left" times and the pairing date are translated.** "1 d 2 h", "1 h 5 min" and
  "40 min" use the language's own units, and the German, French, Spanish and Portuguese pages no
  longer say "Pareada em Hoje 17:37".
- **A backup with a blank history text no longer brings in a blank item.** Every other import
  source already skipped one; a backup now counts it as unusable, the same way.
- **Restoring a backup and restoring factory settings no longer share a word in Spanish and
  French.** One English text served both actions, so Spanish showed *Restablecer* above
  *Restaurar* and French *Rétablir* above *Restaurer*. The factory-settings button now reads
  "Reset", and the backup section is *Restaurar* / *Restaurer*. Spanish also says
  *Configuración* for the Settings section and *Copias e importación* for Backup & import,
  after a review by a native speaker (#260).
- **Clearer macOS menu-bar icon.** The clipboard mark uses a stronger silhouette and short lines
  so it reads as one clipboard at menu-bar size.

## [0.12.1] - 2026-12-08

### Fixed
- **Text from pictures is retried after an engine error, and its state is shown.** A recogniser
  error (a broken `tesseract`, a Vision failure) was kept like "read, no text", so the picture
  was never read again until the setting was turned off and on. It is now kept as a failure:
  the picture is tried again on the next start, then at most once a day, up to four times. A
  recogniser that can't work at all (no text recognition language on Windows, no `tesseract` on
  Linux) is not given pictures, so they keep their retries. Settings → Types, next to
  **Find pictures by their text**, and About → **Is everything working?** say whether it works,
  why it is not available, or what the last error was (#325).
- **⇧⏎ says what it does when Settings → Advanced "⇧⏎ pastes and deletes" is on (#326).** The
  History key list, the shortcut strip and Settings → Shortcuts called ⇧⏎ "Paste as plain text"
  even though that setting keeps the key; they now say "Paste and delete" and list where the
  plain-text paste is (More actions, or ⇧⌘A and then P). More actions no longer shows ⇧⏎ on
  "Paste as plain text" then, and the notes in Settings say the same. The key itself behaves as
  before.
- **Formatting is kept only with its own text.** The clipboard watcher reads a copy's text and
  then its formatting; if another copy landed between the two reads, one copy's formatting could
  be saved with the other's text. It now checks the pasteboard's change count on macOS and the
  clipboard sequence number on Windows around the reads, and drops the formatting for that pass
  (the text is kept, and the next pass sees the new copy whole). Linux has no such counter
  (#327).

### Changed
- **A smaller history file (#324).** The search index of 0.12.0 kept every text a third time
  (lowercased, in a column of its own); it now keeps only what it needs to find a text, so
  `history.db` at 10,000 items of about 1 KB each is about 22% smaller (43 MB to 34 MB). The
  first save after the update rebuilds the file once, on the save thread and not at start-up,
  to give the space back (about 0.2 seconds at 10,000 items, a few seconds at 100,000). A deleted
  text's pieces now also leave the search index when the file is tidied (Save to Secrets, Make
  temporary, quit, Clear history), which merges the index first (about 0.15 seconds at 10,000
  items, and only when something was deleted or edited since the last time). `history.db` moves to schema 8 (7 was the index): the file keeps opening
  in this build only, older builds refuse it, and no item, pin or setting changes. Search
  finds the same items as before.

## [0.12.0] - 2026-12-08

### Added
- **Text from pictures.** A picture's details have **Copy text** (⇧⌘C): ClipCraft reads the
  text in the picture with the system's own recogniser, on this computer only (Vision on macOS,
  Windows' text recognition on Windows, the `tesseract` program on Linux when it is installed;
  otherwise the action is hidden), and puts it on the clipboard without adding it to the history
  (#227). A new setting, Types → **Find pictures by their text** (off by default), also reads
  new pictures in the background, one at a time, never on battery and with a size and time
  limit; the search then finds a picture by its text and its row shows the line that matched.
  The text stays in the picture's own row, goes with it (Clear history, removing it) and is
  forgotten when the setting is turned off; text that looks like a secret, matches an Ignore
  pattern or holds a saved secret is never kept, and a picture from an excluded app is never
  read. `history.db` moves to schema 5 for this (4 is copied files); the file keeps opening in this build only
  (older builds refuse it).
- **Copied files are an item kind (#221).** Files copied in Finder, Explorer or a Linux file
  manager (macOS file URLs, Windows `CF_HDROP`, Linux `text/uri-list`) appear in History as one
  **Files** item: the name (or "3 files") with the folder under it. Only the paths are kept,
  never the files' contents, and no file is opened or looked at until you ask: **Reveal** (⌘R)
  shows it in the file manager, **Copy path** (⇧⌘C) copies the paths as text, and **Check
  files** shows which are still there, with size and date, or "No longer there". Enter puts the
  files that are still there on the clipboard as a file list, so pasting into a file manager
  copies them; when none is there any more, or the system takes no file list, their paths go as
  text and a toast says so. There is a "Files" filter in the sidebar, a "Files copied in a file
  manager" switch in Settings → Types, and the search finds a name, folder or extension.
  Excluded apps, a pause, "Ignore next copy" and "Don't save text like this" (on each path) apply
  as for text. A copy that is not a clean list of absolute paths, or has more than 1,000, is not
  saved in part. Backups list them as `files`. `history.db` moves to schema 4: an older build
  refuses it instead of failing on the new kind. Wayland support depends on the compositor.
- **A splash screen** when you open ClipCraft by hand and it takes a moment to start (300 ms or more): the icon, the name and the version on a small card in the current theme, shown at least 0.4 s and at most 1.5 s, closed at once by a click or Esc, never taking the keyboard from the app in front. Never at login, with a hidden start, or after an update restart. On by default; Settings → General turns it off (#294).
- **Keep formatting (#220).** A copy that comes with HTML (and, on a Mac, RTF) keeps it beside its
  plain text, up to 256 KB per form (above that the item is saved as plain text, with no error;
  larger texts are stored deflated). Using the item puts both back on the clipboard, so bold,
  links and tables survive a paste into a word processor. Items show a "Formatted" badge, the
  detail panel lists which forms are kept, and More actions has "Paste as plain text" (⇧⏎ in
  History), "Paste with formatting" and "Remove formatting"; ⇧⌘A also offers P (plain text) and
  F (with formatting). Settings → Types → Formatting has "Keep the formatting of copied text" and
  "Paste with the formatting" (what Enter does). The list, the search and the detection of
  passwords still use the plain text only; the formatting is never shown or rendered and nothing
  it points to is loaded. Temporary items, copies marked confidential and saved secrets never
  keep it, and backups carry it as `html` and `rtf`. `history.db` moves to schema 6 (4 is copied
  files, 5 picture text): older builds refuse the file instead of dropping the formatting. RTF is read and written on macOS only for
  now; on Windows and Linux the HTML is kept.
- **Large histories (#234).** `history.db` moves to schema 7 (6 is kept formatting) and keeps a full-text index of the saved texts
  (SQLite FTS5, three-letter pieces; the plain text only, never the formatting of a rich item, and not the words read from a picture, which the search checks as before), made again from the rows whenever it is missing or does
  not match them, kept in step with every save, and never holding hidden or temporary text;
  deleted text is removed from it too. With "Exact" search a long History asks the index
  instead of reading every item, and a search in any mode is worked out once per change (on
  several threads) instead of item by item every frame; results are the same as before. The
  History limit can go up to 100,000 items. Settings → Backup & import → **Storage** shows
  what the history database (and its search index), the pictures and the snippets take on disk,
  and **Free up space…** removes pictures or texts older than N days or larger than a size,
  showing what goes first. Pinned items, secrets and hidden items are never removed, and a
  clean-up can be undone unless it is very large.

## [0.11.0] - 2026-12-07

### Added
- **Smart details for common text.** A text that is only a date and time, a number, an email
  address or a file path says so in the detail panel and gets one line per part, each with a
  Copy (#226). A Unix time (10 or 13 digits, 2001 to 2039), an ISO 8601 / RFC 3339 date or an
  RFC 2822 date shows your local time, UTC and "3 days ago", and copies as ISO 8601 or Unix
  time; a number (`1,234.50`, `1.234,50`, `-$12.50`, `0xFF`) shows grouped for your language and
  as a plain number, and a whole number as hex, binary and octal; an email address (also
  `Name <a@b.c>` and `mailto:`) copies its address, name and domain; a file path copies its name
  and folder, and **Reveal** shows it in the file manager (the one moment ClipCraft looks for
  the file, and it is never opened or run). A JSON item gets **Copy minified** next to Format.
  Nothing is read from a text with more in it (a sentence with a date, a year on its own, a
  phone number, a version), hidden items get nothing, nothing touches the network, and the list
  rows are unchanged. Each kind has a switch under Settings → Types → Recognise.

### Changed
- **The language drop-down is alphabetical and searchable.** In Settings → Appearance and in the
  welcome, "Match system" comes first, then the languages by their own names (Deutsch, English,
  Español, Français, Português (Brasil)). A search field at the top of the list, focused when it
  opens, finds a language by its name, its English name or its code, without caring about case
  or accents ("ger", "german", "deutsch" or "de" for Deutsch; "portugues" for Português); ↑/↓ move,
  Enter picks (with one match left, that one), Esc closes, and a screen reader hears how many
  languages are left and which one you are on (#278).
- Developer-facing: a debug build refuses to open your real data folder. Without
  `CLIPCRAFT_DATA_DIR`, or with it pointing at the real folder, it prints the safe command and
  exits with status 2 before it opens anything (`--screenshot` is unaffected;
  `CLIPCRAFT_ALLOW_REAL_DATA=1` is for the owner). Release builds are unchanged. `clipcraft
  --version` (or `-V`) now prints the version and exits (#288).

### Fixed
- **No more panics in shipped code (#280).** `expect`, `panic!` and `unreachable!` are now denied by clippy outside tests. The last four `expect` calls are gone: if the clipboard watcher thread cannot start, an error says that new copies won't be saved (and the log says why); an icon that cannot be read is drawn as a plain square; the release-notes link pattern and the secret fingerprint key can no longer fail.
- Starting ClipCraft with a command-line argument that is not valid Unicode (for example a file
  name with odd bytes) no longer crashes at startup: unknown arguments are ignored, and a
  `--screenshot` path is used exactly as given (#283).
- **Windows opens links through the system shell API.** Links, folders and the downloaded update
  are opened with `ShellExecuteW` instead of `rundll32` or a bare `explorer` from the `PATH`.

## [0.10.0] - 2026-12-07

### Added
- **Paste one by one.** Pick two or more History items and choose "Paste one by one" (⇧⌘O,
  Ctrl+Shift+O), in History or the pop-up: the first goes on the clipboard, a small always-on-top
  indicator shows "2 of 5", and each step gives the next item in the order you picked them.
  ClipCraft can't see a paste you do yourself, so the queue moves on with its own shortcut,
  "Paste next, one by one" (Settings → Shortcuts; registered only while a queue runs): with
  "Paste automatically" on it pastes the current item and loads the next, with it off it only
  loads the next (paste with ⌘V yourself), and Next in the indicator does the same. Esc, Stop or
  the last item ends it, and the clipboard is cleared if it still holds the queue's item. Each item
  goes alone: a picture as a picture, a saved secret marked private and wiped after its temporary
  time, a hidden item marked private. Nothing the queue copies is saved as a History item, and a
  tour only pretends. Snippets can't be queued yet. Where the limits are (permission to paste,
  administrator windows, Wayland), the README says.
- **Folders inside folders, and snippets that are in no folder.** A snippet folder can hold
  sub-folders (one extra level). Make one with "New sub-folder" in a folder's ··· menu, move a
  folder in or out with "Inside folder" there, and drop a snippet on a sub-folder in the sidebar
  (or use "Move to folder" in its right-click menu or the Folder field in the details). A folder
  with sub-folders has an arrow that folds them away (click it, or press ← → on the folder with
  the keyboard). A "No folder" entry at the top of the list holds snippets that are in no folder.
  A sub-folder has its own shortcut and its own pop-up; a folder's pop-up shows its sub-folders'
  snippets after its own, as "Folder › Sub-folder › Title", and the tray menu lists each
  sub-folder as "Folder › Sub-folder". Deleting a folder deletes its sub-folders too and asks
  first. Exports and backups carry the tree, and importing one puts each sub-folder back in
  its folder; a flat file (Clipy's, or one from an older ClipCraft) imports as before.
  Your snippets file is not touched until you change something, and a file that uses no folders
  in folders is written exactly as before. ClipCraft 0.9.0 opening a file that does: it reads
  every folder and snippet (the sub-folders show as ordinary folders, the loose snippets in a
  folder called "No folder") and loses none of them, but the file it saves after that is flat.
- **Faster keyboard flow in the pop-up and the lists.** Press the open shortcut again while the
  pop-up is showing to move to the next item (it wraps at the end); add ⇧ (or ⌥ when your
  shortcut already has ⇧, as the default does) to go back. ⌃N and ⌃P move down and up in every
  list on a Mac, also from the search box (Ctrl+N and Ctrl+P keep their jobs, new and pin,
  elsewhere; other text fields keep their own Emacs keys). Two settings in Settings →
  Shortcuts, both off: "Paste when I let go of the shortcut keys" pastes the item the shortcut
  stepped to once you release its modifier keys (a quick tap that only opens the pop-up never
  pastes; typing, a click or any other key cancels it), and "Vim keys in lists" adds j / k
  (down / up) and h / l (the previous or next list: History and Snippets in the pop-up,
  folders and snippets in Snippets), only while no text field has the keys. On Wayland the
  global shortcut and the key-release check may not work, as the system does not report them.
- **Backup, restore and import from other apps, in Settings → Backup & import (#217).**
  *Back up now* saves everything a backup holds (settings, snippets with their pictures, the
  text of your history, and the names, never the values, of your secrets) to a folder you
  can see and change (by default `backups` in the data folder; one that iCloud Drive, Dropbox
  or Syncthing syncs works too), shows when the last backup was made, and never reuses a name
  or deletes an old backup. Each backup is read back and compared before it is kept.
  *Restore from a backup…* shows what will happen first (snippets and history to add, settings
  that differ, shortcuts that came along, secrets this computer lacks) and asks. A restore only
  adds: nothing you have is replaced or removed, the history limit is never lowered below what
  you have, and a backup of how things were is saved first (if that can't be written, nothing
  changes). Your settings are used only if the box is ticked, and never your backup folder,
  start-at-login choice, window position or tour progress. Backups from every earlier version
  restore; pins keep their title and order from this version on.
  *Import from another app* lists its sources and what each brings: **Clipy** (the snippets
  XML from Edit Snippets → Export), **Maccy** (`Storage.sqlite`: the text history with dates
  and pins, read from a copy so Maccy's file is never touched), a **text file** (one history
  item per line), a **CSV file** (a title and content column, optionally a folder: snippets;
  one column: history) and a **JSON file** (a list of texts, of objects, or ClipCraft's own
  history export). Imported history goes through the rules copied text goes through: "Don't
  save text like this", a saved secret's value, text that looks like a password or key (kept
  hidden and temporary, or left out, as Settings says), and "Copying the same thing" (an item
  already in the history is never added again, so the same file twice adds nothing).
  Nothing is removed to make room when the history is full. Snippet shortcuts from a file
  stay off until you turn them on. Every source is a plain parser with tests and a fuzz seed
  (new fuzz target `import_sources`).
- **Paste as: change a text on its way out.** For a text item or a snippet, "Paste as" in
  More actions (History) offers Trimmed, One line, lower case, UPPER CASE, Title Case, Without
  empty lines and Quoted ("> " before each line). ⇧⌘A (Ctrl+Shift+A) opens a small list in
  History, Snippets and the quick pop-up where one letter chooses (T, O, L, U, C, E, Q) and
  ⏎ takes the first; the one you used last is first. With several items picked, "Paste as…"
  changes the joined text. The item or snippet in your list is never changed, and pictures,
  saved secrets and hidden items don't offer it. Case changes follow Unicode (ß becomes SS in
  capitals).
- **Pins you can name, edit and put in order.** A pinned text item can have a Title (F2 goes to
  it in the details): it shows in the list, in the quick pop-up and in the tray menu, and the
  search finds it. Put the pins in the order you want: drag a pinned row, press ⌥↑ / ⌥↓
  (Alt+↑/↓), or use Move up, Move down, Move to top and Move to bottom in the right-click menu;
  one Undo reverts a move, and the order is kept between runs and used by the pop-up and the
  tray. "Edit text…" (⇧⌘E, the More menu or the right-click menu) changes the text of any
  text item in a sheet with Save and Cancel; the new text goes through the same checks as a
  copy (a password or key makes the item temporary, the value of a saved secret is refused), and
  one Undo brings the old text back. Settings → General → "Pinned items" can fold the pins
  into one line, "Pinned (7) ▸", that opens them (a search shows them anyway). Titles and
  order are in Export history and in backups. history.db moves to schema 3: it only records that
  the file can hold titles and places, no row is rewritten, and older ClipCraft versions will
  refuse the file instead of dropping them.
- **Pick several History items and paste them together.** In History and in the quick pop-up,
  Shift-click picks a range, ⌘-click (Ctrl-click) adds or removes one, and Shift+↑/↓ grows or
  shrinks a range, as for snippets. ⌘↑/↓ (Ctrl+↑/↓) moves without changing the picks, and
  ⇧Space on a Mac (Ctrl+Space elsewhere; ⇧Space in the pop-up) adds or removes the row under
  the cursor. Rows show their place in the order you picked them. Enter pastes the texts joined
  in that order with the separator in Settings → General (now "Between items pasted together");
  ⌘Enter only copies. The joined text is never saved as a new History item. Pictures and saved
  secrets in a selection are left out of the joined text (a secret is never joined into plain
  text), and the message says which. Delete (⌘⌫) removes all the picked items, and one Undo
  brings them back in their places. Pin, Make temporary and Add to snippets act on the whole
  selection, from the keys, the right-click menu or the panel that replaces the details. Esc
  clears the picks first. Screen readers hear "2 of 3 selected" on a row and "3 selected" when
  the picks change. The paste queue ("paste one by one") is a separate, later step (#257).
- **Links: open, copy clean, see the host.** An item that is one web address shows its host
  and the start of its path in the list (`github.com · /user/repo/…`). Its details have three
  actions: Open in browser (⌘L), Copy without tracking (⇧⌘L: removes `utm_*`, `fbclid`,
  `gclid` and the other click ids, and keeps every other parameter and the `#` part) and Copy
  as Markdown link (⇧⌘M). They work in the window and in the pop-up. Opening a link is the one
  thing that reaches the network, and only happens when you ask; Enter still copies or pastes
  the address as it is. Nothing is fetched to draw a link (no icon, no page title). A hidden
  item, or an address with a user name or password in it, gets none of these actions.
- **More colour formats, and copy a colour as HEX, RGB or HSL.** An item that is only one colour
  gets a swatch in the list, the pop-up, the menu bar menu and the details: `#fff`, `#ffff`,
  `#3999D8`, `#3999D8CC`, `rgb()` / `rgba()` and `hsl()` / `hsla()`, in the comma and the space
  syntax, in any case. A colour with some transparency is drawn over a checkerboard. The
  details show a large swatch and the colour as HEX, RGB and HSL, each with a Copy button
  (⇧⌘H, ⇧⌘R, ⇧⌘G, also in the pop-up), and More actions has "Paste as" HEX, RGB or HSL; the item
  itself never changes, and Enter still pastes it as copied. Text that only contains a colour
  gets nothing. Settings → Types has two more spellings, both off: hex without the `#`
  (`3999d8`) and the CSS colour names (`tan`). As on the web, `#123` is a colour, so a short
  issue number gets a swatch too. A colour code is no longer taken for a password: `#3999d8cc` and
  `rgb(57,153,216)` stay in the history instead of being hidden and expiring.
- **See what is really in a text.** Settings → Appearance → "Show spaces and line breaks at
  the ends" draws ␣ (space), ⇥ (tab), ↵ (line break) and ⍽ (non-breaking space) in a quiet
  colour at the start and end of a copied text, in the list and in the details, and the
  details say when a text "Ends with a line break". Display only: the text is unchanged, and a
  text with marks can't be selected in the details while they show. Off by default.
- **A quiet sign when a copy is saved.** Settings → Menu bar → "Blink the icon when a copy is
  saved" and, separately, "Play a sound when a copy is saved" (both off). A copy that is left
  out (an ignored app or pattern, saving paused, "Ignore next copy") dims the icon once
  instead and plays no sound. With Reduce motion the blink is one short, steady change.
  Nothing appears on screen.
- **Hide ClipCraft from screen sharing and recordings.** A new option under Settings → Privacy &
  secrets keeps the window and the pop-up out of screen sharing, screen recordings and your own
  screenshots, on macOS and Windows. It is off by default, About → "Is everything working?"
  says whether it took effect, and the Privacy tour points at it. Linux can't do this, so the
  option is shown as unavailable there.
- **More snippet placeholders (#225).** Besides `{date}`, `{time}` and `{clipboard}`:
  `{date:long}` (25 November 2026, in the language of the app), `{date:short}`, `{date:iso}`
  and `{time:long}` (14:05:09); offsets such as `{date+7d}`, `{date-1w}`, `{date+1m}`,
  `{date+1y}`, `{time+2h}` and `{time-30m}`, with a format too (`{date+7d:long}`);
  `{ask:Label}`, which opens a small sheet before pasting (Enter goes to the next field and
  pastes from the last, ⌘Enter pastes, Esc cancels and nothing is pasted; the same label is
  asked once, also across snippets pasted together); and `{cursor}`, which puts the caret back
  at that point after the paste by pressing the left arrow (it needs the permission that
  pasting for you already needs, a few apps ignore it, it counts characters the way a caret
  steps, and it can be turned off in Settings → General). `{{` in front of a placeholder writes
  it as text (`{{date}` pastes `{date}`). Anything else between braces is pasted as written, so
  snippets you already have paste exactly as before, including other tools' templates
  (`{{name}}`, `${{ secrets.TOKEN }}`, `{{> header}}`). The Insert buttons in the snippet editor list the
  new ones.
- **Spanish, German and French.** Settings → Appearance → Language lists each language in its
  own words (Español, Deutsch, Français), and "Match system" follows es, de and fr system
  languages. The clipboard words follow Maccy and Clipy (see `i18n/GLOSSARY.md`). A native
  speaker's review of each language is welcome (#235).
- **Adding a language is a file, not Rust code.** Every language is now one file in `locales/`
  and one line in `src/i18n.rs`; CONTRIBUTING.md has "Add a language" in five steps. The tests
  check every language for untranslated, repeated and mismatched lines and for layouts that
  overflow (#235).

### Changed
- **Snippets are one file per folder (#273).** Instead of one `snippets.json`, each snippet folder
  is a file in a `snippets` folder of your data folder, named like the folder in the app
  (`Respostas rápidas.json`, accents and spaces kept), with a sub-folder's file inside a folder
  named after its parent (`Python/Django.json`) and the snippets that are in no folder in
  `_top-level.json`. You can send one file to a teammate, keep them in git and read the diffs,
  or restore one folder from a backup of your own. Characters a file system can't hold
  (`/ \ : * ? " < > |`), Windows reserved names (`CON`, `NUL`, `COM1` …) and leading or trailing
  dots and spaces become `_`; two folders with the same name (in any case) get ` (2)`; a name
  that starts with `_` gets ` (folder)` added. The `id` inside a file is what identifies the
  folder, so a renamed or copied file still works (a second file with the same `id` is kept as a
  folder of its own). Only the files that changed are written, each through a temporary file and
  a rename; renaming or moving a folder renames or moves its file in one step; a deleted
  folder's file is removed only after the save that deleted it worked; a file that can't be read
  is set aside as `<name>.unreadable-<time>` and named in a notice, and only its own folder is
  missing. Backups, exports and imports keep their format (a backup still holds all snippets in
  one file), and restoring one writes folder files. Snippet pictures stay in `images`.
  **Moving over, once:** the first time this version starts, it writes a file per folder, reads
  them back and compares them with what it had, then renames `snippets.json` to
  `snippets.json.migrated` (it is kept, never deleted). If anything goes wrong it keeps using
  `snippets.json`, says so in About → "Is everything working?" and tries again at the next start.
  **Going back to 0.9.0:** it doesn't know the `snippets` folder, so it shows no snippets (they
  are still on disk). Quit ClipCraft, rename `snippets.json.migrated` back to `snippets.json`
  and start 0.9.0; snippets changed since the move are only in the `snippets` folder. Move the
  `snippets` folder out of the data folder too (keep it as a copy): a version with files uses the
  `snippets` folder whenever it is there and ignores `snippets.json`, so changes made in 0.9.0
  would not show after you update again.
  Changes made to the files while ClipCraft is running are not picked up until it starts again.
- The language choice is a drop-down (six choices no longer fit one row), in Settings and in the
  welcome. `CLIPCRAFT_LANG` takes `en`, `pt`, `es`, `de` or `fr`.
- The two sentences that listed the languages ("English, Português, or match your system." and
  "…in English and Portuguese") no longer name them, so the text and its Portuguese changed too.
- **⌘-click (Ctrl-click) on a History item now adds it to the picks** instead of copying it, in
  the window and in the pop-up, as on snippets. To copy without pasting, use ⌘Enter (Ctrl+Enter),
  the Copy only button or Copy only in the right-click menu. The Settings → Shortcuts text says so.
- The README and the website show the Coral default and say seven accent colours; the contrast check
  (`tokens.py`) now covers the hover and pressed fill of every accent and the danger button (#242).

### Fixed
- **Copied checksums are no longer treated as secrets.** A bare MD5 (32 characters) or SHA-256
  (64 characters) hash stays in the history, like a git commit hash. It is still secret when a
  word such as `key`, `secret` or `token` comes right before it, or with a `0x` prefix.
  `Authorization: Missing credentials` and `SECRET_NAME=my-app-secret` are not secrets either.

## [0.9.0] - 2026-12-04

### Added
- **⌘F (Ctrl+F) finds the search box on every screen.** On History, Snippets, Secrets and in
  the pop-up, it puts the focus in the search box and selects its text, so you can type over
  the old query. It works from a row, a chip or another text field (what you typed there is
  kept), and in the pop-up it also shows the search field when Settings has it off. ⇧⌘F still
  formats code.

- **Pick several snippets and paste them together.** On the Snippets screen and in the quick
  pop-up, Shift-click picks a range, ⌘-click (Ctrl-click) adds or removes one, and Shift+↑/↓
  grows or shrinks a range. ⌘↑/↓ (Ctrl+↑/↓) moves without changing the picks, and ⇧Space on a
  Mac (Ctrl+Space elsewhere; ⇧Space in the pop-up) adds or removes the row under the cursor.
  Rows show their place in the order you picked them. Enter pastes them joined in that order;
  ⌘Enter only copies. Each snippet fills its own placeholders, and the joined text is never
  saved as a History item. Settings → General has "Between snippets pasted together" (New line,
  Blank line, Space or Nothing). On the Snippets screen, ⌘⌫ deletes all the picked snippets after
  one question, and one Undo brings them back. Esc clears the picks first. Screen readers hear
  "2 of 3 selected" on a row and "3 selected" when the picks change.

- **Put your snippets in the order you want.** On the Snippets screen, press on a row and drag
  it (move a few points, or hold a moment first) to a new place: a line shows where it will
  land, and Esc cancels. Dropping it on a folder in the sidebar moves it to the end of that
  folder. ⌥↑ and ⌥↓ (Alt+↑/↓) move the selected snippet one place when the list, not a text
  field, has the focus, and the right-click menu has Move up, Move down, Move to top, Move to
  bottom and Move to folder. With several snippets picked, dragging one moves them all as a
  block. Reordering works inside one folder while the search box is empty; in All and while
  searching it is off, with the reason on hover. One Undo (⌘Z, or the toast) reverts a move. The
  new order is the one used by ⌘1–9, the pop-up and each folder's own pop-up, and it is kept
  between runs. Click, double-click and right-click on a row work as before.

### Changed
- **Coral is now the default accent** for new installs, matching the icon; saved accent choices
  remain unchanged.
- **Snippet rows select when you release the mouse button**, not when you press it, so a press
  that turns into a drag does not select first. In the quick pop-up, ⌘-click (Ctrl-click) on a
  snippet now adds or removes it from the picks instead of copying it; ⌘Enter still copies,
  and ⌘-click on a History item still copies only. Plain ↑/↓ on the Snippets screen and in the
  pop-up goes back to one selected row; ⌘↑/↓ moves without losing the picks.

## [0.8.2] - 2026-12-02

This release fixes the findings of an independent security review, signs updates, and gives
ClipCraft a new icon. Your history, snippets, secrets and settings are untouched. On macOS,
this update asks once more for the Accessibility (paste) permission and, the first time you
use a saved secret, for Keychain access; from now on those should carry over to later updates.

### Changed
- **macOS builds are signed with a stable project certificate.** Releases are now signed
  with ClipCraft's own release certificate instead of a one-off signature, so the
  Accessibility (paste) and Keychain permissions should carry over to future updates. The
  update to this version asks for them once more. macOS still warns the first time you open
  ClipCraft, until it is signed with an Apple Developer ID. An installed copy now only
  accepts updates signed with the same certificate. The public certificate is in
  `packaging/macos/clipcraft-release-signing.crt`. (#55)
- **New app icon: an illustrated clipboard** on a warm coral tile, with a blue selected row.
  Small sizes are drawn separately so they stay sharp, and the macOS menu-bar mark follows the
  same design (still a single colour that the system tints).

### Security
- **Updates are now signed and checked against keys built into the app.** Each release's
  `SHA256SUMS.txt` is signed with the ClipCraft release key (`SHA256SUMS.txt.minisig`,
  minisign), and "Download and install" installs a new version only when that signature is
  valid for one of the two keys built into ClipCraft and names that exact version. A release
  without a valid signature isn't installed; About says so and points to the release page.
  Fixes findings from a security review.
- **Password managers' clipboard marks are honoured on Windows and Linux.** Passwords that
  KeePass, KeePassXC, 1Password, Bitwarden and others mark as private are now treated as
  confidential (or not recorded at all) on Windows and Linux too, not only on macOS, instead
  of relying on ClipCraft's own guess.
- **Secrets and sensitive items ClipCraft copies are marked as private.** Win+V history, the
  cloud clipboard, Universal Clipboard, Klipper and other clipboard managers now leave them
  alone.
- **Deleted text no longer lingers in the history file.** After Clear history, Save to
  Secrets, Make temporary and on quit, ClipCraft now overwrites what was removed in
  `history.db` and empties its log, so the old text can't be read back from the file.
  Fixes findings from a security review.
- **Your data folder is private to your account.** On macOS and Linux the ClipCraft folder
  and every file in it (history, pictures, settings, snippets), as well as exports and
  backups, are now readable only by you; an existing folder is tightened at start.
- **A pending clipboard wipe now happens on quit.** A secret or temporary item still on the
  clipboard is wiped when ClipCraft quits or restarts to update, instead of staying there.
- **Pictures marked confidential are no longer saved to disk** unless Settings → Types says
  to save confidential copies like anything else.
- **More secrets are recognised when you copy them.** Long hexadecimal keys, more kinds of
  access tokens (GitHub, Stripe test keys, npm, Hugging Face, Slack app tokens, AWS temporary
  keys and others), passwords inside links such as `postgres://user:password@host`,
  `Authorization`/`Bearer` headers, `.env` lines such as `API_KEY=…`, and private keys of any
  size are now treated as secret keys. A git commit hash (40 characters) and IDs such as UUIDs
  are not, and a UUID is no longer mistaken for a password.
- **The Linux updater only replaces ClipCraft's own AppImage.** A ClipCraft started from
  another application's AppImage (a terminal or launcher) no longer treats that application's
  file as its own when updating or when "Start when I log in" is turned on.
- **"Open the release page" opens only this project's release pages**, also when the address
  contains encoded characters.
- **macOS builds without a Developer ID now use the hardened runtime**, so other programs
  can't load their code into ClipCraft and use its permissions.
- Releases are now published only from commits on the main branch.
- **Shortcuts in an imported snippets file no longer turn on by themselves.** After an import,
  ClipCraft asks once whether to turn on the shortcuts that came with the file, listing them;
  restoring your own backup is a single click on "Turn them on", and the default answer keeps
  them off. Shortcuts that are a plain key (such as Enter or Space) or a combination the
  system relies on (such as ⌘C, ⌘V, ⌘Z, ⌘Q, ⌘Tab or ⌘Space, the Ctrl versions of the editing
  keys, Alt+Tab and Alt+F4) are never accepted, whether they come from an import, are recorded
  in Settings, or are already in your stored settings or snippets. The import message says how
  many shortcuts came with the file and what happened to each. Recording a combination that
  isn't allowed now says why under the box. Launcher keys such as ⌥Space and ⌃Space stay
  allowed.
- **Imports have size limits.** A file larger than 256 MB, or whose pictures add up to more
  than 1 billion pixels, is refused with a message saying so, instead of using up memory.
- **The tools that build the Linux AppImage are pinned and checked.** linuxdeploy, its
  AppImage plugin (which includes appimagetool), the AppImage runtime and AppRun are now
  fixed versions whose SHA-256 is checked before use, and the packages are built without
  network access, instead of fetching whatever "continuous" build was newest.

### Fixed
- **The Linux AppImage builds again.** A new upstream appimagetool refused the AppImage's
  start script because of its file mode, so no AppImage was produced.

## [0.8.1] - 2026-11-29

### Fixed
- **Settings no longer reset after an out-of-range number.** A value too large for a number
  in `settings.json` (for example `"ui_scale": 1e39`) was saved back in a form ClipCraft
  couldn't read, so on the next start the whole file was set aside and every setting went
  back to its default. Now only that value goes back to its default, and the rest of your
  settings are kept. (#199)

### Changed
- **Fuzz testing and static analysis.** The code that reads outside input (imports and
  backups, `settings.json`, the update check and its checksums) is fuzzed with cargo-fuzz on
  every change to it and weekly, and CodeQL scans the Rust code and the workflows. (#198,
  #199)

## [0.8.0] - 2026-11-29

This is ClipCraft's first public release: the repository is open, and installers for macOS,
Windows and Linux are published on the Releases page. ClipCraft can now download and install
its own updates. Nothing needs to be set up again, and your history, snippets, secrets and
settings are untouched.

### Added
- **Download and install an update from About.** When a newer version is out, Settings →
  About offers "Download and install". ClipCraft downloads the installer for your system in
  the background, with progress and Cancel, checks it against the release's published SHA-256
  checksums, and never installs a file that doesn't match. When it's ready, "Restart to
  update" swaps in the new version (macOS, Linux AppImage) or runs the installer (Windows);
  nothing restarts until you press it. A `.deb` is handed to your system's software installer
  instead. If anything fails, your current version stays exactly as it was. Downloads only
  come from GitHub over HTTPS. (#75, #195)
- **Public source and published releases.** The repository is now public, with a code of
  conduct, contributing guide, security policy and CODEOWNERS. Every tagged version is
  published as a GitHub release with the four installers (`ClipCraft_<version>_universal.dmg`,
  `ClipCraft_<version>_x64-setup.exe`, `ClipCraft_<version>_x86_64.AppImage`,
  `clipcraft_<version>_amd64.deb`), a `SHA256SUMS.txt` file, and a signed build-provenance
  attestation for each file. README → "Verifying downloads" shows how to check them. (#193,
  #194)

### Changed
- **Hardened CI.** GitHub Actions are current and pinned to commit SHAs, on the macOS 26 and
  Ubuntu 26.04 runners; every job starts with a read-only token, and release builds use no
  cache. OpenSSF Scorecard, actionlint and zizmor check the workflows. The Linux packages are
  still built on Ubuntu 22.04 and checked to need no glibc newer than 2.35, and the macOS
  build is checked to run on macOS 11 on both Apple Silicon and Intel. (#81, #82, #194)
- **Dependency advisories.** The weekly RustSec check also runs on pull requests that change
  dependencies, and fails both on a new advisory and on an ignored one that no longer applies.
  The remaining ignored "unmaintained" notices for Linux crates are documented with their
  upstream links. (#84)
- **Secrets keep working across keyring versions.** CI now checks, on real macOS Keychain,
  Windows Credential Manager and Linux Secret Service stores, that secrets saved by older
  versions of ClipCraft are read, changed and deleted correctly by this one, and stay
  readable by the old code. (#85)

### Known issues
- **The macOS and Windows installers are not code-signed yet.** Your system warns you the
  first time you open them; README → Install shows how to get past it. Only do that for files
  from this repository's Releases page, and check them as described under "Verifying
  downloads". Signing comes once the certificates are in place. (#55, #56)

## [0.7.1] - 2026-11-28

This release fixes where the full window opens after a tour. Nothing needs to be set up again,
and your history, snippets, secrets and settings are untouched.

### Fixed
- **The full window keeps its own place after a practice tour.** Pressing a snippet-folder
  shortcut while a tour's practice pop-up was showing used to save the pop-up's place and size
  as the full window's, so the window opened small and in the wrong spot next time. Now the
  window stays a pop-up while your real data comes back, and the full window keeps its own
  place and size. (#190)

## [0.7.0] - 2026-11-27

This release completes the in-app tours: Settings → Help now has 24 tours, one for every flow
in ClipCraft. Nothing needs to be set up again, and your history, snippets, secrets and
settings are untouched.

### Added
- **A tour for everything.** Settings → Help (F1, or ⌘? on macOS) now lists 24 tours,
  grouped as Start here, Everyday, Keep things safe, Make it yours, and Moving and
  maintenance. Each one points at the real button, waits for you to try it, and can be
  skipped, left and resumed later. (#180, #181, #185)
  - **Practice tours** for the pop-up, using an item, search and filters, pins, temporary
    items, secrets, snippets, deleting and Undo, the detail panel and pictures. Like the
    welcome tour, they run in practice mode with sample items: nothing you do there changes
    your history, snippets or secrets, writes to the clipboard or touches your system's
    keychain. Anything you really copy meanwhile is saved as usual. (#180, #181)
  - **Tours of your own app** for privacy controls, appearance, shortcuts, closing to the
    menu bar or tray, import and export, the pop-up's options, updates, "Is everything
    working?", restoring factory settings, starting fresh with an unreadable history, what
    gets saved, the order of the history, and the menu-bar menu. They never export, import,
    reset or check for updates for you: they only show you where. (#185)
  - **Put back what I had.** The Appearance, Shortcuts, Pop-up, Types, Order and Menu bar
    tours let you change real settings. If you did, their last step lists what changed and
    offers to put back only those settings. Leaving the tour early keeps your changes. (#185)
- **Tours offered when you need them.** The first time you open Secrets, Snippets or
  Appearance, see your first temporary item or picture, or use the pop-up, a small card may
  offer that tour. You get at most one card per run of ClipCraft, and a tour you pass by
  twice isn't offered again. "ClipCraft is still running" gets **Show me how it works**,
  and the banner for an unreadable history gets **What happened?**. A welcome tour left
  unfinished is offered once more. New and Updated badges in Help, and a dot on the Help
  button, show what you haven't seen yet. To stop the offers, click **Don't offer tours** on
  the card or turn off "Offer tours when I open something new" in Settings → Help. (#179)

### Fixed
- **Enter in a picture's Name field no longer uses the picture.** Pressing Enter after typing
  a name used to copy (and maybe paste) the picture. Now it just finishes the name. History's
  other list keys (⌘1–9, ↑ ↓, ⌘P) also leave any text field other than the search box alone,
  in History, the pop-up, Snippets and Secrets. (#183)
- **⌥⏎ and ⇧⏎ work in History.** With their options on in Settings → Advanced, ⌥⏎ (Alt+Enter)
  deletes the selected item and ⇧⏎ pastes it and then deletes it. Before, a plain Enter took
  these keys first, so nothing was ever deleted. Settings → Shortcuts now describes ⌥⏎
  correctly too. (#183)
- **Esc in a text field only ends the editing.** Pressing Esc while naming a picture or typing
  in any field other than the search box used to hide the window or close the pop-up. Now it
  just leaves the field. Esc in the search box, or with nothing focused, works as before.
  (#186)
- **Tours look right in every theme, language and window size.** The ring around the status
  bar's Help and keyboard buttons is no longer cut off at the window's edge. The keys in a
  card's "Try it" line move to the next line instead of running past the card's edge
  (Portuguese). A card no longer covers an error or Undo message. Settings steps whose
  button is lower on the page wait for it to scroll into view. And F1 (⌘? on macOS) now opens
  Help from the pop-up too, in the full window. (#188)

### Changed
- **For contributors:** the tour hooks (`CLIPCRAFT_OPEN_TOUR`, including `offer:` and
  `putback:`, `CLIPCRAFT_TOUR_PHASE`, `CLIPCRAFT_TOURS` and `CLIPCRAFT_PRACTICE`) render any
  step of any tour, and ARCHITECTURE.md explains how tours, practice mode and its guards fit
  together and how to add a tour. Tests check every step's anchor, every step's action, and
  that no tour touches your data. (#187)

## [0.6.5] - 2026-11-27

This release adds a guided tour and a Help page. Nothing needs to be set up again, and your
history, snippets, secrets and settings are untouched.

### Added
- **A welcome tour.** The welcome sheet now has a **Show me around** button. It starts a short
  tour that shows you how to copy, open your history from anywhere, pick an item and pin it.
  The tour runs in practice mode with sample items, so it never touches your real history,
  snippets, secrets or clipboard. (#173)
- **Settings → Help.** A new page lists the tours, each with its progress (not started, Step n
  of m, Done or Skipped). You can start, resume or replay a tour from there, turn tour offers
  on or off, and reset tour progress. It also links to the keyboard shortcuts, the welcome
  sheet and the release notes. (#177)
- **A Help button and shortcut.** The status bar has a Help button, and F1 (or ⌘? on macOS)
  opens Help from anywhere in the window. (#177)

### Fixed
- **The main window keeps its size when the pop-up closes.** Each time the pop-up opened and
  closed, the main window grew by the height of its title bar. (#174)

### Changed
- **For contributors: sturdier test pictures and checks.** `--screenshot` runs retry and give
  up after 30 s instead of hanging, and the checks that keep practice mode away from your real
  data are stricter. Nothing changes for you. (#152, #167, #171, #176)

## [0.6.4] - 2026-11-27

This release finishes the new look from 0.6.3. Nothing needs to be set up again, and your
history, snippets, secrets and settings are untouched.

### Changed
- **The new app icon on the About page.** Settings → About now shows the same icon as your
  Dock, taskbar and menus, in place of the old drawn badge. It stays sharp on Retina screens
  and at every Windows display scale. (#149)

## [0.6.3] - 2026-11-27

This release gives ClipCraft a new look in your Dock, taskbar and menus. Nothing needs to be
set up again, and your history, snippets, secrets and settings are untouched.

### Changed
- **A new app icon.** A clipboard on a blue glass tile, in Slate's colours. The small sizes
  (16 to 48 px) are drawn by hand so they stay sharp on every system. On Linux the icon now
  also comes in 22 and 24 px and as a scalable picture; on Windows it comes in every size the
  system asks for (16 to 256 px). (#147)

## [0.6.2] - 2026-11-27

This release makes saving quieter and sturdier. Nothing needs to be set up again, and your
history, snippets, secrets and settings are stored exactly as before.

### Fixed
- **The window never pauses to save.** Saving now happens in the background: the window keeps
  drawing and new copies keep coming in while your changes are written to disk. Reading or
  saving a secret in the system vault (which may ask for your password) and reading the
  clipboard no longer hold up the rest of the app either. A snippets, settings or secrets file
  that didn't change isn't written again. (#126)
- **A failed save is no longer silent, and it is tried again.** When your changes can't be
  saved (a full disk, a read-only folder), ClipCraft tells you once, keeps the changes, and
  tries again every few seconds until it works. This covers the history, snippets, settings,
  the names of your secrets, pictures and the fingerprint key. "Export history…" now says so
  when the file can't be written. Files are also flushed to disk before they replace the old
  ones, so a power cut can't leave an empty file. (#128)
- **Changes are never lost when you quit.** Quitting waits until your last changes are on
  disk, even if a save was still running in the background. (#126)
- **One unexpected error no longer takes ClipCraft down.** A problem in one part of the app
  (say, an odd item on the clipboard) used to make every later step fail, close the window and
  skip the save on quit. ClipCraft now carries on, keeps watching the clipboard, and still
  saves. (#126)
- **The fingerprint key is no longer wrongly kept for one session only.** When the key
  couldn't be written at start and two saves ran at nearly the same moment (for example,
  quitting during a save), ClipCraft could decide the key wasn't saved although the file held
  it. A key file that holds this exact key now counts as saved; a different or unreadable key
  file is still never written over. (#143)

### Changed
- **Searching a long history in Pattern or Mixed mode is faster.** The pattern is worked out
  once per search instead of once for every item; the results and highlights are the same.
  (#131)
- **For contributors: the code is reorganised.** Each screen now keeps its own state next to
  the code that draws it, `app.rs` is split into smaller files, errors are typed, and
  `--screenshot` pictures pin the clock (`CLIPCRAFT_NOW`) so two pictures of the same screen
  are identical. Nothing changes for you. ARCHITECTURE.md has the details. (#125, #128, #131)

## [0.6.1] - 2026-11-27

This release is about keeping your data safe. Nothing needs to be set up again.

The first time 0.6.1 starts, it upgrades your history database in place: `history.db` now
records a schema version, and the upgrade adds it. Nothing is lost. Your history, snippets,
secrets and settings stay as they were. If the upgrade can't finish, the file is left exactly
as it was.

### Security
- **Secret fingerprints now use a keyed hash.** The fingerprints in `secrets.json` that
  recognize a copy of a saved secret are now HMAC-SHA256 with your existing
  `fingerprint.key`, and a new key comes from the system's secure random source. Fingerprints
  saved by 0.6.0 still work: each secret gets its new one the next time you use it or copy
  it. (#127)
- **`fingerprint.key` is private from the moment it is made.** Before, it was written first
  and made private afterwards. (#132)
- **Test settings no longer reach a normal session.** A `CLIPCRAFT_*` variable left in your
  environment could open another screen, switch to Portuguese, or (`CLIPCRAFT_TEST_RECORD`)
  quit on the next key press. These variables now work only in `--screenshot` runs.
  `CLIPCRAFT_DATA_DIR` still works as before. (#129)

### Fixed
- **Saved hashes no longer depend on the Rust version that built ClipCraft.** The hashes in
  `history.db` that find a copy already in your history now use a fixed algorithm. It gives
  the same values 0.6.0 saved, so nothing is copied twice after the upgrade. (#127)
- **A data file ClipCraft can't read is no longer replaced.** If `snippets.json`,
  `secrets.json` or `settings.json` can't be opened (no permission, a disk error), ClipCraft
  uses the defaults for that session, says once that the file couldn't be read, and leaves
  the file as it is. Before, the next save wrote the defaults over it. An unreadable
  `fingerprint.key` is no longer replaced either, so copies of your secrets are recognized
  again once it can be read. (#132, #134)
- **A damaged data file is kept aside.** If one of those files opens but can't be understood,
  ClipCraft renames it to `<name>.unreadable-<number>` and starts that file fresh. Before, it
  was overwritten, which could lose every snippet or the names of every secret. (#132)
- **A history ClipCraft can't read is no longer shown as empty or written over.** If
  `history.db` can't be opened (no permission, a damaged file, locked by another program) or
  can't be read to the end, ClipCraft says so once, keeps that session's history in memory
  only, and leaves the file exactly as it is. Before, the history looked empty with no notice,
  a stray `history.json` was written next to it, and new items could be written over rows
  that hadn't been read. A missing `history.db` is still made new. (#135)
- **A history that fails to open is never changed.** ClipCraft first looks at `history.db`
  without writing to it, and keeps an upgrade only if every item then loads. A log left next
  to it by a crash (`history.db-wal`) is no longer folded into a file that then can't be
  read. New items also no longer reuse the number of a picture left in `images/`. (#137)

### Changed
- **The history database has schema versions.** Changes to `history.db` are numbered steps,
  run once each and in order, and a step that fails leaves the file as it was. A history
  saved by a newer ClipCraft is not opened by an older one: it is left as it is, and a notice
  says so. (#135)
- **A way out of a history ClipCraft can't use.** When `history.db` can't be read or was
  saved by a newer ClipCraft, History shows a banner with **Start fresh…** (also in Settings
  → Advanced: "Set the old history aside and start fresh…"). After you confirm, it renames
  `history.db` and its `-wal` and `-shm` files to `history.db.unreadable-<number>`, deletes
  nothing, and starts a new history with what you copied that session. The README has a new
  "If your history can't be read" section with the steps by hand. (#137)
- **New documentation.** The README is rewritten, with install steps for each system, and
  there are new contributing, security and architecture guides. (#124, #133)
- **Building from source needs Rust 1.95 or later.** (#132)

## [0.6.0] - 2026-11-26

ClipCraft has a new look, "Slate". When you open it, the first thing you will notice is a
sidebar on the left where the tabs at the top used to be, and a new set of six colour themes.
Your accent colour, glow, glass panels and background are kept, and so are all your saved
settings, history, snippets and secrets. Nothing needs to be set up again.

The version number goes from 0.4.4 to 0.6.0. Version 0.5 (updates) is not finished yet and
will come later.

### Changed
- **A new look: "Slate".** Every screen, dialog, menu and message has been redrawn, and
  everything that was there before is still there. (#102–#110)
  - A sidebar replaces the tabs at the top. It holds History with its filters and counts,
    Snippets with its folders, Secrets, and the Settings sections. The list sits in the middle,
    a detail panel on the right and a status bar at the bottom. The status bar shows the last
    copy, the key hint and the "Open from any app" shortcut, and has a button for the shortcut
    strip. "Saving copies" is a switch at the foot of the sidebar.
  - In a narrow window (below 860 points) the sidebar becomes an icon rail. History's filters,
    the snippet folders and the Settings sections each become a pop-up button.
  - Six colour themes: Light, Dark, Midnight, Sepia, Forest and High contrast. A System card
    follows your computer. Six accent colours are available in Light and Dark. Glow, glass
    panels and the grid still work in every theme except High contrast. Every pair of colours
    reaches WCAG AA contrast, and a test checks this.
  - The interface font is Inter, now bundled on every system. Line icons are new and drawn the
    same everywhere; the emoji icon set is still a setting.
  - History, the quick pop-up and Secrets share one row layout and one detail panel. The panel
    uses the same words everywhere: Copied, Last used, Times used, Size, From.
  - The Snippets folder settings moved into a "Folder" pop-over (the ··· button): name,
    shortcut, "Show in the menu-bar menu", Import…, Export… and Delete folder. Deleting a
    folder, a snippet or a secret asks again in place.
  - Settings is laid out without cards. Themes are seven picture cards. "By hand ▾" is now the
    keyboard button "Type the shortcut". Settings → Shortcuts shows how an item is used,
    including the hold ⌥ / ⇧ choices, and lists every key in two columns.
  - The welcome is one sheet of three pages (two outside macOS). The "Paste blocked" banner is
    one line with a "Fix…" button.
  - Dialog buttons follow each system's order. Text is never smaller than 11 points, and click
    targets are never smaller than 32 points. Every hand-drawn control has a screen-reader name
    and a visible focus ring.
- Your settings file loads unchanged, so your theme (Light, Dark or System), accent colour,
  glow, glass panels, background and every other choice stay as they were. Your history,
  snippets and secrets are not changed. The only new setting is the colour theme. New installs
  start with Blue, no glow, solid panels and a plain background.

### Fixed
- Importing a snippets file from a folder's ··· pop-over now adds the snippets to that
  folder. Before, it added the file's folders as new folders, so exporting a folder and
  importing it back made a copy with the same shortcuts. Snippets that are already there are
  skipped. A shortcut that something else already uses is left empty, and the message says so.
  (#110)
- ⌘-click (Ctrl-click) on a History row copies the item without pasting, as in the pop-up.
  (#110)
- Picture snippets keep their picture when exported and imported back: the export now
  includes the picture, and a full backup's snippets and folders can be imported too.
  Export files from earlier versions still import. (#120)
- With ⌘ held long enough to show the shortcut strip, a ⌘-click on a row under the strip now
  reaches the row instead of the strip. (#122)

## [0.4.4] - 2026-11-26

### Security
- Replaced the unmaintained chrono date library (RUSTSEC-2026-0543) with jiff. Your saved
  history, snippets and settings are unchanged, and dates look the same as before. (#83, #97)

### Fixed
- A selected row in History and Snippets keeps its text easy to read (4.5:1 contrast),
  whatever is behind the window. (#90, #96)
- When opening a link, the data folder or System Settings fails, an error message now says
  so. (#99)
- The data-folder button opens only real folders. (#99)

### Changed
- The README's steps for fixing the paste permission now follow the troubleshooting order.
  (#99)

## [0.4.3] - 2026-11-25

### Changed
- The local macOS build script checks that the signing certificate is trusted, and explains
  how to fix the paste permission when it is not. (#94)

### Fixed
- On macOS, the "Open Accessibility settings" button, the release and About links, and the
  data-folder button now open without being blocked. (#94)

## [0.4.2] - 2026-11-25

### Added
- ClipCraft can tell you when a new version is out. Once a day it checks this project's
  GitHub Releases, or you can check any time with "Check for updates" in Settings → About
  or in the menu-bar / tray menu. About shows the new version with its release notes and a
  link to the release page. A small dot on Settings and a line in the tray menu point to it,
  and there are no pop-ups. (#74, #91)
- The check sends one request whose User-Agent holds only the app version and the system
  name. It never sends anything you copied. Switch it off with "Check for updates
  automatically" in Settings → Privacy & secrets. The welcome and About now say this.
  (#74, #91)
- When ClipCraft is not allowed to paste yet, a new line explains what to do if the switch
  in System Settings is already on: remove ClipCraft from the list with −, then press "Ask
  for permission" again. Settings → About now has an "Ask for permission" button too. (#92)

### Changed
- Local macOS builds are now signed with a local signing identity when one is set up, so
  macOS keeps the paste (Accessibility) permission and Keychain grants across updates.
  Before, every rebuild looked like a new app and the permission had to be given again.
  (#92)

### Fixed
- Pressing Tab onto a History filter chip that is partly hidden in a narrow window now
  scrolls the chip row so the chip is fully visible, clear of the ‹ › buttons. (#89)
- A keyboard focus ring no longer shows while the window is in the background when
  `CLIPCRAFT_TAB` happens to be set outside a `--screenshot` check. (#89)

## [0.4.1] - 2026-11-25

### Security
- Updated the `url` library to 2.5.9, which fixes a crash on specially crafted web
  addresses (RUSTSEC-2026-0592). (#86)

### Changed
- Updated the libraries ClipCraft is built on, including the database, tray menu and
  keychain libraries. (#86, #87)
- Your saved secrets stay where they were, because the keychain names are unchanged.
  (#87)
- On Linux, ClipCraft reaches the system keyring without libdbus. (#87)

## [0.4.0] - 2026-11-25

Covers the 0.4 "Accessibility and polish" milestone. The rest of the 0.4 polish already
shipped in 0.3.0, marked "0.4" there.

### Added
- Screen readers read the name of every button, tab, chip, row and switch, and say
  whether it is on, off or selected. Hidden items are read as "Hidden item", and secrets by their name
  only. (#41)
- A focus ring shows which control has the keyboard focus, and Tab moves through the
  screen in the order you see it, including a row's pin and bin. (#41)

### Changed
- Enter presses the button that has the focus. In a list, Enter still uses the selected
  item. (#41)
- Text has stronger contrast in the light and dark themes with every accent, including
  weak text, pinned, temporary, error and success colors. (#41)
- No text is smaller than 11 pt. (#41)
- Text fields, drop-downs and the shortcut box are 32 pt high, like the buttons. (#41)

### Fixed
- The app picker fits small windows, down to 760×480. (#41)

## [0.3.0] - 2026-11-25

Covers the 0.1.1 "Don't lose data", 0.2 "First impression" and 0.3 "Clarity and
consistency" milestones. It also already includes some of the 0.4 polish work, marked
"0.4" below.

### Added
- Undo after deleting an item from History or a snippet, from every way of deleting. (#3)
- Revealed secrets and hidden items are masked again after 10 seconds, when the window
  hides, or when you switch to another app. A countdown ring shows next to "Hide". (#10)
- "Change value…" for a saved secret. It keeps the name, dates, pin and history entry. (#61)
- A three-step welcome: your shortcut, the paste permission (macOS) and privacy. Clipy's
  settings are offered behind "Bring my Clipy settings over". (#13)
- The first time you close the window, a dialog says ClipCraft is still running and where
  to find it. (#14)
- Empty screens explain what to do next, with "Clear search" and "Show all" buttons when a
  search finds nothing. (#19)
- Settings → Shortcuts ends with a list of every keyboard shortcut. (#32)
- Snippet search in the pop-up also matches the snippet text. (#33)
- Snippet placeholders `{date}`, `{time}` and `{clipboard}` are buttons that insert at the
  text cursor. (#48, 0.4)
- "Reduce motion" follows the system setting on a new install. (#42, 0.4)
- While saving is paused, the status bar says so. Click it to resume. (#51, 0.4)

### Changed
- History is one list, Pinned then Recent, so the arrow keys never land on a hidden
  item. It stays quick with thousands of items. (#18, #65)
- The preview has one fixed row of buttons. The main button does what Enter does
  ("Paste", or "Copy" when auto-paste is off), then "Copy only" or "Paste", Pin, More ▾
  and Delete. Right-click menus offer "Paste" and "Copy only". (#27, #28)
- The pin on a History row is a real button. (#35)
- Rows sit closer together, so more fit on screen, and titles are cut with "…" only when
  they don't fit. (#16, #37)
- Dates read "Today 20:37", "Yesterday 20:37" or "24 Nov 2026", in your language. (#38)
- Temporary items show the time left next to their ring. (#39)
- The pop-up uses the same keys as the window: ⌘P pin, ⌘⌫ delete, ⌘I show, ⌘S Save to
  Secrets (Ctrl on Windows and Linux). Its preview opens on the right, and its footer has
  "Open ClipCraft" instead of "Clear history…". (#31, #33)
- Arrow keys and Enter work from the Snippets and Secrets search boxes. (#34)
- The shortcut overlay no longer overlaps itself or covers the list. On Windows and Linux
  it no longer appears during a slow Ctrl+C. (#32)
- Settings use plain words and a clearer order: the shortcut comes first in General,
  search modes are Smart / Exact words / Letters in order / Pattern, pop-up pictures are
  Small / Medium / Large, and common "don't save" patterns are checkboxes. Your saved
  settings keep their meaning. (#29)
- About fits its card and names the platform in plain words, such as "macOS, Apple
  silicon". (#30)
- Messages look different for success, information and errors. Errors stay longer, can be
  closed, and give the reason in plain words. (#15, #54)
- One style for section headers, buttons, dialogs and menus on every screen. (#36)
- "Recording" is now "Saving copies" / "Paused", and the pill works as a pause button. (#20)
- The Clear history shortcut is Ctrl+Shift+Delete on Windows and Linux. (#11)
- The minimum window size is 760×480, and never larger than your screen. Narrow windows
  hide labels before anything overlaps. (#17, #64)
- Control edges and badges have stronger contrast, and the light theme's grid is
  quieter. (#24, #52, #53, 0.4)
- The theme switch moved from the top bar to Settings → Appearance. (#45, 0.4)
- The shortcut recorder shows readable key names and a "By hand ▾" button. (#49, #50, 0.4)
- English text uses US spelling. (#44, 0.4)

### Fixed
- Typing a new History limit or "Remove items older than" value no longer deletes items
  while you type. The value applies when you finish, and ClipCraft asks before removing
  anything. (#1)
- Delete and ⌘⌫ / Ctrl+Backspace in a search box edit the text instead of deleting the
  selected item. (#2)
- Deleting a snippet needs a second click to confirm. (#4)
- Alt-click and Shift-paste no longer delete items unless you turn them on. A choice you
  saved before is kept. (#5)
- The bin icon is gone from the History search field. (#6)
- Clear history, Restore factory settings and Save to Secrets put Cancel first, with the
  focus, and say when something can't be undone. (#8)
- Enter in the welcome dialog no longer brings Clipy's settings over unless you tick the
  box. (#9)
- Portuguese: texts that showed in English are translated, "Ignorar apps" replaces
  "Excluir apps", and plurals and dates read correctly. (#12, #21, #22, #23, #40, #47)
- The Snippets screen and other layouts no longer get cut off at 900×600 or in small
  windows. (#16, #17)
- Symbols such as ⌘, ▾ and arrows no longer draw as boxes on Linux. (#25)
- The Linux desktop entry is listed under Utility instead of Office. (#26)

## [0.1.0] - 2026-11-24

First version that can be installed without building it.

### Added
- Clipboard history with search, stored locally in SQLite.
- Snippets in folders, each with its own shortcut and an optional description.
- Secrets kept in the system keychain / credential store.
- Temporary items, quick pop-up, menu-bar / tray icon and global shortcuts.
- Text shown as code, with a formatter.
- English and Portuguese interface.
- Installers: a `.dmg` for macOS (Apple Silicon and Intel), a per-user installer for
  Windows, and `.deb` and AppImage packages for Linux.
- Linux on X11: Exclude apps and "copied from" now know which app is in front. On Wayland,
  Settings explains that this isn't available.

