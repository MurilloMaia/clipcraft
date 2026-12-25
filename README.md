<div align="center">

<img src="assets/icons/png/128.png" width="96" height="96" alt="ClipCraft icon">

# ClipCraft

**A private, keyboard-first clipboard manager for macOS, Windows and Linux.**

Searchable history, snippets with their own shortcuts, and secrets kept in your system's
keychain. Everything stays on your computer.

**[murillomaia.github.io/clipcraft](https://murillomaia.github.io/clipcraft/)**

[![CI](https://github.com/MurilloMaia/clipcraft/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/MurilloMaia/clipcraft/actions/workflows/ci.yml)
[![CodeQL](https://github.com/MurilloMaia/clipcraft/actions/workflows/codeql.yml/badge.svg?branch=main)](https://github.com/MurilloMaia/clipcraft/actions/workflows/codeql.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/MurilloMaia/clipcraft/badge)](https://scorecard.dev/viewer/?uri=github.com/MurilloMaia/clipcraft)
[![Latest release](https://img.shields.io/github/v/release/MurilloMaia/clipcraft?include_prereleases&sort=semver)](https://github.com/MurilloMaia/clipcraft/releases)
[![Downloads](https://img.shields.io/github/downloads/MurilloMaia/clipcraft/total)](https://github.com/MurilloMaia/clipcraft/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![MSRV 1.100](https://img.shields.io/badge/MSRV-1.100-orange.svg?logo=rust)](Cargo.toml)
[![Platforms: macOS | Windows | Linux](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)](#install)
[![Built with egui](https://img.shields.io/badge/UI-egui-5b8def.svg)](https://github.com/emilk/egui)

[Features](#features) ·
[Privacy](#privacy) ·
[Install](#install) ·
[Usage](#usage) ·
[Build from source](#build-from-source) ·
[How it is built](#how-it-is-built) ·
[Contributing](#contributing) ·
[Docs](docs/README.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.png">
  <img src="docs/images/history-light.png" width="880" alt="ClipCraft's History screen: a sidebar with filters, the list of copied items, and a detail panel for the selected item">
</picture>

</div>

## Why ClipCraft?

Classic clipboard managers keep everything you copy, passwords and card numbers included.
ClipCraft spots sensitive text and lets it delete itself, keeps named secrets in
the operating system's own vault, and never sends anything you copy anywhere. It is a native
app written in Rust with [egui](https://github.com/emilk/egui): a single binary, no web view, no
account and no server.

## Features

- **Searchable history.** Text, pictures, links and colours, stored locally in SQLite. Search
  by exact words, fuzzy letters ("mtng" finds "meeting") or a pattern. Pin what you keep
  reaching for. It keeps 50 items by default and up to 10,000.
- **Quick pop-up from any app.** Press <kbd>⌘</kbd><kbd>⇧</kbd><kbd>V</kbd>
  (<kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd> on Windows and Linux), type a few letters,
  press <kbd>Enter</kbd>, and the item is pasted into the app you were in (or, from a text field
  of ClipCraft's own window, into that field).
- **Snippets.** Reusable text and pictures in folders. Each folder and each snippet can have
  its own global shortcut and a description, and snippets can fill in `{date}`, `{time}`
  (also `{date:long}`, `{date+7d}`), `{clipboard}`, the text selected in the app you were in
  (`{selection}`), a value you type first (`{ask:Name}`) and where the cursor ends up
  (`{cursor}`). `{selection}` is read through the system's accessibility reading (the primary
  selection on Linux X11; on Wayland the app in front is not known, so it is left empty); an optional setting, off by default, can press copy in apps that share
  nothing. It is empty for an excluded app or a password field, and never filled for an AI
  tool. Import and export them, or bring them over from
  [Clipy](https://github.com/Clipy/Clipy) on macOS.
- **Backup, restore and import.** Settings → Backup & data saves a backup to a folder you
  choose, restores one after showing what will change, and imports from Clipy, Maccy, and text,
  CSV or JSON files. See [Backup, restore and import](#backup-restore-and-import).
- **Paste several items.** Pick items with <kbd>Shift</kbd>-click or <kbd>⌘</kbd>-click, then paste
  them together, or one by one: each paste in the front app gives the next one, with a small
  "2 of 5" indicator. See [Paste one by one](#paste-one-by-one).
- **Secrets.** Save any item under a name. The value goes to the macOS Keychain, Windows
  Credential Manager or Linux Secret Service; History shows only 🔒 and the name.
- **Temporary items.** Passwords, card numbers and API keys are spotted as you copy them and
  removed after 60 seconds (from 10 s to 1 h), with an optional wipe of the clipboard.
- **Code.** Text that looks like code is shown with its language (Python, Rust, SQL, shell
  and more) and can be formatted.
- **Menu-bar and tray menu** with recent items and snippets, launch at login, and per-app
  exclusions ("never save what I copy in this app").
- **Keyboard first.** Almost every action has a key, and holding <kbd>⌘</kbd> / <kbd>Ctrl</kbd>
  shows them on screen.
- **Looks at home.** Six colour themes (Light, Dark, Midnight, Sepia, Forest, High contrast)
  plus one that follows your system, seven accent colours, three densities and four interface
  sizes. Every colour pair meets WCAG AA contrast, and a test checks it.
- **Accessible.** Screen-reader names and a visible focus ring on every hand-drawn control,
  and a reduce-motion setting that starts from your system's choice.
- **Built-in tours.** A short, skippable tour for each feature, in Settings → Help
  (<kbd>F1</kbd>). Tours about your items practise on sample items, so your own data is never
  touched. See [Help and tours](#help-and-tours).
- **English, Portuguese (Brazil), Spanish, German, French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian, Russian, Japanese and Simplified Chinese.** It follows your system language,
  or you can pick one. More languages are welcome: see "Add a language" in
  [CONTRIBUTING.md](CONTRIBUTING.md#add-a-language).

<table>
  <tr>
    <td width="50%"><img src="docs/images/popup.png" width="720" alt="The quick pop-up, with a temporary card number selected and masked"></td>
    <td width="50%"><img src="docs/images/snippets.png" width="1100" alt="The Snippets screen: folders in the sidebar, the snippet list, and the snippet editor with a field to record its own shortcut"></td>
  </tr>
  <tr>
    <td align="center"><sub>The quick pop-up opens at the mouse pointer, in any app.</sub></td>
    <td align="center"><sub>Snippets in folders, each with its own shortcut.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/appearance.png" width="1100" alt="Settings, Appearance: a live preview, the language choice, seven theme cards and seven accent colours"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><sub>Settings → Appearance: seven theme cards and seven accent colours.</sub></td>
  </tr>
</table>

## Privacy

ClipCraft holds everything you copy, so it is built to keep that to itself.

- **Local only.** History, snippets and settings are files in your own data folder (see
  [Data and configuration](#data-and-configuration)). There is no account, no sync, no
  analytics and no crash reporting.
- **Secrets stay in your system's vault.** A saved secret's value is written only to the
  macOS Keychain, Windows Credential Manager or Linux Secret Service. ClipCraft's own files keep
  its name, dates, use count and a keyed fingerprint, so a later copy of the same value can be
  shown as 🔒 instead of in plain text. Starting ClipCraft never opens the vault.
- **Sensitive text is spotted for you.** Card numbers (checked with the Luhn rule), private
  keys and API tokens (`ghp_`, `sk-`, `AKIA`, JWTs and others), and password-like words are
  hidden and, by default, become temporary. Temporary items are never written to disk. You can
  choose to skip them completely or keep them hidden instead. On macOS, copies that password
  managers mark as confidential or short-lived are handled too.
- **Scripts can reach it only as you.** While ClipCraft runs, `clipcraft-cli` can pause saving,
  skip a copy, clear the history or put text on the clipboard through a socket (or pipe) that
  only your own account can open. It can never read your history or your secrets back
  ([From a script](#from-a-script)); an AI tool can read history only with a grant you give it.
- **You decide what is saved.** Pause saving with one switch, skip the next copy, exclude
  apps, add your own rules for texts that are never saved, clear the history on a schedule or when you quit.
- **Hide it while you share your screen.** An option in Settings → Privacy & secrets keeps
  the window and the pop-up out of screen sharing and recordings (and your own screenshots) on
  macOS and Windows. It is off by default. Linux has no way to do this, so it is shown there as
  unavailable.
- **Rules for sensitive text.** Settings → Privacy & secrets lists what ClipCraft treats as
  sensitive: the built-in card, password and key checks, a short catalogue (CPF, CNPJ, IBAN, a card
  number in a text, a phone number, 6-digit codes, long numbers) and rules of your own. Each rule
  has one of three actions: **Don't save** (a copy that matches is never saved), **Sensitive** (it
  becomes temporary or hidden, like a password) or **AI only** (it stays in your history, and no AI
  tool gets it). Whatever the action, an AI tool gets no history item and no snippet text a rule
  matches (a Don't save rule brought over from the old list keeps snippets shared as before until
  you edit it).
- **Folders kept from AI tools.** Mark a snippet folder "Don't share with AI tools" and, for
  any tool, it and its snippets do not exist, not even their names.
- **AI tools only if you invite them.** Settings → AI tools is off until you turn it
  on, and even then a tool has to ask to be paired and you approve it in the app. For each
  paired tool you set what it may do, one by one, to **Always**, **Never** or **a limited
  time** (1 hour, 1 day or 1 week), and removing the tool in Settings ends its access at once.
  A tool can read and fill in your snippets, see ClipCraft's status and pause or resume
  saving; with "Save snippets" it can also save new snippets, which ClipCraft marks as made by AI,
  and change its own, while changing any other snippet waits for your yes in the app. Only if you
  give it **Read history** can it also search and read the text of your
  history, and then what it reads is sent to that tool's provider; even then it is never given
  a secret, a hidden or temporary item, text that looks like a password, a key or a card number,
  a picture, a copy of files, a copy from the apps in Exclusions, or text a "Don't save"
  rule matches, and it is not told that such items exist. Three more grants, each on
  Never until you change it, let a tool put text on your clipboard or load "paste one by one"
  (it never pastes or types for you), export and import snippets in a file you choose in the
  system's Save or Open window (or inside folders you name), and pin history items or delete the
  ones you allow, with Undo. With "Save snippets" it can also ask to delete snippets, which always
  waits for your yes. What each tool asked for is listed in the app
  for 7 days (which tool, when, how many items, the text it searched for, never the content of
  an item) and you can delete it. ClipCraft answers for its own boundaries: what it hands out,
  and to whom. Once you let a tool have something, what that tool and its provider do with it
  (a snippet or a copied text you let it read goes to its model provider) is outside ClipCraft's
  control. Tokens keep the tools of different clients apart; they do not keep other programs of
  your own account out, because those can read ClipCraft's data folder anyway. See
  [Connect an AI tool](#connect-an-ai-tool-mcp) and
  [docs/user/privacy.md](docs/user/privacy.md#6-ai-tools-mcp).
- **One network request, and you can turn it off.** Once a day ClipCraft asks GitHub
  Releases whether a newer version exists. The request carries only the app version and the
  name of your operating system, never anything you copied (GitHub sees your IP address, as
  with any web request). Switch it off in Settings →
  About. The details are in [docs/user/updates.md](docs/user/updates.md).

How detection, temporary items and secrets work, step by step:
[docs/user/privacy.md](docs/user/privacy.md). To report a security problem, see
[SECURITY.md](SECURITY.md).

## Install

> [!IMPORTANT]
> ClipCraft is young (version 0.x). Installers are published on the
> [Releases page](https://github.com/MurilloMaia/clipcraft/releases); you can also
> [build it from source](#build-from-source).
>
> Since 0.24.0 the macOS app is signed with an Apple Developer ID and notarized by Apple
> ([#55](https://github.com/MurilloMaia/clipcraft/issues/55)), so it opens without a warning. The
> Windows installer is not code-signed yet ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)),
> so Windows warns you the first time you run it; the steps below show how to get past that
> warning. Only do it for files you downloaded from this repository's Releases page, and
> [verify them](#verifying-downloads) first.

### macOS

Requires macOS 11 Big Sur or later, on Apple Silicon or Intel.

With [Homebrew](https://brew.sh), from the project's own tap:

```sh
brew install --cask murillomaia/tap/clipcraft
```

This installs the same `.dmg` as below and puts `clipcraft-cli` on your `PATH`. ClipCraft
updates itself, so `brew upgrade` skips it unless you add `--greedy`. Or by hand:

1. Download `ClipCraft_<version>_universal.dmg` (Apple Silicon and Intel) and drag **ClipCraft** to **Applications**.
2. Open it. macOS asks once whether to open an app downloaded from the internet; click **Open**.
3. To let ClipCraft paste for you, allow it under **System Settings → Privacy & Security** when
   it asks. The list is called **System & App Protection Override** on macOS 27.3 and later,
   **Device Control and Data Access** on macOS 27.0 to 27.2, and **Accessibility** before that.
   Without this, choosing an item copies it and you paste it yourself with
   <kbd>⌘</kbd><kbd>V</kbd>.

Since 0.24.0, releases are signed with the same Developer ID
([how to check it](docs/release/macos-signing.md#checking-a-build)), so macOS should keep the paste and
keychain permissions across updates. The update from 0.23.0 or earlier, which were signed with
the project's own certificate, asks for them once more.

### Windows

Download the `…-setup.exe` installer and run it. It installs for your user only and
needs no administrator rights. If Microsoft Defender SmartScreen shows "Windows protected your
PC", click **More info**, then **Run anyway**.

### Linux

Download the `.deb` (Debian, Ubuntu and derivatives), the `.rpm` (Fedora, openSUSE and
RHEL-like systems, from 0.25.0) or the `.AppImage` (anything else):

```bash
sudo apt install ./clipcraft_<version>_amd64.deb
# or
sudo dnf install ./clipcraft-<version>-1.x86_64.rpm   # openSUSE: sudo zypper install --allow-unsigned-rpm ./clipcraft-<version>-1.x86_64.rpm
# or
chmod +x ClipCraft_<version>_x86_64.AppImage && ./ClipCraft_<version>_x86_64.AppImage
```

ClipCraft runs on X11 and Wayland. On Wayland, apps cannot see which window is in front, so
excluding apps and showing where a copy came from work only in an X11 session, and the
global shortcuts, which go through X11, may not work in every Wayland desktop. Where they don't work, the pop-up opens from the tray icon, and "Paste when I let go of the shortcut keys" needs X11 too, because Wayland doesn't say which keys are down. The tray icon
uses StatusNotifierItem, which KDE shows out of the box. GNOME needs the AppIndicator
extension.

### Verifying downloads

Every release lists a `SHA256SUMS.txt` with the checksum of each installer, signed with the
ClipCraft release key in `SHA256SUMS.txt.minisig` ([minisign](https://jedisct1.github.io/minisign/)),
and GitHub keeps a signed build-provenance attestation for each file, which proves it was built
from this repository by its release workflow. To check a download, put `SHA256SUMS.txt` and
`SHA256SUMS.txt.minisig` next to it and run:

```bash
minisign -Vm SHA256SUMS.txt -P RWTlIqYflUhIeXJzIueNuqtzL1Odg7dBr8bUr2tOoUQVoRlCfxebAilg
sha256sum -c SHA256SUMS.txt --ignore-missing      # macOS: shasum -a 256 -c SHA256SUMS.txt --ignore-missing
gh attestation verify <file> --repo MurilloMaia/clipcraft
# or offline, with the release's own copy of the attestation:
gh attestation verify <file> --repo MurilloMaia/clipcraft --bundle clipcraft-<version>.intoto.jsonl
```

`clipcraft-<version>.intoto.jsonl` is the build-provenance attestation itself, attached to each
release (from the first release made after it was added).

minisign should say "Signature and comment signature verified" (its trusted comment names the
version), and the other two should report the file as OK. The key above is the release key
(key id `794848951FA622E5`); [docs/user/updates.md](docs/user/updates.md#release-signing-keys) explains
the backup key. The in-app updater does all of this for you, with the keys built into the app,
and never installs a file whose checksums aren't signed or that doesn't match.

## Usage

ClipCraft lives in the menu bar (macOS) or the system tray (Windows and Linux) and saves
what you copy from then on. Closing the window keeps it running there. A short welcome sets up the shortcut and, on macOS, the
permission to paste.

| Shortcut | What it does |
| --- | --- |
| <kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd> | Open the pop-up, from any app |
| <kbd>⇧</kbd><kbd>⌘</kbd><kbd>B</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>B</kbd> | Open the pop-up on Snippets, from any app |
| The open shortcut again, with the pop-up showing | Move to the next item (add <kbd>⇧</kbd>, or <kbd>⌥</kbd> if it has <kbd>⇧</kbd>, to go back). Settings → Shortcuts can paste the item when you let go of the keys |
| <kbd>⌃</kbd><kbd>N</kbd> / <kbd>⌃</kbd><kbd>P</kbd> (macOS) | Move down or up in a list. An optional setting adds <kbd>j</kbd> <kbd>k</kbd> <kbd>h</kbd> <kbd>l</kbd> for lists, never while you type |
| <kbd>Enter</kbd> or double-click | Paste the selected item (or copy only, if "Paste automatically" is off) |
| <kbd>⌘</kbd><kbd>⏎</kbd> / <kbd>Ctrl</kbd><kbd>Enter</kbd> | Copy without pasting |
| <kbd>⌘</kbd><kbd>1</kbd>–<kbd>9</kbd> / <kbd>Ctrl</kbd><kbd>1</kbd>–<kbd>9</kbd> | Paste item 1 to 9 |
| <kbd>⌘</kbd><kbd>F</kbd> / <kbd>Ctrl</kbd><kbd>F</kbd> | Search |
| <kbd>⌘</kbd><kbd>P</kbd> / <kbd>Ctrl</kbd><kbd>P</kbd> | Pin or unpin |
| <kbd>⇧</kbd><kbd>⌘</kbd><kbd>O</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>O</kbd> | Paste the picked items one by one |
| <kbd>⌘</kbd><kbd>S</kbd> / <kbd>Ctrl</kbd><kbd>S</kbd> | Save to Secrets |
| <kbd>⌘</kbd><kbd>T</kbd> / <kbd>Ctrl</kbd><kbd>T</kbd> | Make temporary, or keep |
| <kbd>⌘</kbd><kbd>⌫</kbd> / <kbd>Ctrl</kbd><kbd>Backspace</kbd> | Delete (<kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Z</kbd> undoes it) |
| <kbd>⌘</kbd><kbd>,</kbd> / <kbd>Ctrl</kbd><kbd>,</kbd> | Settings |
| <kbd>⌘</kbd><kbd>?</kbd> / <kbd>F1</kbd> | Help and tours (<kbd>F1</kbd> works on macOS too) |

### From a script

`clipcraft-cli` controls a running ClipCraft from a shell or a script. It talks to the app over a
channel only your own account can open (a socket in ClipCraft's data folder on macOS and Linux, a
named pipe on Windows), so ClipCraft must be open: with it closed the command exits with status 2.

```sh
clipcraft-cli pause                  # stop saving new copies (the sidebar and tray show it)
clipcraft-cli resume                 # save them again
clipcraft-cli skip-next              # do not save the next copy
clipcraft-cli status                 # saving or paused, and counts (--json for scripts)
clipcraft-cli show                   # open ClipCraft the way its shortcut does
clipcraft-cli clear --keep-pinned    # clear the history, keeping pinned items

# Copy a secret from a script: it goes on the clipboard and is kept only as a temporary item
# (hidden, never written to disk, gone after the temporary time):
printf %s "$TOKEN" | clipcraft-cli copy --temporary
my-password-tool get db | clipcraft-cli copy --temporary
```

No command prints your history or a secret, and the text you copy is never repeated in the
output. `copy --temporary` drops one trailing newline, so `echo` does not paste a line break into
a form. If saving is paused, or Settings leave such text out, the text still goes on the clipboard
and the command says it was not kept. Exit status: 0 done, 1 refused or failed, 2 ClipCraft is
not running, 64 wrong usage. Its messages are in English, because scripts read them.

`clipcraft-cli` comes with every download, next to the app, and is not on your `PATH` by default
(the installers do not change it). Where it is:

| System | Path |
| --- | --- |
| macOS | `/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli` (a universal binary, signed like the app) |
| Windows | `clipcraft-cli.exe` in the folder ClipCraft was installed to, next to `clipcraft.exe` (by default `%LOCALAPPDATA%\ClipCraft`) |
| Linux, .deb | `/usr/bin/clipcraft-cli`, already on your `PATH` |
| Linux, AppImage | inside the AppImage: run `./ClipCraft_<version>_x86_64.AppImage --appimage-extract 'usr/bin/clipcraft-cli'` and use `squashfs-root/usr/bin/clipcraft-cli` |

To call it as `clipcraft-cli` on macOS, link it into a folder on your `PATH` (with `sudo` if
that folder is not yours; `/usr/local/bin` may not exist yet on a new Mac):

```sh
ln -s /Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli /usr/local/bin/clipcraft-cli
```

On Windows, add the install folder to your user `PATH`, or call it by its full path. Whatever
program you give the full path to (for example an AI tool's MCP settings, below) uses the same file.
Building from source also makes it: `cargo build --release -p clipcraft-cli` gives
`target/release/clipcraft-cli`.

### Connect an AI tool (MCP)

`clipcraft-cli mcp` is an [MCP](https://modelcontextprotocol.io/) server over standard input and
output, for an assistant in a chat app or a code editor. It speaks only the current MCP revision,
2026-07-28 (an older client is told so and turned away), and it works only while ClipCraft is
running: with ClipCraft closed, every call answers "Open ClipCraft". Nothing is shared until you
turn on Settings → AI tools and approve the tool there.

Add `clipcraft-cli mcp` to your tool, then approve it in ClipCraft. That is all: no folders to make and
no options to give.

1. **Add the command.** Settings → AI tools → **Connect an AI tool** shows it ready to copy, with the
   path of the program on this computer (it comes with every download, next to the app; building from
   source makes it too: `cargo build --release -p clipcraft-cli`). For Claude Code:
   `claude mcp add clipcraft -- /Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli mcp` (the
   path is the macOS app's; use yours). For tools that read an `mcpServers` file (Claude Desktop,
   Cursor and others):

   ```json
   {
     "mcpServers": {
       "clipcraft": {
         "command": "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli",
         "args": ["mcp"]
       }
     }
   }
   ```
2. **Approve the tool.** Turn on **Settings → AI tools → Allow AI tools**. The first time the tool uses
   ClipCraft it asks to connect and ClipCraft opens that page: choose what it may do (status and
   pause and read snippets, which start on one hour, and read history, which starts on Never; each can
   be Never, an hour, a day, a week or Always) and **Approve**. The other grants are set afterwards, on
   the same page, in the tool's own entry. The tool then keeps a token of its own
   (`mcp-clients.json` in the data folder, for your account only); ClipCraft keeps only a hash of
   it. **Remove** in Settings ends the pairing at once.

While the tool waits for your approval it lists only `status`, and lists everything once you approve.

**Files.** Only two tools use a file, `snippets_export` and `snippets_import`, and only with the grant "Use
files in its folders". They find the file in this order: (1) the folders you gave with `--automation-read-root`
and `--automation-write-root` (see Advanced); (2) the folders the tool's own app works in, when it
offers them (the project open in Claude Code or VS Code, for example; never your home folder, a folder
that holds it, a whole drive, a hidden folder, or ClipCraft's data folder); (3) otherwise ClipCraft shows
**the system's Save or Open window**, you choose the file, and the tool is told only that it was
saved or that you cancelled, never where. Settings → AI tools shows which of the three each tool uses.
No window opens during a practice tour or while another ClipCraft dialog is open, and one at a time per tool.

**Advanced: folders by option.** To keep the file tools inside two folders of your own, add both
`--automation-read-root <folder>` and `--automation-write-root <folder>` (existing folders, neither
overlapping ClipCraft's data folder), for example
`claude mcp add clipcraft -- /path/to/clipcraft-cli mcp --automation-read-root ~/clipcraft-mcp/read --automation-write-root ~/clipcraft-mcp/write`.
Older settings that pass both keep working exactly as before.

The tools: `status` (saving or paused, counts, and what this tool may do), `snippets_list`
(by folder or text, a page of up to 50), `snippet_get`, `snippet_render` (fills `{ask:Label}`
fields from the answers the tool gives; `{selection}` is never filled; `{clipboard}` is filled only if you also gave it "Read
history", and what it could not fill is reported), `capture_control` (pause, resume or skip
the next copy) and, with "Read history", `history_search` and `history_get` (below). A tool sees
only the tools its access allows: there are 19 in all, and the rest are described below. Text that
comes from a snippet or the history is marked as
data the model should not obey; that lowers the chance a model follows what it says, and does
not prevent it.

**The clipboard.** With "Put text on the clipboard" (it starts on Never) a tool also has `clipboard_copy` and
`queue_load` (they only load the clipboard or "paste one by one", with 2 to 20 items: no tool
presses paste or types for you, you paste) and `secret_open`, which only
shows you a Secret's entry in ClipCraft, found by the name you gave it, with the value hidden.
A secret's value never goes through MCP. A toast names the tool each time, and a tool adds at most
30 items to your history in 10 minutes.

**Pins and deleting.** With "Pin and delete history items" and "Read history" together (both start
on Never) a tool has `history_pin` (it never replaces a title you gave, and it unpins only what it
pinned itself) and `history_delete` (up to 20 items it could read: ClipCraft shows them to you
first, deletes only if you allow it, and Undo brings them back for a few seconds).

**Deleting snippets.** With "Save snippets" a tool also has `snippet_delete` (up to 50 snippets by
id, or one folder with its snippets and sub-folders). It **always asks you**, even for a snippet the
tool made itself: ClipCraft shows each snippet (title, folder and a short preview) and, for a folder,
how many snippets and sub-folders go with it, **Deny** is selected, Esc denies and no answer in 30
seconds is a no. Several deletions from one tool are one list you answer together, and "allow this
tool's changes for 10 minutes" never covers a deletion. Undo (⌘Z, or the toast) brings back the
snippets, and the folder with its sub-folders, for a few seconds. A tool only deletes what it could
see: other snippets and folders are answered as if they were not there.

**Files and tidy-up.** With "Use files in its folders" (it starts on Never) a tool has
`snippets_export` (it also needs "Read snippets"; your text snippets go to a new `.json` file, never
over a file you did not choose to replace in the system's Save window, and never the history, secrets,
shortcuts or pictures) and `snippets_import` (it also needs "Save snippets"; a ClipCraft export, the snippets of
a backup or Clipy's XML, 1 MiB at most: the tool gets a plan first, and adding
asks you in ClipCraft, writes a safety backup, marks the snippets as made by AI and can be undone).
With folders (options or the tool's app), a path with `..`, a link that leads out of them and anything in
ClipCraft's data folder are refused. `cleanup_plan` (with "Read snippets") only suggests: copies of a snippet, empty
folders, snippets never used; it changes nothing, and deleting what it suggests is
`snippet_delete`, which always asks you (above).

**What "Read history" shares.** It is its own switch for each tool (Always, Never or a limited
time; it starts on Never, and when a limited time ends the answer is Never again).
`history_search` finds items by text (exact, fuzzy or a pattern, as in ClipCraft's own search),
time, app and pin, newest first, and returns only a 200-character preview with the time, the
app, the language, whether it is pinned and its length. `history_get` returns the text of one
item, 4000 characters by default and 16000 at most, and says when it cut it. The last ten
previews are also offered as the resource `clipcraft://history/recent`. What is read is sent to
the tool's provider. It is **never** shared, and a tool is not told it exists (an item that may
not be shared is answered like one that is not there, and the counts and the pages leave it out):

- saved secrets (not even their names), hidden and temporary items, and text that looks like a
  password, a key or a card number. ClipCraft checks that again on every read, a long text a
  window at a time and each word on its own, so it is stricter than what decides whether to
  hide something when it is copied;
- pictures, including the text read from them, and copies of files;
- copies from the apps in Exclusions (they were never saved, and what an app you added later
  copied before is withheld too), and text a "Don't save" rule matches;
- a pinned item whose title looks like a key or a card number, and a text over 256 KiB.

"Pause saving" stops new copies; it does not stop a tool from reading what is already there.
Detection is a heuristic: it does not catch a password made of words, a recovery phrase, an
address or a private message. Give "Read history" only to tools you trust, and for a limited
time.

**Saving snippets** needs the grant "Save snippets" (it starts on Never; change it in Settings →
AI tools). Then a tool has `snippet_create` (a title, the text, and optionally a folder, a
description and a language), `snippet_update` and, with "Read history" as well,
`snippet_from_history` (the text of one history item that `history_get` would give the tool, by
the same rule as below, so never anything "Read history" withholds):

- A snippet a tool makes is **marked as made by AI**: an "AI" badge in the Snippets list and "Made
  by AI" in the editor, with the tool's name and the date. If you edit it, it keeps the mark and
  says you edited it. The mark is saved in the snippet's file (`origin`); snippets you made have
  none.
- It goes to the folder the tool names, which is made if it is not there (two levels at most, and
  never in a folder you switched off).
- Saving a new snippet asks nothing. **Changing** a snippet the tool did not make, or one you have
  edited since, asks you first in ClipCraft's window: it shows what changes, **Deny** is selected, Esc
  denies, and no answer in 30 seconds is a no.
- **Undo** (⌘Z, or the toast) takes back what a tool saved or changed, for a few seconds (unless
  an Undo of your own is still offered: a tool never takes that away). While you take a practice
  tour, nothing is saved for a tool.
- A tool that has made 30 snippets in the last 10 minutes is refused the next one until they are
  older (a batch of up to 50, seen title by title, may go past 30; the call after it waits). Text with hidden or control characters, and
  the value of a saved secret, are refused. Every call is in the activity log (ids, never text).
- **Several at once.** `snippets_create` saves 1 to 50 snippets in one call (each with the fields of
  `snippet_create`). It is all or nothing: if one is refused, none is saved and the tool is told
  which. Unlike a single snippet it **asks you once** for the whole batch: ClipCraft lists every
  snippet's folder and title, **Deny** is selected, Esc denies, and no answer in 30 seconds is a no.
  One Undo takes the whole batch back, and the activity log has one row.

### Paste one by one

Pick two or more History items (<kbd>Shift</kbd>-click, <kbd>⌘</kbd>-click or
<kbd>Ctrl</kbd>-click, or <kbd>⇧</kbd><kbd>↑</kbd> <kbd>↓</kbd>), then press
<kbd>⇧</kbd><kbd>⌘</kbd><kbd>O</kbd> (<kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>O</kbd>) or choose
**Paste one by one**, in History or in the pop-up. The first item goes on the clipboard and a small
indicator ("2 of 5") stays on top of your screen. Each item goes alone, in the order you picked
them, and none of them is saved as a new History item.

ClipCraft can't see a paste you do yourself (<kbd>⌘</kbd><kbd>V</kbd>): no system reports it,
and a global listener on <kbd>⌘</kbd><kbd>V</kbd> would swallow the key everywhere. So the queue
moves on only when ClipCraft knows, with its own key, **Paste next, one by one** (Settings →
Shortcuts, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Space</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Space</kbd>
by default; it is registered only while a queue runs, so the keys stay free the rest of the time):

- With "Paste automatically" on, that key pastes the current item into the app in front, then
  puts the next one on the clipboard. Use it instead of <kbd>⌘</kbd><kbd>V</kbd>. Pasting needs
  the same permission as "Paste automatically" (on macOS, the one in the install steps above).
- With it off, press <kbd>⌘</kbd><kbd>V</kbd> yourself, then the key (or **Next** in the
  indicator) to load the next item.

**Esc** (with ClipCraft in front or on its indicator) or **Stop** ends the queue, and so does the
last item. Then the clipboard is cleared if it still holds the queue's item; anything you copied
meanwhile is never touched. A saved secret in the queue goes alone, marked private, and is wiped
after its temporary time; a hidden item is marked private too; a picture goes alone. Snippets
can't be queued yet. Where the system limits it:

| System | Limit |
| --- | --- |
| macOS | Pasting for you needs the permission to control other apps (see the install steps above). The indicator is a small always-on-top window and doesn't take the keyboard focus. |
| Windows | The indicator is always on top. Pasting uses Ctrl+V, so it doesn't reach windows of apps running as administrator. |
| Linux (X11) | As on Windows. |
| Linux (Wayland) | Global shortcuts, always-on-top windows and key presses into other apps are limited by the compositor: if the shortcut doesn't fire, use **Next** in the indicator and paste with <kbd>Ctrl</kbd><kbd>V</kbd> yourself. |

Every global shortcut can be changed, and Secrets, Clear history and Settings can get one
too, in Settings → Shortcuts. That page also lists every key on every screen. Hold
<kbd>⌘</kbd> (<kbd>Ctrl</kbd>) anywhere in the app to see them as badges.

### Help and tours

Press <kbd>F1</kbd> (<kbd>⌘</kbd><kbd>?</kbd> on macOS) or click **?** in the status bar to
open **Settings → Help**. It has a short tour for each part of ClipCraft, with your progress
in each. A tour points at the real control and waits for you to try it. You can skip a step,
press **Show me**, or leave at any time and resume later from Help.

- **Practice mode keeps your data safe.** Tours about your items (the pop-up, search, pins,
  secrets, snippets, deleting and more) run on sample items kept only in memory. Nothing you
  do there changes your history, snippets or secrets, writes to the clipboard or touches your
  system's keychain. Paste only pretends. Anything you really copy meanwhile is saved to your
  history as usual.
- **Settings tours use your real settings, and can undo them.** The Appearance, Shortcuts,
  Pop-up, Types, Order and Menu bar tours let you try the real controls. If you changed
  anything, the last step lists it with **Put back what I had**, which restores only that
  tour's own settings. If you leave the tour early, your changes stay.
- **Offers.** The first time you open Secrets, Snippets or Appearance, or see your first
  temporary item or picture, ClipCraft may offer that tour in a small card. It offers at most
  one per run, and stops offering a tour once you've passed it by twice. To turn offers off,
  click **Don't offer tours** on the card, or turn off "Offer tours when I open something new"
  in Settings → Help. The tours stay in Help either way.

## Data and configuration

All settings are in the app (Settings). Your data lives in a `ClipCraft` folder in your
system's data directory:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/ClipCraft` |
| Windows | `%APPDATA%\ClipCraft` |
| Linux | `$XDG_DATA_HOME/ClipCraft` (usually `~/.local/share/ClipCraft`) |

| File | What it holds |
| --- | --- |
| `history.db` | The history (SQLite) |
| `images/` | Pictures from the history |
| `snippets/` | Snippets, one file per folder: `Python.json`, `Python/Django.json` for a sub-folder, `_top-level.json` for snippets in no folder |
| `settings.json` | Your settings |
| `secrets.json` | Secret names, dates and fingerprints only, never the values |
| `fingerprint.key` | The random key for those fingerprints, readable only by you |
| `backups/` | Your backups, unless you chose another folder; the automatic ones (if you turn them on) are in `backups/auto/` |
| `control.sock` | While ClipCraft runs, on macOS and Linux: the socket `clipcraft-cli` talks to (on Windows, `control.pipe` names the pipe) |
| `ai_activity.jsonl` | What AI tools asked for in the last 7 days, if you use Settings → AI tools (never an item's content) |
| `mcp-clients.json` | The tokens of the AI tools you paired, written by `clipcraft-cli mcp`; ClipCraft itself keeps only their hashes, in `settings.json` |

Secret values are in the system keychain under the service name `ClipCraft`. Settings →
Backup & data shows how much room the folder takes, exports the history, and "Restore factory
settings…" there resets as much as you choose; Settings → History & clearing clears the history.

`CLIPCRAFT_DATA_DIR=<folder>` makes ClipCraft use another folder. It is meant for testing and
development.

### Backup, restore and import

Settings → **Backup & data** has these parts.

- **Back up.** *Back up now* writes `clipcraft-backup-<date>.json` to the folder shown there
  (by default `backups` in the data folder; *Choose folder…* picks another, such as one your
  cloud drive syncs) and shows when the last one was made. A backup holds your settings, snippets
  with their pictures, the text of your history and the *names* of your secrets. Secret values
  stay in the system keychain and are never in a file. ClipCraft never reuses a name and never
  deletes a backup you made yourself.
- **Automatic backups.** Off until you turn them on. Then you choose how often (every day, week
  or month), how many to keep (the oldest are removed beyond that), and what goes in with three
  boxes: snippets, settings, history. Secrets never go in, not even their names, and with
  nothing ticked it can't be turned on. They are the same files as *Back up now*
  (`clipcraft-auto-<mark>-<date>.json`, in an `auto` folder inside the backup folder; the mark
  is this computer's), so *Restore from a
  backup…* reads them and says which parts a backup leaves out. One is made when you turn the
  switch on and then once a period (once, not once per missed period, if the computer was off);
  a failure is shown in Settings and tried again an hour later. Only files named
  `clipcraft-auto-<mark>-<date>.json` with this computer's mark in the `auto` folder are ever
  removed, so two computers sharing a synced backup folder never remove each other's.
- **Restore.** *Restore from a backup…* reads the file and shows what it will do: snippets and
  history to add, how many are already here, which settings differ, and which secrets this
  computer doesn't have. A restore only **adds**. Nothing you have is replaced or removed, and
  before anything changes ClipCraft saves a `clipcraft-before-restore-<date>.json` in the same
  folder (if it can't, nothing is restored). Settings from the backup are used only if you leave
  the box ticked; your backup folder, start-at-login choice, window position and tour progress
  are never replaced, and a lower history limit in the backup never removes items you have.
  Snippet shortcuts that come along stay off until you turn them on in the dialog. Backups
  from every earlier version restore.
- **Import from another app.** One button, then any file. ClipCraft looks at what is in the file
  (not only its name), says what it read it as, and, when two readers fit (text lines or CSV),
  lets you pick. A ClipCraft backup goes to Restore; a file it can't read gets a list of what it
  can read and how to export each. The same safety applies: a preview, a backup first, additions
  only. On a Mac with Clipy, *Bring Clipy's settings over…* beside it lets you tick which of
  Clipy's settings to take.

| Source | File | What comes over |
| --- | --- | --- |
| Clipy | the XML from Edit Snippets → Export | folders and snippets (Clipy's history is in a database that can't be read) |
| Maccy | `Storage.sqlite` from `~/Library/Application Support/Maccy` | the text history with its dates, pins stay pinned (pictures and files are left out). Quit Maccy first; ClipCraft reads a copy and never changes the original |
| Text file | any `.txt` | one history item per line |
| CSV file | `.csv` or `.tsv` | a header row with `title` and `content` columns (and optionally `folder`) gives snippets; without a header two columns are title and text, one column is history |
| JSON file | any `.json` | a list of texts; a list of objects (`title` + `text`/`content` and optionally `folder`: snippets; with `copied` or `pinned`: history); ClipCraft's *Export history* file |

Imported history follows the rules copied text follows: the *Don't save* rules, the value of
a saved secret, text that looks like a password or key (kept hidden and temporary, or left out,
as Settings says) and the history limit. An item already in the history is never added again, so
reading the same file twice adds nothing. A file larger than 256 MB (a Maccy database, 1 GB) is
refused. History is never synced between computers; to move it, back up and restore.

### If your history can't be read

If `history.db` is damaged, locked, unreadable, or was saved by a newer ClipCraft, ClipCraft
says so when it starts and leaves the file exactly as it is. History then works for that
session only, and new copies aren't saved. A banner in History offers **Start fresh…** (also
in Settings → Backup & data → "Set the old history aside and start fresh…"). After you confirm, it
renames `history.db`, `history.db-wal` and `history.db-shm` to
`history.db.unreadable-<number>` (with the same endings), deletes nothing, and starts a new
history with what you copied in that session.

To do the same by hand, quit ClipCraft first (from the menu-bar or tray menu), then, in the
data folder above:

1. Rename `history.db` to, for example, `history.db.unreadable-1`, and rename
   `history.db-wal` and `history.db-shm`, if they are there, to `history.db.unreadable-1-wal`
   and `history.db.unreadable-1-shm`. Keep the three together: a log left beside a new
   `history.db` would be read into it.
2. Start ClipCraft. It makes a new, empty `history.db`.

To go back to an old history, quit ClipCraft and rename the files back the same way (set
aside the current `history.db` first if you want to keep it). A history from a newer
ClipCraft opens again in that version. The `sqlite3` tool's `.recover` command can often save
rows from a damaged file.

## Build from source

You need a recent stable [Rust](https://rustup.rs) (the 2024 edition; ClipCraft needs Rust
1.100 or newer) and a C compiler (SQLite is built in).

```bash
git clone https://github.com/MurilloMaia/clipcraft.git
cd clipcraft
cargo build --release
cargo test
```

- **macOS:** Xcode Command Line Tools (`xcode-select --install`). To make a real
  `ClipCraft.app` that keeps its permissions across rebuilds, use `scripts/package-macos.sh`.
- **Windows:** the MSVC build tools (Visual Studio "Desktop development with C++").
- **Linux:** the development packages listed in
  [CONTRIBUTING.md](CONTRIBUTING.md#linux).

Installers (`.dmg`, `-setup.exe`, `.deb`, `.AppImage`), signing and the release process are
described in [docs/release/packaging.md](docs/release/packaging.md).

## How it is built

- **One native binary.** Rust 2024 and [egui](https://github.com/emilk/egui) (immediate-mode
  UI), SQLite for the history, the system keychain for secrets. No web view, no runtime.
- **Tested on every system.** Over 1,400 tests run on macOS, Windows and Linux in
  [CI](.github/workflows/ci.yml), together with rustfmt, Clippy, a build on the minimum
  supported Rust (1.100) and [cargo-deny](deny.toml) for licences, advisories and sources.
  Every screen can be rendered headless to a PNG with `--screenshot`, which is how UI changes
  are reviewed ([docs/dev/testing.md](docs/dev/testing.md)).
- **Strict lints.** `unsafe` is denied except in a few documented FFI calls, `unwrap` is not
  allowed outside tests, and every `#[allow]` must give a reason (see `[workspace.lints]` in
  [Cargo.toml](Cargo.toml)).
- **Supply chain.** GitHub Actions are pinned to commit SHAs with a read-only token by default,
  dependencies are kept current by [Renovate](renovate.json), and a weekly job checks them
  against the RustSec advisory database.
- **Documented design.** [ARCHITECTURE.md](ARCHITECTURE.md) maps the modules, threads and data
  flow; [docs/user/privacy.md](docs/user/privacy.md) explains how sensitive text is
  handled; [docs/README.md](docs/README.md) lists every document, by reader.

## Project status and roadmap

ClipCraft is developed and used every day on macOS (Apple Silicon). Windows and Linux are
supported and covered by the same test suite, but see less daily use, so reports from those
systems are especially welcome.

- What changed in each version: [CHANGELOG.md](CHANGELOG.md).
- What comes next: [roadmap](ROADMAP.md), the
  [milestones](https://github.com/MurilloMaia/clipcraft/milestones) and the
  [issues](https://github.com/MurilloMaia/clipcraft/issues).
- The design: the "Slate" interface, its 104 frames and contrast tables are in
  [docs/wireframes/](docs/wireframes/README.md), and the implementation spec is
  [docs/specs/slate.md](docs/specs/slate.md).
- Everything else, including the earlier designs and reviews kept as history:
  the [documentation index](docs/README.md).

## Contributing

Contributions are welcome: bug reports, translations, fixes and features. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) for the development setup, the checks a pull request must
pass, and how to render screenshots of any screen without touching your own data
([docs/dev/testing.md](docs/dev/testing.md)). Everyone taking part is expected to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

Questions and help: see [SUPPORT.md](SUPPORT.md) (Q&A in
[Discussions](https://github.com/MurilloMaia/clipcraft/discussions/categories/q-a)).

For a map of the code (modules, data flow, threads, persistence), see
[ARCHITECTURE.md](ARCHITECTURE.md); for every other document, the [documentation index](docs/README.md).

## Security

Please do not report security problems in public issues. See [SECURITY.md](SECURITY.md) for
how to report them privately.

## License

ClipCraft is licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in ClipCraft by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.

## Acknowledgements

ClipCraft stands on [egui and eframe](https://github.com/emilk/egui),
[rusqlite](https://github.com/rusqlite/rusqlite), [keyring](https://crates.io/crates/keyring),
[arboard](https://github.com/1Password/arboard), [global-hotkey and tray-icon](https://github.com/tauri-apps),
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) and the other crates in
[Cargo.toml](Cargo.toml). Thanks also to [Clipy](https://github.com/Clipy/Clipy), the macOS
clipboard manager whose settings and snippets ClipCraft can import, and
[Maccy](https://github.com/p0deje/Maccy), whose history it can read.

Every bundled asset, its author, source and licence are listed in
[ATTRIBUTION.md](ATTRIBUTION.md), and the notices that travel with the app are in
[NOTICE](NOTICE).

### Bundled fonts

`assets/fonts/` holds subsets of third-party fonts built into the app: Inter, the interface
font, on every system (made by `scripts/make-inter-fonts.sh`), and small symbol subsets on
Linux and Windows so that symbols such as ⌘ ↑ ✕ draw there (made by
`scripts/make-symbol-fonts.sh`). They keep their own licenses, not the ones above:

- `inter-regular.otf`, `inter-medium.otf`, `inter-semibold.otf`: Inter, by The Inter Project
  Authors ("Inter" is a trademark of Rasmus Andersson), cut down to Latin and the symbols the
  app uses. SIL Open Font License 1.1. See [LICENSE-Inter.txt](assets/fonts/LICENSE-Inter.txt).
- `symbols-dejavu.ttf`: DejaVu Sans, by the DejaVu fonts team, based on Bitstream Vera, with
  glyphs from Arev by Tavmjong Bah. Bitstream Vera and Arev licenses; DejaVu changes are in
  the public domain. See [LICENSE-DejaVu.txt](assets/fonts/LICENSE-DejaVu.txt) (DejaVu's own
  LICENSE file).
- `symbols-noto2.ttf`, `symbols-notomath.ttf`, `symbols-notoemoji.ttf`: Noto Sans Symbols 2,
  Noto Sans Math and Noto Emoji, by Google. SIL Open Font License 1.1. See
  [LICENSE-Noto.txt](assets/fonts/LICENSE-Noto.txt).
