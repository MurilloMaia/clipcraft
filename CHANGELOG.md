# Changelog

All notable changes to ClipCraft are written down here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

To release: move the notes from "Unreleased" under a new version heading, set the same
`version` in `Cargo.toml`, commit, and push a tag `v<version>`. The release workflow builds
the installers and attaches them to a draft release on GitHub for review.

## [Unreleased]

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

