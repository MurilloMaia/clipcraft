# Update check

ClipCraft can tell you when a newer version is out (#74), and download and install it for you
(#75, see [Download and install](#download-and-install) below).

## Where it looks

The feed is this repository's own GitHub Releases, as decided in #73:

```
https://api.github.com/repos/MurilloMaia/clipcraft/releases/latest
```

The URL is the `RELEASES_URL` constant in `apps/clipcraft/src/update.rs`, so it can move later. The app
reads `tag_name` (`vX.Y.Z`, as `.github/workflows/release.yml` drafts it and `.github/workflows/publish.yml` publishes it), `html_url` and
`body` (the release notes). It compares the tag as semver with the running version
(`CARGO_PKG_VERSION`):

- A higher version is shown as an update.
- The same version, a lower one, or a pre-release (unless you are already running one)
  counts as "up to date".
- A tag that isn't a version is never shown as an update.

`releases/latest` returns only the latest **published, non-pre-release** release. The release
workflow publishes releases directly (not as drafts); a tag like `v0.8.0-rc.1` becomes a
pre-release, which `releases/latest` skips, so people on a normal version never see it.

The repository is public, so the API needs no token, and none is ever shipped in the app. If
no release is published yet the API answers 404; the app treats that as "No update
information is published yet". It is not an error.

## When it checks

- **Automatically:** at most once every 24 hours, about 20 seconds after start-up and then
  while ClipCraft runs. This needs "Check for updates automatically" (Settings → About),
  which is on by default. The time of the last attempt is saved in `settings.json`
  (`update_last_check`).
- **On demand:** "Check for updates" in Settings → About and in the menu-bar / tray menu.
  This works even when automatic checks are off.

Each check runs on a background thread with a 10-second timeout, so it never blocks the
window.

## What you see

- **A newer version:** About shows "Version X is available", the release notes and a button
  that opens the release page. A small dot appears on the Settings tab and beside About, and
  the tray menu gets a "Version X is available…" line. The version is remembered
  (`update_known` in `settings.json`), so the dot is still there after a restart.
- **Up to date:** About shows "ClipCraft is up to date (version Y)" and when it last checked.
- **Couldn't check** (offline, timeout, 403 or rate limit, an answer it can't read): after a
  check you asked for, About says "Couldn't check for updates. Try again later." After an
  automatic check, nothing is shown.

ClipCraft never shows a pop-up, a toast or a dialog for any of these while you work.

## Privacy

A check is a single HTTPS GET to `api.github.com` with these headers:

| Header       | Value                                       |
|--------------|---------------------------------------------|
| `User-Agent` | `ClipCraft/<version> (<macOS/Windows/Linux>)` |
| `Accept`     | `application/vnd.github+json`               |
| `Host`       | `api.github.com`                            |

The check sends no cookies, accounts, identifiers or tokens, and never anything you copied.
GitHub sees the request's IP address, as it does for any web request. "Download and install"
(only when you press it) sends the same User-Agent, with `Accept: application/octet-stream`,
to fetch `SHA256SUMS.txt`, its signature `SHA256SUMS.txt.minisig` and the installer from
GitHub. A test checks the
exact headers against a local fake server (`checks_a_local_fake_feed`).

## TLS

The requests are made with [ureq](https://crates.io/crates/ureq). On macOS and Windows it
uses the system's TLS (Security.framework, SChannel). On Linux it uses rustls. On all three,
certificates are always verified, against the Mozilla root list built into the app, and a
redirect may never leave https. None of the three platforms needs OpenSSL. Like most
programs, the check honours the `HTTPS_PROXY` / `ALL_PROXY` environment variables when
they are set.

"Open the release page" opens only `https://github.com/MurilloMaia/clipcraft/releases/…`
links. Any other link in the answer is dropped.

## Download and install

When About shows a newer version, it also offers **Download and install** if the release has
an installer for this system, a `SHA256SUMS.txt` and its signature `SHA256SUMS.txt.minisig`.
Without them About points to the release page instead. The code is `apps/clipcraft/src/update_install.rs`.

### Which file

The release's assets come with the same `releases/latest` answer (`assets[].name`,
`browser_download_url`, `size`). Only links under
`https://github.com/MurilloMaia/clipcraft/releases/download/` are kept. The installer is
picked by one table (`RULES`, `ARCH_WORDS`, `UNIVERSAL_WORDS` in `update_install.rs`), so the
names can follow the release workflow:

| This copy | Asset (today's name) | Matched by |
|---|---|---|
| macOS | `ClipCraft_<v>_universal.dmg` | starts with `clipcraft`, ends `.dmg`; `universal` first, then `aarch64`/`arm64` or `x86_64`/`x64`/`intel`, then no processor word |
| Windows | `ClipCraft_<v>_x64-setup.exe` | ends `-setup.exe` (or `_setup.exe`, `.setup.exe`, `-installer.exe`), this processor |
| Linux, run as an AppImage (`$APPIMAGE` set) | `ClipCraft_<v>_x86_64.AppImage` | ends `.AppImage`, this processor |
| Linux, installed from the `.deb` (`/usr/bin/clipcraft` and dpkg lists `clipcraft`) | `clipcraft_<v>_amd64.deb` | ends `.deb`, this processor |
| checksums | `SHA256SUMS.txt` | that name (also `SHA256SUMS`, `sha256sums.txt`) |
| signature | `SHA256SUMS.txt.minisig` | the checksum file's name plus `.minisig` |

Names are matched without regard to case. A name for another processor is never taken. A copy
built from source (Linux, neither AppImage nor `.deb`) gets no button, only the release page, and
so does a copy installed from the `.rpm` (#305): no rule matches a `.rpm`, so it is never
downloaded, and `dnf` or `zypper` installs the new one.

### Steps

1. **Signed checksums first.** `SHA256SUMS.txt` (at most 64 KB) and `SHA256SUMS.txt.minisig`
   (at most 4 KB) are downloaded, with the same host rules and from the same release as the
   installer. The signature must be valid for one of the two minisign public keys built into
   the app (`SIGNING_KEYS`, see [Release signing keys](#release-signing-keys)), and its
   trusted comment (signed too) must name `file:SHA256SUMS.txt` and `version:<this version>`,
   so a signature can't be reused from another file or an older release. A missing or invalid
   signature stops here: nothing is downloaded, and About says to get the version from the
   release page instead. Only then is the file read; both the `sha256sum` format
   (`<hex>  <name>`, `<hex> *<name>`) and the BSD one (`SHA256 (<name>) = <hex>`) are
   understood. If it lists nothing for the installer, nothing is downloaded.
2. **Download** to `<temp>/clipcraft-update-<version>-<unique>/<name>.part` on a background thread,
   with progress and Cancel. Only HTTPS, only `github.com`, `objects.githubusercontent.com`
   and `release-assets.githubusercontent.com` on port 443; every redirect is checked against
   the same list (at most 5). Limits: 512 MB, exactly the size GitHub lists, 15 s to connect,
   30 s without a byte, 30 minutes in all. Cancel or any failure deletes the partial file
   and the folder. The folder is made new for each download, readable only by you (0700),
   and never one that already exists, so on Linux (where `/tmp` is shared) nobody else can
   swap the file between the check and its use. The links are checked again (this
   repository's release downloads, the installer, `SHA256SUMS.txt` and its signature from the
   same release)
   even when they come from the last check saved in `settings.json`.
3. **Verify** the SHA-256. A mismatch deletes the file and says so. An unverified file is
   never installed or opened.
4. **Prepare** it:
   - **macOS:** the `.dmg` is mounted read-only (`hdiutil attach -nobrowse -readonly`), its
     `ClipCraft.app` is checked (bundle id `io.github.murillomaia.clipcraft`, or from 0.24.0
     the publisher's `br.com.zairon.clipcraft`, which must carry the team's Developer ID
     signature whatever this copy is; and the expected version) and copied with `ditto` to a hidden `.ClipCraft.app.update` beside the running
     app, checked again with `codesign --verify --strict`, and the image is unmounted. If the
     running copy is signed with the project's release certificate (its designated
     requirement is `RELEASE_REQUIREMENT` in `apps/clipcraft/src/update_install.rs`, see
     [macos-signing.md](../release/macos-signing.md#the-projects-release-identity)), the staged app must
     satisfy that same requirement or the Developer ID one of ClipCraft's publisher
     (`DEVELOPER_ID_REQUIREMENT`, from 0.23.0, or `DEVELOPER_ID_REQUIREMENT_NEW` for the new
     identifier, from 0.24.0; a Developer ID copy accepts only Developer ID)
     (`codesign --verify --strict -R =<requirement>`), or
     the update stops with "Couldn't get the update ready": an update can't swap a
     release-signed ClipCraft for an ad-hoc or differently signed one. A copy that isn't
     release-signed (ad-hoc releases up to 0.8, CI and local builds) keeps the plain check, so
     it can move on to a release-signed version. If the
     app's folder can't be written (or this copy isn't an installed `.app`), About offers
     "Open the disk image" instead.
   - **Windows:** the verified `setup.exe` is kept as it is.
   - **Linux AppImage:** the new AppImage is copied beside `$APPIMAGE` as a hidden
     `.<name>.update`, made executable.
   - **Linux `.deb`:** kept as it is. ClipCraft never runs `dpkg` or `apt` as root: About
     offers "Open the package" (the system's software installer, through `xdg-open`) and
     shows the `sudo apt install <file>` line.
5. **Ready.** About shows "Restart to update". Nothing restarts until it is pressed.

### Restart to update

- **macOS and AppImage:** a small helper (`/bin/sh -c <script> … <pid> <current> <staged>
  <backup>`: the script is a constant, never a file, and the paths are only arguments) waits
  up to a minute for ClipCraft to quit, renames the current copy to a hidden
  `.<name>.previous`, renames the staged copy into its place, and renames the old one back if
  that fails. If an old `.previous` is in the way and can't be removed, it swaps nothing. Then
  it starts the app (`open` on macOS) and removes the backup. History, snippets, secrets and
  settings live outside the app, so they are untouched.
- **Windows:** the NSIS installer starts (per-user, no administrator rights) and ClipCraft
  quits so it can replace the files; the installer offers to start ClipCraft at its end.
- The command line, `clipcraft-cli`, is inside each package (in the `.app`, in the AppImage,
  in the Windows install folder, in the `.deb`), so an update replaces it together with the
  app. Nothing updates it on its own.
- If the helper or installer can't start, About says why and ClipCraft keeps running as it
  is. Quitting ClipCraft without restarting removes the staged copy.

### Failures

Every failure (no checksum, no or a bad signature, mismatch, offline, stalled, HTTP error, unexpected host, wrong
size, disk full, mount or copy failed) ends in a line in About that says what happened and
that nothing was installed (or that the current version is unchanged), with "Try again".

### Guards

"Download and install", "Restart to update" and "Open …" refuse in practice mode and from a
tour's own code (`ShelfApp::download_update`, `restart_to_update`, `open_update_file`, checked
by `guarded_calls_stay_guarded` and the rogue-tour test), and do nothing in `--screenshot`
runs.

### macOS: paste permission and keychain access after an update

macOS ties the paste permission and the keychain "Always Allow" choice to the
app's signature (its designated requirement, see [macos-signing.md](../release/macos-signing.md)).

- **Release-signed copy to a release-signed update:** releases are signed with the project's
  release certificate, so both have the same designated requirement and macOS should keep
  both permissions. About says so next to "Restart to update".
- **Any other copy** (an ad-hoc release up to 0.8, a CI build, a copy built with the local
  identity): the new version is signed differently from the copy it replaces, so **after the
  update macOS will probably ask once more** to switch on ClipCraft under Privacy & Security (the
  [install steps](../../README.md#macos) name the list for each macOS version; the switch may still show on, for the old copy) and to let ClipCraft use its
  keychain items. Later updates between release-signed versions should keep them. About says
  this next to "Restart to update" and "Open the disk image".

Nothing is lost either way: the secrets stay in the keychain, they only need that permission
again. If pasting stays blocked, see [Troubleshooting](../release/macos-signing.md#troubleshooting).
Since 0.24.0, releases are signed with a Developer ID and notarized (#55), so Gatekeeper
does not warn on first open. The update from 0.23.0 or earlier to a Developer ID release asks
once more for both permissions.

### What only a real release can check

- GitHub's real redirect target for asset downloads (the tests use a fake one on 127.0.0.1).
- macOS: Gatekeeper on the swapped app. ClipCraft's own download carries no quarantine flag,
  and releases are signed with a Developer ID and notarized (#55) since 0.24.0, but
  `codesign --verify` must pass on the published app.
- macOS: that the paste permission and keychain access really carry over from one
  release-signed version to the next (the certificate is self-signed and not trusted on
  users' Macs; see [macos-signing.md](../release/macos-signing.md#the-projects-release-identity)), and
  that the release-signed check accepts the next real release.
- Windows: SmartScreen on the unsigned installer (#56), and the installer's own exit (ClipCraft
  has quit by then, so it can't see the exit code).
- Linux: `xdg-open` on a `.deb` depends on the desktop's software installer.

## Release signing keys

The release workflow signs `SHA256SUMS.txt` with [minisign](https://jedisct1.github.io/minisign/)
and the app checks that signature before it reads the checksums. Without it, whoever can
publish a release (a stolen GitHub session or token, a compromised release job) could write the
installer and its checksum alike. Two public keys are built into the app
(`SIGNING_KEYS` in `apps/clipcraft/src/update_install.rs`); a signature by either one is accepted:

| Key | Key id | Public key | Where the private key is |
|---|---|---|---|
| Primary | `794848951FA622E5` | `RWTlIqYflUhIeXJzIueNuqtzL1Odg7dBr8bUr2tOoUQVoRlCfxebAilg` | GitHub Actions environment `release` (deployment policy: `main` only, with the owner as required reviewer), secrets `MINISIGN_SECRET_KEY` (the password-protected key file) and `MINISIGN_PASSWORD` |
| Backup | `4A655DD8107DC728` | `RWQox30Q2F1lSkzWNQfbSnnGWaqg94y7F84rs9FcUaS9A/yeAxxniHTE` | offline only, with its password, never on GitHub or on a machine that builds releases |

The `draft` job of `.github/workflows/release.yml` (it runs on the release commit on `main`, after the owner approves the `release` environment) writes the key to a file under
`$RUNNER_TEMP` (mode 0600), signs with the password on stdin and the trusted comment
`timestamp:<unix> file:SHA256SUMS.txt version:<version>`, deletes the key file, checks the
signature with the primary public key (and that the app has that key), and only then uploads
`SHA256SUMS.txt.minisig` with the other assets, to a draft release that `publish.yml` publishes when the tag is pushed. If signing fails there is no draft and nothing is published:
copies newer than 0.8.1 refuse to install an update without the signature. (0.8.0 and 0.8.1
don't know about it and ignore the extra file.)

### Rotating a key

A new app version can only bring new keys if the copies already installed trust it, so a
rotation always ships through a release signed by a key those copies have:

1. Make a new pair (`minisign -G`), with a password, on an offline machine.
2. Release a version whose `SIGNING_KEYS` holds the new key (and the key that stays), signed by
   a key the installed copies know: the primary if it is still safe, else the backup.
3. Put the new private key and its password into the `release` environment (replacing the old
   secrets), and update the public key in `release.yml`, README.md and SECURITY.md.
4. Once most copies run a version with the new key, the old one can be dropped from
   `SIGNING_KEYS` in a later release.

If the primary key leaks: delete its secrets from GitHub at once, release the next version
signed by hand with the backup key (with a new primary built in, as above; the workflow signs
and checks with the primary only, so sign `SHA256SUMS.txt` offline and add the `.minisig` to that
release by hand), and make a new backup. A copy that is never updated keeps trusting the old keys; that is the reason the backup
exists and stays offline. If both keys were lost, installed copies could only be updated by
downloading the new version by hand.

## Checking it by hand

`CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking` (and, for Download and install,
`downloading|verifying|ready|manual|install-failed|cancelled`) with `--screenshot` renders each
state without any network (see [testing.md](../dev/testing.md)). The tests in `apps/clipcraft/src/update.rs` and
`apps/clipcraft/src/update_install.rs` use only a fake feed on `127.0.0.1` and a fake installer.
