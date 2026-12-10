# Security policy

ClipCraft sees everything you copy, including passwords, card numbers and keys. We take
reports about its security seriously and thank everyone who reports a problem responsibly.

## Reporting a vulnerability

**Please do not open a public issue, discussion or pull request for a security problem.**

Report it privately through GitHub's private vulnerability reporting:

1. Go to the repository's **Security** tab.
2. Click **Report a vulnerability**
   ([direct link](https://github.com/MurilloMaia/clipcraft/security/advisories/new)).
3. Describe the problem, the affected version and system, and how to reproduce it. A proof of
   concept helps. Please use made-up data, never real secrets, in reports and screenshots.

What to expect:

- An acknowledgement within 7 days.
- An assessment and, if the report is confirmed, a plan for a fix. We keep you informed while
  we work on it.
- A fix in a new release, with a GitHub security advisory that credits you, unless you prefer
  to stay anonymous.

Please give us a reasonable time to release a fix before you disclose the problem publicly.
ClipCraft is maintained in spare time, so response times are best effort.

## Supported versions

ClipCraft is before 1.0. Security fixes go into the latest release only; there are no
backports to older versions.

| Version | Supported |
| --- | --- |
| The [latest release](https://github.com/MurilloMaia/clipcraft/releases/latest) | Yes |
| Anything older | No |

## Threat model in short

What ClipCraft is designed to protect, and what it is not:

- **Clipboard data stays on your computer.** History, snippets and settings are files in your
  own user data folder. ClipCraft has no account, sync, telemetry or crash reporting, and it
  never sends anything you copied over the network. The one way your text can leave is an AI
  tool you paired yourself (below): what that tool reads goes to its provider.
- **Secrets live in the operating system's vault.** Values saved as secrets are stored only
  in the macOS Keychain, Windows Credential Manager or Linux Secret Service, under the
  service name `ClipCraft`. ClipCraft's own files hold only each secret's name, dates, use
  count and a keyed 128-bit fingerprint. The fingerprint key is stored in the data folder,
  readable only by your user account.
- **Sensitive text is kept out of files.** Text that looks like a card number, a private key
  or token, or a password is masked and, by default, kept only in memory for a short time.
  Temporary and hidden items are never written to disk.
- **One network request.** The only connection ClipCraft makes on its own is the update
  check: at most once a day, one HTTPS GET to `api.github.com` for this repository's latest
  release, carrying the app version and the operating system name. Certificates are always
  verified, redirects may not leave HTTPS, and the release-page button opens only
  `https://github.com/MurilloMaia/clipcraft/releases/…` links. It can be switched off in
  Settings → About. Details: [docs/user/updates.md](docs/user/updates.md).
- **A local control channel, for your account only.** While ClipCraft runs, `clipcraft-cli`
  reaches it over a Unix domain socket in the data folder (`control.sock`, mode 0600, in a
  folder only you can open) or, on Windows, a named pipe made for your account that refuses
  remote clients and whose random name is kept in the data folder. There is no network port.
  Without a paired tool's token the channel takes only the control commands: pause, resume,
  skip the next copy, status (counts, never text), show the window, clear the history keeping
  pinned items, and copy a text as a temporary item. None of them returns your history or a
  secret.
- **AI tools (MCP) are off until you turn them on, and each tool is approved by you.**
  `clipcraft-cli mcp` is an MCP server over standard input and output; it works only through
  the running ClipCraft, which decides every request. You approve each tool in Settings → AI
  tools and choose what it may do; reading the history, saving snippets, the clipboard, files
  and changes to the history each start on Never. ClipCraft makes a random 256-bit token for
  the tool and keeps only its SHA-256 hash in `settings.json`; the tool's copy is in
  `mcp-clients.json` in the data folder (mode 0600). No tool is ever given a secret's value,
  a hidden or temporary item, a picture, a copy from an app in Exclusions, or text that
  looks like a password, a key or a card number. No tool presses the paste key or types into
  another program. Changing a snippet you wrote, importing a file and deleting history items
  ask you in ClipCraft first. Every call, refused ones too, is in an activity log
  (`ai_activity.jsonl`: ids, counts and search text, never an item's text), kept 7 days.
  File tools work only inside the two folders the tool was started with. Details:
  [docs/user/privacy.md](docs/user/privacy.md) and [docs/dev/mcp.md](docs/dev/mcp.md).

Out of scope, by design:

- Anyone or anything that can already run code as your user, or read your files. Such a
  process can read the clipboard directly, read ClipCraft's data folder, and test guesses
  against the secret fingerprints (a known trade-off, described in
  [docs/user/privacy.md](docs/user/privacy.md)). It can also open the control channel and
  read a paired tool's token in `mcp-clients.json`, and so act as that tool: tokens keep AI
  tools apart from each other, not from other programs of your account.
- What an AI tool and its provider do with text you let the tool read. Marking that text as
  data lowers the chance that a model obeys instructions inside it; it does not prevent it.
- The security of the operating system's own keychain or credential store.
- Other apps reading the system clipboard while something is on it.

Things we especially want to hear about:

- Clipboard contents or secret values ending up on disk, in logs, or on the network.
- Sensitive text that should be detected and isn't, in a way that leaks it (for example into
  the history file).
- Ways to make the update check fetch or open something other than this repository's
  releases.
- Problems in the installers or the packaging scripts.
- Another account or a remote machine reaching the control channel.
- An AI tool getting more than its grants allow: a secret's value, a hidden, temporary or
  excluded item (or a sign that one exists), a file outside its two folders, a change you
  were not asked about, or a key press into another program.

## Builds

The macOS app is signed with the project's self-signed release certificate
([`packaging/macos/clipcraft-release-signing.crt`](packaging/macos/clipcraft-release-signing.crt), SHA-1
`41301FBBAB6D139C1CEDF91CE7F0417AE85ECE30`; [how to check it](docs/release/macos-signing.md#the-projects-release-identity)),
not with an Apple Developer ID ([#55](https://github.com/MurilloMaia/clipcraft/issues/55)), and an installed copy only accepts updates signed
with the same certificate. The Windows build is not code-signed ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)). Only download ClipCraft
from this repository's [Releases page](https://github.com/MurilloMaia/clipcraft/releases), or
build it from source. Each release has a `SHA256SUMS.txt`, signed with the minisign release
key (`SHA256SUMS.txt.minisig`, public key
`RWTlIqYflUhIeXJzIueNuqtzL1Odg7dBr8bUr2tOoUQVoRlCfxebAilg`), and a build-provenance attestation
for every file (also attached to the release as `clipcraft-<version>.intoto.jsonl`); [README → Verifying downloads](README.md#verifying-downloads) shows how to
check them.

The in-app updater installs a new version only when its `SHA256SUMS.txt` carries a valid
signature by one of the two public keys built into the app (the release key above and an
offline backup), for that file and that version. Someone who can upload or replace release
files but doesn't have the private key (for example with a stolen GitHub session or token)
can't get an update installed that way. The private key lives only in a GitHub Actions
environment that only runs of the release workflow on `main` can use, each approved by the owner, and the backup is kept
offline. How the keys are kept and rotated is in
[docs/user/updates.md](docs/user/updates.md#release-signing-keys).
