# Update check

ClipCraft can tell you when a newer version is out (#74). Downloading and installing it is
a separate step (#75).

## Where it looks

The feed is this repository's own GitHub Releases, as decided in #73:

```
https://api.github.com/repos/MurilloMaia/clipcraft/releases/latest
```

The URL is the `RELEASES_URL` constant in `src/update.rs`, so it can move later. The app
reads `tag_name` (`vX.Y.Z`, as `.github/workflows/release.yml` creates it), `html_url` and
`body` (the release notes). It compares the tag as semver with the running version
(`CARGO_PKG_VERSION`):

- A higher version is shown as an update.
- The same version, a lower one, or a pre-release (unless you are already running one)
  counts as "up to date".
- A tag that isn't a version is never shown as an update.

`releases/latest` returns only **published** releases. A draft created by the release
workflow stays invisible until someone presses "Publish release" on GitHub.

**While the repository is private,** the API answers 404 to anyone without a token. The app
treats that as "No update information is published yet". It is not an error, and no token is
ever shipped in the app.

## When it checks

- **Automatically:** at most once every 24 hours, about 20 seconds after start-up and then
  while ClipCraft runs. This needs "Check for updates automatically" (Settings → Privacy &
  secrets), which is on by default. The time of the last attempt is saved in `settings.json`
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
GitHub sees the request's IP address, as it does for any web request. A test checks the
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

## Checking it by hand

`CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking` with `--screenshot` renders each
state without any network (see [testing.md](testing.md)). The tests in `src/update.rs` use only a fake
feed on `127.0.0.1`.
