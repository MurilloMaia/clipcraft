# Launch plan: checklist, texts to post and answers (#306)

Written for the owner, who posts from their own accounts. Nothing here has been posted, and no agent posts or replies for you. Facts are as of **0.19.0** (2026-12-12) plus `release/0.20.0` (Italian and Dutch); the source of each non-obvious claim is in an HTML comment next to it and in [the table at the end](#where-each-claim-comes-from). Re-read the checklist's "Check on the day" items before you post: counts and states change.

Contents: [1. Checklist](#1-checklist) · [2. Texts](#2-texts-to-post) · [3. Answers](#3-answers-to-likely-questions) · [4. Sources](#where-each-claim-comes-from)

How to write about other products (ATTRIBUTION.md): ClipCraft names Maccy and Clipy only to say what its importer reads. The texts below do the same and say nothing about what those apps do or lack. If someone asks for a comparison, say what ClipCraft does and link the pages; let people judge the rest. Do not copy another product's wording, icons or screenshots into a post.

## 1. Checklist

State on 2026-12-13, checked against the repository and the public GitHub page. "Done" says where to see it.

### 1.1 Before launch

| | Item | State | Where / what to do |
|---|---|---|---|
| [x] | Public repository, licence | Done | MIT OR Apache-2.0 (`Cargo.toml`, `LICENSE-MIT`, `LICENSE-APACHE`, README "License"). GitHub's sidebar shows only "Apache-2.0"; the texts say "MIT or Apache-2.0" |
| [x] | Signed, verifiable releases | Done | Each release has `SHA256SUMS.txt`, its minisign signature and a build-provenance attestation (`clipcraft-<version>.intoto.jsonl`); README "Verifying downloads", `docs/user/updates.md` |
| [x] | A published release with installers for all three systems | Done | v0.19.0: `.dmg` (universal), `-setup.exe`, `.deb`, `.AppImage` |
| [x] | Version-free download links | Done | Installers also carry names without a version (`Install-ClipCraft-macOS.dmg`, `-Windows-x64.exe`, `-Linux-amd64.deb`, `-Linux-x86_64.AppImage`); the site links to `releases/latest/download/` (`site/README.md`, `scripts/release-assets.sh`) |
| [x] | Website, with the 35-second film | Done | <https://murillomaia.github.io/clipcraft/> answers 200; built by `pages.yml`; five languages (`site/README.md`) |
| [x] | Screenshots | Done | `docs/images/` (History light and dark, pop-up, Snippets, Appearance, social preview) |
| [x] | The film as a file to upload | Done | `site/media/clipcraft-film.mp4` (1920x1080, 35 s, no sound), poster and subtitles per language (`site/video/README.md`) |
| [x] | Privacy note | Done | `docs/user/privacy.md`, README "Privacy", `SECURITY.md` threat model |
| [x] | Update check described | Done | `docs/user/updates.md` |
| [x] | `SECURITY.md` with private reporting | Done | Private vulnerability reporting link inside |
| [x] | `CONTRIBUTING.md`, Code of Conduct, `SUPPORT.md` | Done | Root of the repository |
| [x] | Issue templates; blank issues off; questions go to Discussions | Done | `.github/ISSUE_TEMPLATE/` (`bug_report.yml`, `feature_request.yml`, `config.yml`) |
| [x] | Discussions enabled | Done | GitHub API reports `has_discussions: true`; Q&A and Ideas are linked from `SUPPORT.md` |
| [x] | Repository description and topics set | Done | Description and 15 topics, including `clipboard-manager`, `mcp`, `rust`, `egui` |
| [x] | Translations | Done | App: English, Portuguese (Brazil), Spanish, German, French, Italian, Dutch (`crates/clipcraft-i18n/locales/`; Italian and Dutch are on `release/0.20.0`, unreleased). Site: five languages. Spanish, German, French, Italian and Dutch have not been read by a native speaker yet (#260, #261, #262 and the review issues of #264): say so if asked |
| [x] | Honest limits written down | Done | README "Install" (warnings), "Project status", ROADMAP "Decisions already taken" |
| [ ] | **Release 0.20.0 published** | Open | The posts should point to a build that has Italian and Dutch if they mention seven languages; otherwise say "five languages in the latest release" (see 2.0) |
| [x] | **Homebrew tap (#303)** | Done 2026-12-23 | `brew install --cask murillomaia/tap/clipcraft` ([MurilloMaia/homebrew-tap](https://github.com/MurilloMaia/homebrew-tap)) |
| [ ] | **winget (#304)** | Not done | Open issue |
| [ ] | **Linux packages: AUR, Flathub evaluation (#305)** | Not done | Open issue; `.deb` and AppImage only |
| [ ] | Decide whether to wait for #303 and #304 | Owner | The issue asks to launch after Homebrew and winget, so installing is one command. The texts below work without them; each has an optional install line to add when they exist |
| [x] | README "Install" note no longer names a version | Done | `README.md` Install: "ClipCraft is young (version 0.x)" (fixed with this plan, 0.20.0) |
| [x] | README, SECURITY.md and docs/user/updates.md agree on where the update-check switch is | Done | Settings → About (`apps/clipcraft/src/about_ui.rs`); README fixed with this plan (0.20.0) |
| [ ] | Social preview image set in the repository's settings | Check on the day | `docs/images/social-preview.png` exists; the GitHub setting is not visible from the repository |
| [ ] | Try the install on a clean machine of each system, from the website's links | Owner | macOS first-run steps ("Open Anyway"), Windows SmartScreen steps, Linux `.deb` and AppImage. The posts promise a first-run warning on macOS and Windows; make sure the steps in the README match what you see |
| [ ] | Make a throwaway profile or machine to answer "does it work on X" | Optional | Windows and Linux see less daily use (README "Project status") |

### 1.2 Decisions to take before you post

- **Which names to use for the licence and price.** Use "free and open source (MIT or Apache-2.0)". There is no paid tier, store or donation page in the repository.
- **How to describe how it was built.** Most commits on `main` carry a coding-agent co-author line (154 of 232 on the `release/0.20.0` branch, by `git log --grep "Co-Authored-By: Claude"`), and `AGENTS.md` says so in public. Hacker News and r/rust readers ask. Decide how you describe your own role, and use answer 3.9 or your own words. Do not hide it and do not overstate it.
- **Whether to post in Portuguese.** The issue does not ask for it, so no Portuguese version is included.

### 1.3 Launch day

Order matters: put the plainest, most technical audience first, and spread the rest over a few days, so you can answer every comment.

1. Morning, your time: check the [day-of list](#14-check-on-the-day), then post **Show HN** (2.1). Post the first comment straight away. Stay for at least the first two hours.
2. Reply to every comment, including negative ones, with facts and links. Use [section 3](#3-answers-to-likely-questions). Say "I don't know" or "not yet" when it is true. Do not argue about the unsigned Windows installer: state the decision (3.4) once.
3. Do not ask anyone to upvote, and do not post the link in groups to ask for votes. Hacker News and Reddit both treat that as manipulation.
4. Next day or later: **r/rust** and **r/macapps** (2.2). Read each subreddit's current rules and flair requirements first (they change and are not in this repository). Mention in the post that you are the developer.
5. **Product Hunt** (2.3) on a day you can spend online; its first comment is the maker comment. Prepare the gallery images from `docs/images/` and the film.
6. **Mastodon and Bluesky** (2.4) and **LinkedIn** (2.5) after the first replies are in, so a link goes out with a comment thread behind it.
7. Do not post the same text twice in the same place, and do not post the same day to many subreddits.

### 1.4 Check on the day

- `gh release view --repo MurilloMaia/clipcraft` shows the version the posts name, and the download links on the website work from a private window.
- `gh issue list --repo MurilloMaia/clipcraft --state open` has no unlabelled P0 or P1.
- CI is green on `main` (README badge).
- The numbers in the texts (languages, tools, items) still match the README.
- You have an hour free, and notifications on for the repository (Issues, Discussions, Security advisories).

### 1.5 After: watch for a week

| What | Where | Why |
|---|---|---|
| New issues and discussions | GitHub notifications; `gh issue list --state open --sort created` | Answer within a day; label with the existing labels; a "needs-decision" for anything about the decisions in the ROADMAP |
| Security reports | Repository → Security → Advisories | `SECURITY.md` promises an acknowledgement in 7 days |
| Traffic and clones | Repository → Insights → Traffic (kept 14 days: note the numbers each day or lose them) | Which post sent people |
| Release downloads | `gh release view v<version> --json assets -q '.assets[]\|[.name,.downloadCount]'` | Downloads by system. At the time of the issue: about 50 installer downloads and a few stars |
| Stars and forks | Insights → Forks, the star count | |
| First-run problems | Reports mentioning "Open Anyway", SmartScreen, Accessibility permission, Wayland | These are known and documented; if they repeat, improve the README steps, not the post |
| Translation reviews | #260, #261, #262, and the Italian and Dutch review issues | A launch is when native speakers show up: link them |
| Packaging requests | Comments asking for Homebrew, winget, AUR, Flatpak | Add a thumbs-up count to #303, #304 and #305 |
| One week later | Write down what worked and what did not (a comment on #306 is enough), then close #306 | |

## 2. Texts to post

All in English. They are drafts in the owner's voice ("I"): change the wording to yours. Characters are counted where a place has a limit. A line marked **(add when #303/#304 ship)** is optional and must stay out until that is true.

Facts used, each checked in the repository:

- A private, keyboard-first clipboard manager for macOS, Windows and Linux, written in Rust with egui; a native app, no web view, no account, no server. <!-- README "Why ClipCraft?" -->
- No sync, no analytics, no crash reporting. One network request: an update check at most once a day to GitHub, carrying the version and the system's name, which can be turned off. <!-- SECURITY.md "Threat model in short"; docs/user/updates.md "Privacy" -->
- Secrets are saved under a name; the value goes only to the system's keychain, and History shows a lock and the name. <!-- README "Features"; SECURITY.md -->
- Card numbers, private keys and tokens, and password-like words are spotted and, by default, become temporary items that are never written to disk (60 seconds by default). <!-- README "Features", "Privacy"; docs/user/privacy.md section 1 -->
- AI tools (MCP) are off until turned on; each tool is approved in the app; each thing it may do is Always, Never or for a limited time; secrets, hidden or temporary items, pictures and text that looks like a password, key or card are never given; no tool presses paste or types. <!-- README "Privacy"; SECURITY.md; docs/dev/mcp.md decisions 1, 7, 15 -->
- Snippets with placeholders and their own global shortcuts; paste several items, or one by one; search by exact words, fuzzy letters or a pattern; text from pictures with the system's own recogniser. <!-- README "Features"; docs/user/privacy.md (text from pictures) -->
- Seven app languages in the next release, five on the website. <!-- README "Features"; site/README.md -->
- Free and open source, MIT or Apache-2.0. <!-- Cargo.toml license -->

Honest limits, repeated in every post that has room: developed and used daily on macOS; Windows and Linux are tested in CI but see less daily use; the macOS build is signed with the project's own certificate, not an Apple Developer ID, so macOS warns on first open; the Windows installer is not code-signed; on Wayland some features are limited (README "Linux"); version 0.x. <!-- ROADMAP "Decisions already taken"; README "Install", "Project status" -->

### 2.0 Choosing the language count

`release/0.20.0` adds Italian and Dutch to the app. If 0.20.0 is published before you post, write "seven languages". If not, write "English, Portuguese, Spanish, German and French". The texts below say "seven" in square brackets: `[seven]`.

### 2.1 Show HN

Hacker News rules to re-read first: <https://news.ycombinator.com/showhn.html> and the site guidelines. In short, it must be something people can try, with no sign-up wall; no marketing tone; no asking for upvotes; be around to answer. These are not in this repository, so check them on the day.

**Title** (HN allows 80 characters):

```
Show HN: ClipCraft, a private, keyboard-first clipboard manager in Rust
```

**URL:** `https://github.com/MurilloMaia/clipcraft` (the source and the downloads; the site is linked in the comment).

**First comment** (post it right after submitting):

```
Hi HN, I'm the author. ClipCraft is a clipboard manager for macOS, Windows and Linux. It is a native app written in Rust with egui (no web view, no account, no server), free and open source under MIT or Apache-2.0.

What it does: a searchable history (exact words, fuzzy letters or a pattern), a pop-up on a global shortcut that pastes into the app you were in, snippets in folders with their own shortcuts and placeholders ({date}, {clipboard}, {ask:Name}), pasting several items at once or one by one, text from pictures using the recogniser your system already has, and a keyboard shortcut for nearly everything (all remappable).

What I care about most is what it does not keep:

- Card numbers (Luhn-checked), private keys, API tokens and password-like words are spotted as you copy them and become temporary: hidden, never written to disk, gone after 60 seconds by default.
- Anything you want to keep goes in "Secrets": the value is stored only in the system's keychain (macOS Keychain, Windows Credential Manager, Linux Secret Service). The history shows a lock and the name.
- Nothing is sent anywhere. There is no sync, analytics or crash reporting. The one request it makes is an update check to GitHub at most once a day, with the version and the OS name; it can be switched off. Updates are verified against minisign keys built into the app.
- There is an MCP server (clipcraft-cli mcp) for AI tools, but it is off until you turn it on, each tool has to be approved in the app, each thing it may do is Always, Never or for a limited time, and a secret's value never goes through it. It cannot press paste or type for you. docs/dev/mcp.md has the decisions, and I'd like to hear where you think they are wrong.

Limits, so you don't have to find them: I use it every day on macOS; Windows and Linux are covered by the same CI tests but get less daily use. The macOS build is signed with the project's own certificate, not an Apple Developer ID, so macOS warns the first time; the Windows installer is not code-signed, so SmartScreen warns too. On Wayland, apps can't see which window is in front, so per-app exclusions only work under X11. Idle memory is higher than that of small native clipboard apps (docs/dev/performance.md has my measurements). It is version 0.x.

It was built with coding agents under the rules in AGENTS.md; the commits say so, and the checks (tests, clippy with unwrap and panic denied, cargo-deny, CodeQL, fuzzing of the parsers) run on every pull request.

Site and film: https://murillomaia.github.io/clipcraft/
Downloads: https://github.com/MurilloMaia/clipcraft/releases/latest
Privacy details: https://github.com/MurilloMaia/clipcraft/blob/main/docs/user/privacy.md

I'm glad to answer questions and to hear about Windows and Linux problems especially.
```

<!-- Sources: lints (unwrap/panic denied) AGENTS.md "Conventions"; workflows ci.yml, codeql.yml, fuzz.yml, advisories.yml (cargo-deny) in .github/workflows/; idle memory docs/dev/performance.md; agents AGENTS.md and commit trailers. "all remappable": CHANGELOG 0.15.0 "Every shortcut can be changed". -->

### 2.2 Reddit

Rules differ by subreddit and change; read each sidebar and pinned post on the day. Disclose that you are the developer in the post. Reply to comments. Do not cross-post the same text on the same day.

#### r/macapps

**Title:**

```
ClipCraft: a free, open-source clipboard manager that keeps passwords and card numbers out of your history (I'm the developer)
```

**Body:**

```
I made a clipboard manager called ClipCraft and I'd like feedback from people who use one every day.

What it does
- History you can search by exact words, fuzzy letters ("mtng" finds "meeting") or a pattern; pin what you reuse
- A pop-up on ⇧⌘V that pastes into the app you were in (all shortcuts can be changed)
- Snippets in folders, each with its own global shortcut, with {date}, {clipboard}, {selection} and {ask:Name} placeholders
- Paste several items together, or one by one
- Text from pictures, using macOS's own Vision recogniser, so the picture never leaves your Mac
- Menu-bar icon, per-app exclusions, themes and accent colours, English, Portuguese, Spanish, German, French [and Italian and Dutch]

What it does about privacy
- Card numbers, private keys, API tokens and password-like text are spotted when you copy them and become temporary: hidden, never written to disk, removed after 60 seconds by default
- "Secrets" keep a value in the macOS Keychain, with only the name in the app
- No account, no sync, no analytics. The only request it makes is an update check to GitHub once a day (version and OS name); you can turn it off
- An optional MCP server for AI tools. It is off until you turn it on, you approve each tool, and a secret never goes through it

Honest limits
- It is free, open source (MIT or Apache-2.0) and version 0.x
- It is signed with the project's own certificate, not an Apple Developer ID, so macOS says it cannot check it the first time: System Settings → Privacy & Security → Open Anyway. Every download has a signed checksum and a build attestation
- To paste for you it needs the Accessibility permission; without it, it copies and you press ⌘V
- It is a Rust app (egui), not an AppKit one, so idle memory is higher than a small native app's
- macOS 11 or later, Apple Silicon and Intel

Download: https://github.com/MurilloMaia/clipcraft/releases/latest
Site and film: https://murillomaia.github.io/clipcraft/
It can import from Clipy (snippets) and Maccy (history), so trying it does not cost you your history.
```

<!-- Sources: README Features; Usage (pop-up shortcut, "all shortcuts can be changed" CHANGELOG 0.15.0); macOS 11: README Install; Vision: docs/user/privacy.md (text from pictures); import: README "Backup, restore and import", ATTRIBUTION.md; Accessibility: README Install, macOS step 3. -->

Attach the film (`site/media/clipcraft-film.mp4`) or two screenshots from `docs/images/`.

#### r/rust

**Title:**

```
ClipCraft: a clipboard manager in Rust and egui, with unsafe confined to a few files and a bridge for MCP tools
```

**Body:**

```
I've been building a clipboard manager in Rust for macOS, Windows and Linux and I'd like to hear what you think of its structure. I'm the author. Free and open source, MIT or Apache-2.0.

Stack: eframe/egui 0.38 (upstream, no fork), SQLite for the history, the system keychain for secrets, jiff for dates. Rust 2024, MSRV 1.100.

Some choices:
- A Cargo workspace: the app (egui, platform calls, tray) and a small clipcraft-cli, plus crates with no egui and no system calls (text rules, search, snippets, keymap, import, i18n, the control protocol), so they can be tested and fuzzed alone. Each parser of outside input has a cargo-fuzz target.
- unsafe is denied everywhere except four named files (AppKit and Win32 calls) and each block has a SAFETY comment. unwrap, expect and panic! are denied outside tests; a lock goes through a helper that recovers.
- An MCP server as a separate binary (clipcraft-cli mcp, using rmcp), so tokio and rmcp are in that crate only and the app has no async runtime. The CLI holds no policy: it is a bridge over a socket or pipe that only your user can open, and the app decides every request.
- Source rules checked with ast-grep in CI (no Command::new of a script host, no Result<_, String>, and so on), plus cargo-deny and CodeQL.
- Translations compiled in with rust-i18n; a test fails when a language lacks a key.

Limits: version 0.x; I use it daily on macOS, Windows and Linux are tested in CI but see less use; idle memory is higher than a small native app's (docs/dev/performance.md has measurements and what I tried). It was written with coding agents under the rules in AGENTS.md; the commits say so.

Source: https://github.com/MurilloMaia/clipcraft
Architecture: https://github.com/MurilloMaia/clipcraft/blob/main/ARCHITECTURE.md
```

<!-- Sources: AGENTS.md "Layout", "Conventions" (unsafe files, unwrap denied, ast-grep rules); Cargo.toml (rust-version, edition 2024); README badge MSRV 1.100; egui 0.38 AGENTS.md; "tokio and rmcp stay out of the app" AGENTS.md; docs/dev/mcp.md decision 4; i18n tests AGENTS.md "Checks". Verify "four named files": AGENTS.md lists platform.rs, shortcuts.rs, snippets_ui.rs, ocr_native.rs (plus a CI-only helper). -->

#### r/linux (or a Linux-focused subreddit)

Self-promotion rules on large subreddits can be strict: read them first, and if apps are not allowed, post as a comment in a weekly thread or skip it.

**Title:**

```
ClipCraft: a free, open-source clipboard manager for Linux (X11 and Wayland), with secrets kept in the Secret Service
```

**Body:**

```
I'm the developer of ClipCraft, a clipboard manager for Linux, macOS and Windows, written in Rust. It is free and open source (MIT or Apache-2.0).

On Linux:
- .deb and AppImage on the Releases page; tray icon through StatusNotifierItem (KDE shows it out of the box; GNOME needs the AppIndicator extension)
- Searchable history, snippets with their own shortcuts, pasting several items at once
- Passwords, card numbers and API keys are spotted and become temporary: hidden and never written to disk. "Secrets" store the value in the Secret Service
- No account, no sync, no analytics. One update check to GitHub a day, which you can turn off
- Text from pictures uses tesseract if you have it installed

Limits on Linux: it runs on X11 and Wayland, but on Wayland apps can't see which window is in front, so per-app exclusions and the source app only work under X11, and the global shortcuts (which go through X11) may not work in every Wayland desktop; the pop-up then opens from the tray icon. I use it mostly on macOS, so Linux reports are the most useful thing you can give me.

https://github.com/MurilloMaia/clipcraft/releases/latest
```

<!-- Sources: README "Linux"; docs/user/privacy.md (tesseract); README Features (Secret Service). -->

### 2.3 Product Hunt

Product Hunt has length limits for each field and changes them; check them in the submission form. The text below is sized for 60 characters (tagline) and 260 (description), counted below.

**Name:** ClipCraft

**Tagline:**

```
A private, keyboard-first clipboard manager
```

**Description:**

```
Free, open-source clipboard manager for macOS, Windows and Linux. Searchable history, snippets with shortcuts, passwords and card numbers that delete themselves, secrets in your keychain, and AI tools that stay off until you invite them.
```

**Links:** website <https://murillomaia.github.io/clipcraft/>; code <https://github.com/MurilloMaia/clipcraft>. **Topics:** Productivity, Open Source, Privacy, Developer Tools. **Gallery:** `site/media/clipcraft-film.mp4`, then `docs/images/history-light.png`, `popup.png`, `snippets.png`, `appearance.png`.

**First comment (maker):**

```
Hi, I'm the maker of ClipCraft. I wanted a clipboard manager that remembers what I copy without remembering what I should not: passwords, card numbers and API keys.

So ClipCraft spots them as you copy and turns them into temporary items that are hidden, never written to disk and gone after 60 seconds (you can change that). Anything you want to keep goes in Secrets, which stores the value in your system's keychain and shows only a lock and a name.

The rest is what you'd expect from a clipboard manager, kept fast with the keyboard: a pop-up on a global shortcut, search by exact words, fuzzy letters or a pattern, snippets with their own shortcuts, pasting several items together, and text from pictures using your system's own recogniser.

There is no account, no sync and no analytics. It is free and open source (MIT or Apache-2.0). It has an optional MCP server so an AI tool can read your snippets or, if you allow it, your history, but that is off until you turn it on, you approve each tool, and a secret never goes through it.

What to know: it's version 0.x, I use it daily on macOS, and Windows and Linux get less daily use. The macOS build isn't signed with an Apple Developer ID and the Windows installer isn't code-signed, so both systems warn on first open; every download comes with a signed checksum and a build attestation.

I'd love to hear what you'd want from it, especially on Windows and Linux.
```

### 2.4 Mastodon and Bluesky

Mastodon (500 characters; a link counts as 23, and this text is 503 with the link written out; tags are how people find it):

```
I made ClipCraft: a private, keyboard-first clipboard manager for macOS, Windows and Linux. Free and open source (MIT or Apache-2.0), written in Rust.

It spots passwords, card numbers and API keys as you copy and makes them temporary (never written to disk). Secrets go to your keychain. No account, no sync, no analytics. AI tools (MCP) are off until you invite them.

Version 0.x; your OS warns on first open.

https://murillomaia.github.io/clipcraft/

#opensource #rustlang #privacy #clipboard #foss
```

Bluesky (300 characters):

```
ClipCraft: a private, keyboard-first clipboard manager for macOS, Windows and Linux. Free, open source, written in Rust. Passwords and card numbers become temporary, secrets go to your keychain, nothing leaves your computer. 
https://murillomaia.github.io/clipcraft/
```

### 2.5 LinkedIn (short)

```
I have released ClipCraft, a clipboard manager for macOS, Windows and Linux, as free and open-source software (MIT or Apache-2.0).

The idea is that a tool which sees everything you copy should be careful with it: passwords, card numbers and API keys are spotted as you copy them and kept only briefly, in memory; named secrets go to the system keychain; there is no account, no sync and no analytics. It also has snippets with their own shortcuts, a keyboard-first pop-up, and optional AI-tool access that is off until you turn it on and that never includes secrets.

It is version 0.x and I use it daily on macOS; Windows and Linux are tested in CI but need more real-world use. Feedback and bug reports are welcome.

Site and film: https://murillomaia.github.io/clipcraft/
Source: https://github.com/MurilloMaia/clipcraft
```

### 2.6 Lobsters (optional)

The issue says "maybe". Lobsters is invite-only and has a rule about self-promotion (a submitter should not be most of their own stories); check that you have an account and read its about page. If you post, use the Show HN title without "Show HN:", the tags `rust` and `show` (check that `show` is still a tag), and the repository link.

### 2.7 Optional install line

**(add when #303/#304 ship)** Replace "Download" with the real command, for example `brew install --cask clipcraft` or `winget install clipcraft`. Do not write a command that does not work yet. The names above are placeholders: use what the tap and the winget manifest are actually called.

## 3. Answers to likely questions

Short, in the first person, ready to paste. Trim to the question. Links are to the repository on `main`.

### 3.1 Why another clipboard manager?

```
Three things I wanted together: a clipboard manager that treats passwords, card numbers and keys as something to forget quickly rather than to keep; one that works the same on macOS, Windows and Linux; and one where nearly everything has a key. If another one already does what you need, keep using it: ClipCraft can import Clipy's snippets and Maccy's history, so trying it costs nothing.
```

### 3.2 How are secrets kept?

```
Two separate things. Sensitive text you copy (card numbers checked with the Luhn rule, private keys, known token prefixes, password-like words) becomes a temporary item: hidden, kept only in memory, never written to disk, removed after 60 seconds by default. And when you choose "Save to Secrets", the value goes only to the system's keychain (macOS Keychain, Windows Credential Manager, Linux Secret Service). ClipCraft's own files keep the name, dates, use count and a keyed fingerprint so a later copy of the same value can be shown as a lock. The detection is a set of rules, not magic: it can miss something, and you can add your own rules or exclude an app. What's out of scope is in SECURITY.md: anything that already runs as your user can read the clipboard or the data folder.
```

<!-- docs/user/privacy.md sections 1-3; SECURITY.md "Threat model in short" and "Out of scope". -->

### 3.3 What can the AI tools do, and what can't they?

```
Nothing, until you turn on Settings → AI tools. Then a tool (through `clipcraft-cli mcp`) has to ask to be paired and you approve it in the app. For each paired tool you set what it may do, one by one, to Always, Never, or a limited time. By default a tool can read and fill in your snippets and see status and pause saving; reading your history, saving snippets, the clipboard, files and changes to the history all start on Never.

Even with "Read history" it is never given a secret, a hidden or temporary item, a picture, a copy from an excluded app, or text that looks like a password, key or card number, and it is not told those exist. A snippet folder can be marked "don't share". It cannot press paste or type into another program. Changing a snippet it did not make, importing a file and deleting history items ask you in the app first, and every call is in an activity log (never the item's text).

One honest limit: once you let a tool read something, what that tool and its provider do with it is outside ClipCraft's control. Details: docs/dev/mcp.md and docs/user/privacy.md section 6.
```

<!-- README "Privacy" (AI tools); SECURITY.md; docs/dev/mcp.md decisions 1, 7, 8, 13, 15. Default grants: mcp.md "The tools" ("Every grant but the first two starts on Never"); the first two are Status and pause and Read snippets. -->

### 3.4 Why is the Windows installer unsigned?

```
Signing it needs a code-signing certificate or an Azure Trusted Signing account, which is a cost and an identity check I haven't taken on. That is the only thing missing, and I decided to leave it for now (issue #56, closed as not planned; I'll reopen it when I choose one). Until then SmartScreen says "Windows protected your PC": More info, then Run anyway. Only do that for a file from the Releases page, and check it first: every release has a signed SHA256SUMS.txt (minisign) and a build-provenance attestation that proves the file was built from this repository by its release workflow. README → Verifying downloads has the three commands.
```

<!-- ROADMAP "Decisions already taken"; README Install, Windows, "Verifying downloads". -->

### 3.5 And macOS? Why does it warn?

```
The macOS app is signed with the project's own certificate, not an Apple Developer ID, and it is not notarized, so Gatekeeper warns the first time: System Settings → Privacy & Security → Open Anyway. The stable certificate keeps the Accessibility permission and keychain access across updates. Details and how to check the certificate: docs/release/macos-signing.md.
```

<!-- ROADMAP; README Install (macOS); docs/release/macos-signing.md. Issue #55 is closed, but ROADMAP and README still say Developer ID is not in place: confirm before you post. -->

### 3.6 How are updates verified?

```
Once a day ClipCraft asks GitHub Releases whether there is a newer version (a single HTTPS request, carrying the app version and the OS name, nothing you copied; GitHub sees your IP address like for any request), and you can turn the automatic check off. "Download and install" only runs when you press it. It first downloads SHA256SUMS.txt and its minisign signature, checks the signature against one of two public keys built into the app, then checks that the installer's hash is in that list, and refuses anything that isn't. Only HTTPS and GitHub's hosts are allowed. docs/user/updates.md has the whole procedure and how the keys are rotated.
```

<!-- docs/user/updates.md "Privacy", "Download and install", "Release signing keys". -->

### 3.7 Do you collect telemetry?

```
No. There is no account, no sync, no analytics and no crash reporting. The only connection ClipCraft makes by itself is the update check above, and it can be switched off. Text from pictures uses your system's own recogniser and the picture is never sent to a network service. The one way your text can leave your computer is an AI tool you paired yourself. SECURITY.md and docs/user/privacy.md say the same, and the code is open for you to check.
```

<!-- README "Privacy"; SECURITY.md threat model; docs/user/privacy.md (text from pictures). -->

### 3.8 Why egui and not a native toolkit? Why is it using that much memory?

```
One codebase for three systems, in Rust, with its own widget set and design tokens. The price is that an egui app uses more idle memory than a small native one; I measured it against two native macOS clipboard managers and wrote the numbers down, including where it loses (docs/dev/performance.md). The history lives in SQLite and pictures on disk, so memory barely moves as the history grows, and I'm still working on the fixed cost.
```

<!-- docs/dev/performance.md "What the 2026-12-08 runs found". -->

### 3.9 Was it written by an AI?

```
It is built with coding agents, under the rules in AGENTS.md, and the commit history shows it (the co-author lines). The rules make an agent search for existing work, keep each change to one purpose, add tests for bug fixes, and never touch real user data. Everything runs through the same checks as any pull request: tests, clippy with warnings denied, cargo-deny, CodeQL and fuzzing of the parsers. [Add here, in your own words, what you decide, review and test yourself.]
```

<!-- AGENTS.md "How to work", "Checks", "Hard rules"; git log trailers. The bracket is for the owner. -->

### 3.10 Does it sync between my computers?

```
No, and that is on purpose: there is no account and no server. You can make a backup to a folder you choose, and restore it or import it on another computer (Settings → Backup & data).
```

<!-- README "Privacy" (no sync); README "Backup, restore and import". -->

### 3.11 How is it different from Maccy or Clipy?

```
I'd rather not speak for them; they are good projects and ClipCraft imports from both. What ClipCraft does is in the README: sensitive text that becomes temporary, secrets in the keychain, snippets with placeholders and their own shortcuts, one app for macOS, Windows and Linux, and AI-tool access that is off by default. Try it with your own history: Settings → Backup & data imports Clipy's snippets and Maccy's history.
```

<!-- ATTRIBUTION.md "Tools and projects credited" (names used only for what the importer reads). Nothing about what those apps lack is claimed. -->

### 3.12 Does it work on Wayland?

```
It runs, with limits. Apps can't see which window is in front on Wayland, so per-app exclusions and "where did this copy come from" only work under X11, and global shortcuts, which go through X11, may not work in every desktop; then the pop-up opens from the tray icon. KDE shows the tray icon out of the box; GNOME needs the AppIndicator extension.
```

<!-- README Install, Linux. -->

### 3.13 Which languages, and who checked them?

```
The app speaks English, Portuguese (Brazil), Spanish, German and French, with Italian and Dutch in the next release. They were written from the meaning of the English text with the clipboard vocabulary of two other open-source clipboard apps as a reference, and Spanish, German, French, Italian and Dutch have not been read by a native speaker yet. I'd be glad of reviews: crates/clipcraft-i18n/i18n/README.md says how.
```

<!-- README Features; ATTRIBUTION.md; ROADMAP "Help wanted"; CHANGELOG [Unreleased]. -->

### 3.14 Why version 0.x? Is my history safe to update?

```
It is before 1.0, so things may change, but existing data files keep loading (a project rule) and a file ClipCraft can't read is kept aside, never overwritten. Security fixes go into the latest release only.
```

<!-- AGENTS.md "Hard rules" (backward compatibility); SECURITY.md "Supported versions". -->

### 3.15 Can I get it with brew or winget?

```
On macOS, yes: brew install --cask murillomaia/tap/clipcraft. winget is planned (issue #304 on GitHub); on Windows, download from the Releases page for now.
```

## Where each claim comes from

| Claim | Source |
|---|---|
| Free; MIT or Apache-2.0 | `Cargo.toml` (`license`), `LICENSE-MIT`, `LICENSE-APACHE`; README "License" |
| macOS 11 or later; Windows; Linux X11 and Wayland | README "Install" |
| Rust, egui, SQLite, no web view, no account, no server | README "Why ClipCraft?"; `AGENTS.md` (first paragraph) |
| No sync, analytics or crash reporting; one request a day | `SECURITY.md` "Threat model in short"; README "Privacy"; `docs/user/updates.md` "Privacy" |
| Update verification | `docs/user/updates.md` "Download and install", "Release signing keys" |
| Temporary items: never written to disk; 60 s default (10 s to 1 h) | README "Features"; `SECURITY.md`; `docs/user/privacy.md` |
| Secrets in the system keychain; name, dates, use count, fingerprint in files | README "Privacy"; `SECURITY.md` |
| AI tools: off by default, grants, what they never get, no paste or typing | README "Privacy"; `SECURITY.md`; `docs/dev/mcp.md` decisions 1, 7, 13, 15 |
| 20 MCP tools | `docs/dev/mcp.md` header; `AGENTS.md` |
| Windows installer unsigned, decision | `ROADMAP.md` "Decisions already taken" (#56, closed as not planned) |
| macOS signed with the project's own certificate | `ROADMAP.md`; README "Install"; `docs/release/macos-signing.md` |
| Idle memory higher than small native apps | `docs/dev/performance.md` (the 2026-12-08 table) |
| Seven app languages, five on the site; native review pending | README "Features"; `site/README.md`; `ROADMAP.md` "Help wanted"; `CHANGELOG.md` `[Unreleased]` |
| Import from Clipy and Maccy | README "Backup, restore and import"; `ATTRIBUTION.md` |
| Film: 35 s, 1080p, no sound | `site/video/README.md` |
| Built with coding agents | `AGENTS.md`; commit trailers (`git log --grep "Co-Authored-By: Claude"`) |
| Homebrew tap; winget and AUR not done | [MurilloMaia/homebrew-tap](https://github.com/MurilloMaia/homebrew-tap); `ROADMAP.md` (#304, #305), open on GitHub |

### Left out because it could not be checked

- Any statement about what Maccy, Clipy or any other product does or does not do (not in the repository, and ATTRIBUTION.md does not allow copying their wording).
- Rules of Hacker News, Reddit, Product Hunt and Lobsters beyond the broad points above, and Product Hunt's field limits: they live outside the repository. Read them on the day.
- Whether the repository's social preview image is set, and the current download and star counts.
- "Encrypted at rest": nothing in the repository says the history file is encrypted, so no post says it or denies it.
