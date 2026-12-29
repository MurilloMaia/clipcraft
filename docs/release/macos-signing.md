# Signing and notarizing ClipCraft on macOS

Without a Developer ID signature, macOS warns that ClipCraft "cannot be checked for
malicious software" on other Macs, and an ad-hoc signed build makes it forget the
Accessibility permission and the keychain access every time the app changes. Since 0.24.0,
releases are signed with the project's **Developer ID** (team `7G847XD5U2`) and notarized by
Apple (#55), so they open without that warning, and every release has the same designated
requirement, so macOS can keep both permissions from one version to the next. Releases 0.8.2
to 0.23.0 were signed with the **project's own release certificate** (self-signed, below);
the update from one of them to 0.24.0 or later asks for both permissions once more.

`scripts/package-macos.sh` does everything; it reads the credentials below from the
environment and skips the steps whose credentials are missing.

## The four signing modes

The script picks the first one that applies and says which in its log (`Signing mode: …`).
Its last line sums it up: `signed=1` is Developer ID, `project=1` is the project's release
identity, `local=1` is the local identity, and all `0` is ad-hoc. `trusted=1` means the
signing certificate is trusted for code signing on the Mac that built it;
`local=1 trusted=0` means the local identity still needs the trust step below, and the
script prints a WARNING with the commands.

| Mode | When | Use it for |
| --- | --- | --- |
| **Developer ID** | `APPLE_SIGNING_IDENTITY` is set | Builds for other people, once there is an Apple Developer account (#55). Signed, notarized (with the notary credentials), no Gatekeeper warning. This always wins. |
| **Project identity** | `MACOS_SIGNING_P12_BASE64` and `MACOS_SIGNING_P12_PASSWORD` are set | Published releases 0.8.2 to 0.23.0. Hardened runtime, no timestamp, a fixed designated requirement, not notarized. |
| **Local identity** | A code-signing identity named `LOCAL_SIGNING_IDENTITY` (default `ClipCraft Local Signing`) is in the keychain | Builds you install on your own Mac. Hardened runtime, no timestamp, not notarized. |
| **Ad-hoc** | None of the above (CI builds from main, or a Mac without the local identity) | A quick build on this Mac. Hardened runtime, not notarized. |

## The project's release identity

| | |
| --- | --- |
| Certificate | `CN=ClipCraft Release Signing (self-signed), O=ClipCraft open-source project`, RSA 3072, Code Signing only, valid until 2036-11-29 |
| SHA-1 | `41301FBBAB6D139C1CEDF91CE7F0417AE85ECE30` |
| Public certificate | [`packaging/macos/clipcraft-release-signing.crt`](../../packaging/macos/clipcraft-release-signing.crt) |
| Designated requirement | `identifier "io.github.murillomaia.clipcraft" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30"` |

Releases 0.8.2 to 0.23.0 are signed with it, so you can check that a copy of one of them is
one the project published (for 0.24.0 and later, see [Checking a build](#checking-a-build)):

```bash
codesign -d -r- /Applications/ClipCraft.app
# designated => identifier "io.github.murillomaia.clipcraft" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30"
codesign --verify --strict --verbose=2 \
  -R '=identifier "io.github.murillomaia.clipcraft" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30"' /Applications/ClipCraft.app
openssl x509 -in packaging/macos/clipcraft-release-signing.crt -noout -fingerprint -sha1
# SHA1 Fingerprint=41:30:1F:BB:AB:6D:13:9C:1C:ED:F9:1C:E7:F0:41:7A:E8:5E:CE:30
```

How releases use it:

- The private key and its `.p12` never leave the maintainer's Mac and the GitHub
  **`release` environment**, whose secrets `MACOS_SIGNING_P12_BASE64` (the `.p12`, base64 on
  one line) and `MACOS_SIGNING_P12_PASSWORD` are handed only to deployments from `main`
  (packaging.md, "One-time setup of the `release` environment").
  Only the macOS job of `.github/workflows/package.yml` enters that environment, and only when
  `release.yml` calls it for a release commit; other CI builds from main stay ad-hoc and never
  see the secrets.
- `scripts/package-macos.sh` imports the `.p12` into a temporary keychain under
  `$RUNNER_TEMP` with a random password, before building, and fails unless the identity in it
  has exactly the pinned SHA-1. It signs by that SHA-1 from that keychain only
  (`--keychain`), inner code first, each with `--options runtime` and its designated
  requirement written out (`-r "=designated => …"`), so the requirement never drifts: the
  command line (`Contents/MacOS/clipcraft-cli`, identifier
  `io.github.murillomaia.clipcraft.cli`, no entitlements), then the main binary and the app
  (identifier `io.github.murillomaia.clipcraft`, with the entitlements). It then checks
  `codesign -d -r-` prints exactly the expected requirement on each (the command line's differs
  from the app's only by its identifier) and `codesign --verify --strict -R …` passes on the
  command line and on the app, and deletes the keychain on exit (the workflow
  also removes it in a step that always runs).
- The `.dmg` itself is not signed with this certificate: other Macs don't trust it, so the
  signature would add nothing Gatekeeper accepts. The app inside carries the signature, and
  the release's `SHA256SUMS.txt` and build-provenance attestation cover the `.dmg`.
- The updater: a copy signed with this identity only installs an update whose app satisfies
  the same requirement (`codesign --verify --strict -R`), so an update can't replace it with an
  ad-hoc or differently signed app. The requirement is checked on the app only. The app's
  seal records `clipcraft-cli`'s signature (cdhash and requirement), so a re-signed or unsigned
  command line fails `--verify --strict`; a changed byte inside a still-signed one is caught only
  by `--deep`, which the updater does not run, but the checksum and minisign checks of the
  `.dmg` come first. A copy that isn't (an ad-hoc release up to 0.8, a CI or
  local build) keeps the old check, `codesign --verify --strict`, which is how it moves on to
  a release-signed version. See [updates.md](../user/updates.md).
- **Moving to a Developer ID (#55)** changes the designated requirement. From 0.23.0 on, the
  updater of a copy signed with this identity also accepts an app signed with a Developer ID
  Application certificate of the publisher's team, `7G847XD5U2`
  (`update_install::DEVELOPER_ID_REQUIREMENT`: `anchor apple generic`, the Developer ID
  markers and `certificate leaf[subject.OU] = "7G847XD5U2"`), and a Developer ID copy accepts
  only Developer ID, never this identity again. So the first Developer ID release must come
  after 0.23.0, and copies older than 0.23.0 refuse it in the app: they update by hand from the
  website. At that switch macOS asks for the Accessibility permission and the keychain access
  once more; say so in that release's notes.
- **The publisher's bundle identifier (#475).** macOS releases are to move from
  `io.github.murillomaia.clipcraft` to `br.com.zairon.clipcraft` (the App Store plan,
  [#475](https://github.com/MurilloMaia/clipcraft/issues/475)). From 0.24.0 on, the updater takes an app with
  the new identifier, but only signed with the team's Developer ID
  (`update_install::DEVELOPER_ID_REQUIREMENT_NEW`, the same requirement with the new
  identifier): never self-signed, ad-hoc, or another team's, and this holds for every copy,
  a local or CI build too (`check_identity`, and `codesign -R` against that requirement
  alone). An Info.plist with one identifier and a signature for the other is refused. So the
  release that changes the identifier must come after 0.24.0; copies older than 0.24.0 refuse
  it and update by hand.

**The certificate is not trusted on users' Macs**, and that is fine for signing: `codesign`
and the update check only compare the certificate's hash. Whether macOS's privacy system keeps
the Accessibility permission for a requirement whose certificate it doesn't trust is less
certain: with the local identity, below, it refused until the certificate was trusted. The
first update from one release-signed version to the next will tell. If pasting is refused
after such an update even though the switch is on, the [Troubleshooting](#troubleshooting)
steps apply, and trusting the published certificate for code signing (as for the local
identity) makes it stick:

```bash
security add-trusted-cert -r trustRoot -p codeSign \
  -k ~/Library/Keychains/login.keychain-db packaging/macos/clipcraft-release-signing.crt
```

(That trust is for code signing only and covers only what this key signs. Check the SHA-1
above first.)

### Making a new release identity (only if the key is lost or exposed)

A new certificate changes the designated requirement: every release-signed copy then refuses
the update, and macOS asks for the permissions again. Avoid it; if it must happen, plan a
transition release as for the Developer ID above. A new one can be made like this:

```bash
openssl req -x509 -newkey rsa:3072 -days 3650 -keyout key.pem -out codesign.crt \
  -subj "/CN=ClipCraft Release Signing (self-signed)/O=ClipCraft open-source project" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning" \
  -addext "basicConstraints=critical,CA:false"
openssl pkcs12 -export -inkey key.pem -in codesign.crt -out identity.p12   # add -legacy on OpenSSL 3
base64 -i identity.p12 | tr -d '\n'   # the MACOS_SIGNING_P12_BASE64 secret
```

Then replace `packaging/macos/clipcraft-release-signing.crt`, and the SHA-1 and requirement in
`scripts/package-macos.sh`, `.github/workflows/package.yml` and `apps/clipcraft/src/update_install.rs`
(`RELEASE_REQUIREMENT`; a test checks the three agree).

### Why the local identity matters

macOS remembers the Accessibility (paste) permission and the keychain "Always allow" choice
by the app's *designated requirement*. An ad-hoc app's requirement is only its code hash
(`cdhash`), which changes on every build, so after each reinstall macOS treats ClipCraft as a
new app: the Accessibility switch still shows on, but it belongs to the old build, and pasting
stays blocked. With the local identity the requirement is
`identifier "io.github.murillomaia.clipcraft" and certificate root = H"<certificate hash>"`,
which stays the same from build to build, so both permissions survive rebuilds on that Mac.

That only works once the certificate is **trusted for code signing**. The privacy system
(TCC) only accepts a `certificate root` requirement whose anchor is a trusted certificate;
for an untrusted self-signed one it logs `Failed to match existing code requirement … certificate
root = H"…"` and keeps refusing the permission, even though `codesign` signed fine.

(If the switch already shows on but pasting is blocked, see [Troubleshooting](#troubleshooting).)

The local identity is for local builds only: its key stays on your Mac. Published builds use
the project's release identity, above. Note that a copy signed with the local identity
installs release updates (it doesn't carry the release requirement), but macOS then asks for
the permissions again, since the signature changed.

### Making a local identity (one time per Mac)

```bash
dir=$(mktemp -d) && cd "$dir"
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout key.pem -out cert.pem -subj "/CN=ClipCraft Local Signing" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning" \
  -addext "basicConstraints=critical,CA:false"
# A throwaway password only for moving the key into the keychain.
# (If `openssl version` says OpenSSL 3 or newer, add -legacy so `security import` can read
# the file. LibreSSL, macOS's own /usr/bin/openssl, doesn't need it and rejects it.)
openssl pkcs12 -export -inkey key.pem -in cert.pem -name "ClipCraft Local Signing" \
  -out identity.p12 -passout pass:clipcraft
security import identity.p12 -k ~/Library/Keychains/login.keychain-db \
  -P clipcraft -T /usr/bin/codesign
cd - && rm -rf "$dir"
security find-identity -p codesigning   # shows "ClipCraft Local Signing", "1 identities found"
```

`-T /usr/bin/codesign` lets `codesign` use the key without asking each time.

Then **trust the certificate for code signing** (macOS asks for your login password). Without
this `codesign` still signs, but the Accessibility permission never sticks (see above):

```bash
security find-certificate -c "ClipCraft Local Signing" -p > cert.pem
security add-trusted-cert -r trustRoot -p codeSign -k ~/Library/Keychains/login.keychain-db cert.pem
rm cert.pem
security find-identity -v -p codesigning   # now "1 valid identities found"
```

The trust setting covers only code signing, and only for your login keychain. Keep the
private key on that Mac: don't export or share it. To use another name, set
`LOCAL_SIGNING_IDENTITY` (and use that name in the commands above).

## Troubleshooting

**Pasting is refused after the first switch from ad-hoc to the local identity.** The old
Accessibility entry keeps the requirement saved from an earlier (ad-hoc or untrusted) build,
and removing it with − in System Settings and adding it again does not always clear that.
This sequence fixed it:

1. Trust the certificate, as above (`security add-trusted-cert -r trustRoot -p codeSign …`),
   and rebuild. On its own this may not be enough, because of the old entry.
2. Reset ClipCraft's Accessibility entry:
   `tccutil reset Accessibility io.github.murillomaia.clipcraft`
3. Quit and reopen ClipCraft.
4. Press "Ask for permission" in ClipCraft and switch it on in the prompt that follows (not
   with the + button in System Settings).
5. Quit and reopen ClipCraft again. Pasting now works, and later rebuilds keep the permission.

**The switch shows on but pasting is blocked** (after the setup above is done). Quit and
reopen ClipCraft. If it is still refused, remove ClipCraft from the Accessibility list with
−, then press "Ask for permission" in ClipCraft again. The app says this too.

To see why macOS refused, look at its log:
`log show --last 10m --predicate 'subsystem == "com.apple.TCC"' | grep -i clipcraft`.

## What is needed (one time, from an Apple Developer account)

| Variable | What it is |
| --- | --- |
| `APPLE_SIGNING_IDENTITY` | The name of the signing certificate, `Developer ID Application: <Name> (<TEAMID>)`. |
| `APPLE_CERTIFICATE` | The Developer ID Application certificate with its private key, exported from Keychain Access as a `.p12` file and base64 encoded (`base64 -i cert.p12`). Only needed where the certificate is not already in the keychain (CI). |
| `APPLE_CERTIFICATE_PASSWORD` | The password chosen when exporting that `.p12`. |
| `APPLE_API_KEY` | Key ID of an App Store Connect API key with the Developer role, used to talk to the notary service. |
| `APPLE_API_ISSUER` | Issuer ID shown above the list of API keys in App Store Connect. |
| `APPLE_API_KEY_PATH` | Path to the `AuthKey_<KEYID>.p8` file downloaded when the key was made (in CI it is written from the `APPLE_API_KEY_P8` secret). |

Instead of the API key, notarization also accepts an Apple ID:
`APPLE_ID` (the account e-mail), `APPLE_PASSWORD` (an app-specific password made at
appleid.apple.com, not the account password) and `APPLE_TEAM_ID` (the 10-character team id).

## Locally

```bash
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)"
export APPLE_API_KEY=<key id> APPLE_API_ISSUER=<issuer id> APPLE_API_KEY_PATH=~/keys/AuthKey_<key id>.p8
UNIVERSAL=1 scripts/package-macos.sh
```

The script signs the command line (`clipcraft-cli`, hardened runtime, no entitlements), then
the binary and the app with the hardened runtime and `packaging/macos/entitlements.plist`, submits the app to the notary service, staples the
ticket, builds the `.dmg`, signs, notarizes and staples the `.dmg`, and ends with a
Gatekeeper check (`spctl`).

## In GitHub Actions

The release workflow (`.github/workflows/release.yml`, on the release commit on `main`; see
[packaging.md](packaging.md#how-a-release-works-356)) runs the same script through
`package.yml`, in the `release` environment. Since 0.24.0 it signs with the Developer ID and
notarizes, from these secrets of the `release` environment, which take precedence over the
project identity:

`APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_P8` (the text of the `.p8` file).

The project identity's `MACOS_SIGNING_P12_BASE64` and `MACOS_SIGNING_P12_PASSWORD` stay as a
fallback. A release fails if no signing identity is available, rather than shipping an ad-hoc
app, and `package.yml` checks that a Developer ID signature is the project's team.

CI builds from main (`macos.yml`, which calls `package.yml`) are always ad-hoc, and say so in
the job log.

## Checking a build

```bash
codesign --verify --strict --deep --verbose=2 dist/ClipCraft.app   # also checks clipcraft-cli inside
codesign -dr - dist/ClipCraft.app/Contents/MacOS/clipcraft-cli   # same certificate root, identifier ...clipcraft.cli
codesign -dr - dist/ClipCraft.app   # project or local identity: "certificate root = H…", not a cdhash
spctl --assess --type execute --verbose=2 dist/ClipCraft.app   # "source=Notarized Developer ID"
xcrun stapler validate dist/ClipCraft_*.dmg
```
