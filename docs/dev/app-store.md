# Mac App Store edition (#475)

A plan, not a shipped feature. Decided by the owner on 2026-12-23: build a Mac App Store
edition and **try to keep automatic paste**; if App Review rejects it, ship the same edition
copying only. The download from the website (Developer ID, notarized) stays the main one and
does not change.

## What is known

- The App Sandbox does not by itself stop pasting. A sandboxed app can ask to post key events
  (`CGRequestPostEventAccess`); the Accessibility (`AXUIElement`) APIs do not work there.
  Maccy's store build is sandboxed and posts ⌘V.
- **The risk is App Review.** In October and November 2026 two developers reported new
  clipboard managers rejected under guideline 2.4.5 for pasting
  ([Clipbara](https://github.com/mobrava/Clipbara/pull/76),
  [ClipRaven](https://dev.to/nwlsrb/i-shipped-a-mac-clipboard-manager-heres-what-went-wrong-along-the-way-2jca)).
  The second one used only the post-event permission.
- A small ad-hoc signed probe app with the sandbox on, on macOS 27.2.1: global shortcuts
  register, the app can add, read and delete its own Keychain item, the app in front is
  visible, and `pmset` and `ioreg` run. **The paste works:** with the permission granted to the
  probe itself, its ⌘V arrived in TextEdit (checked by the owner on 2026-12-23).
- **Not yet checked:** reading Keychain items written by the Developer ID copy, and macOS 27.3,
  which splits the permission in two.

## The edition

Two Cargo features on `apps/clipcraft`, both off by default:

| Feature | Meaning |
|---|---|
| `app-store` | The sandboxed edition: everything below that is removed or replaced. |
| `app-store-paste` | That edition may post ⌘V. Building without it is the answer to a rejection. |

Without `app-store-paste`, choosing an item copies it and ClipCraft says plainly
"Copied. Press ⌘V to paste." No post-event call is compiled in. The paste queue stays there,
since it pastes nothing by itself: each press of its shortcut puts the next item on the
clipboard, as it does when "Paste automatically" is off.

| Feature of ClipCraft | In the store edition |
|---|---|
| History, search, snippets, secrets, shortcuts, menu bar | Stays; each is checked in the sandbox |
| Automatic paste (the paste queue included), cursor position in a snippet | Only with `app-store-paste` |
| Text selected in another app (`{selection}`, #375) | Removed |
| Update check and in-app update | Removed (2.4.5 vii); with it goes all network use |
| Start at login (LaunchAgent) | `SMAppService`, macOS 13 or later |
| `clipcraft-cli`, MCP, adding ClipCraft to AI apps | Not in the first version |
| Automatic backup folder, screenshot folder | The person picks the folder; a security-scoped bookmark keeps it |
| Import from Clipy or Maccy | Through the system's open panel |

A part that is removed leaves no dead button or setting behind, and `settings.json` written by
either edition keeps loading in the other.

**Data.** The sandboxed copy keeps its data in its container. A person who switches imports a
backup made by the other copy; the onboarding says so. Apple's container migration manifest
is not used: it moves the files, which would leave the website copy empty.

## Phases

Each one is a pull request of its own, against the branch the owner picks (`main` or
`release/0.25.0`), with its code-level steps written when it starts. All user-visible text
goes into the four locale files.

1. **Prove the paste.** Done on 2026-12-23 (macOS 27.2.1). Run the probe again on 27.3.
2. **The feature flags and the updater.** Add `app-store`; leave out `update.rs`,
   `update_install.rs` and their callers in `app.rs` and `about_ui.rs`, and the update settings.
3. **Paste.** In `platform.rs`, `can_paste` and `ask_paste_permission` use
   `CGPreflightPostEventAccess` and `CGRequestPostEventAccess` in this edition. Check the
   callers and their wording in `app.rs`, `views.rs`, `about_ui.rs`, `history_ui.rs` and
   `tour_ui.rs`. Add `app-store-paste`, and the copy notice for when it is off. Which
   Privacy & Security list shows the permission is checked on the first packaged build.
4. **Leave out what cannot work.** Selection reading, the AI tools screens and the control
   channel; replace the LaunchAgent with `SMAppService` (a new dependency: check its licence).
5. **Folders the person picks.** Security-scoped bookmarks for the backup and screenshot
   folders (`chosen_folders.rs`); new settings fields default to empty. An import is one file
   from the open panel, so it needs no bookmark. Bringing Clipy's settings over is left out:
   the sandbox does not let the app read them.
6. **Packaging.** `packaging/macos/appstore/` (sandbox entitlements: `app-sandbox`,
   `files.user-selected.read-write`, `files.bookmarks.app-scope`; no network) and
   `scripts/package-appstore.sh`: universal build, `.app`, embedded provisioning profile,
   `codesign`, `productbuild` into a `.pkg`. The release workflows are not touched.
7. **Submit.** TestFlight first, then review. The review notes say what ⌘V is sent for, and
   that the app sends nothing anywhere.
8. **CI**, once a submission has been accepted: a build and clippy run with the features, in a
   workflow pull request of its own.

## The website copy's bundle id

The owner chose to move the website copy from `io.github.murillomaia.clipcraft` to
`br.com.zairon.clipcraft` too. Windows and Linux keep their identifiers. Releases up to
0.23.0 update themselves only to an app with the old id (`BUNDLE_ID`, `RELEASE_REQUIREMENT`
and `DEVELOPER_ID_REQUIREMENT` in `update_install.rs`), so the move takes two releases:

1. A release that keeps the old id and whose updater also accepts the new one.
2. A later release with the new id: the macOS packaging, `scripts/package-macos.sh`, the
   `package.yml` workflow (a pull request of its own) and the docs.

Before the second one, check on a Mac that secrets saved under the old id still load, and
what macOS asks. The release notes say that the paste permission has to be granted again. A
copy that skips the first release cannot update itself to the second and is downloaded once
by hand. History and settings stay: the data folder is not named after the bundle id.

## Build and upload (the owner does this)

Once, in Xcode → Settings → Accounts → Manage Certificates (or on the developer portal):
an **Apple Distribution** and a **Mac Installer Distribution** certificate, and on the portal a
**Mac App Store Connect** provisioning profile for `br.com.zairon.clipcraft` with the Apple
Distribution certificate. `security find-identity -v` lists the two identity names.

```sh
scripts/package-appstore.sh \
  --app-identity "Apple Distribution: Zairon Tecnologia LTDA (7G847XD5U2)" \
  --installer-identity "3rd Party Mac Developer Installer: Zairon Tecnologia LTDA (7G847XD5U2)" \
  --profile ~/Downloads/ClipCraft_Mac_App_Store.provisionprofile
```

Upload `dist/appstore/ClipCraft_<version>_<build>.pkg` with the Transporter app. The version
must be the one on the App Store Connect page. The script takes it from `Cargo.toml`, so build
from a release's commit: About, the bundle and the store then say the same version.

App Store processing refuses two things a plain build has, and the script takes care of both:
private macOS APIs that winit 0.30 compiles in (it builds a patched copy of winit, for this
edition only, and stops if any is left) and an icon that is only an `.icns` (it compiles
`Assets.car`). `--copy-only` builds the edition without
automatic paste, and `--unsigned` checks the build without certificates.

## App Store Connect (the owner does these)

1. Bundle id (decided 2026-12-23): `br.com.zairon.clipcraft`, for both macOS copies (see
   "The website copy's bundle id" below). Before submitting, check on one Mac that running
   one copy after the other leaves the website copy's data and settings as they were.
2. Register that App ID under team `7G847XD5U2`. Done.
3. Create an **Apple Distribution** and a **Mac Installer Distribution** certificate, and a
   **Mac App Store** provisioning profile for the App ID. Keys stay on the owner's Mac.
4. Create the app record. Done on 2026-12-23: the store name is **ClipCraft: Clipboard
   Manager** ("ClipCraft" alone was taken), SKU `clipcraft-mac`. The installed app is still
   called ClipCraft. Category Productivity, price free.
5. Privacy: "Data not collected", with a public privacy policy address for
   [docs/user/privacy.md](../user/privacy.md) (its GitHub page, or a page added to the website).
6. Screenshots, description, and the export compliance question about encryption.

## Cost per release

No fee beyond the developer membership. A second build to sign and upload, a new build number,
a wait for review, and new store screenshots when the screens change.
