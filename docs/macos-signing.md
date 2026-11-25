# Signing and notarizing ClipCraft on macOS

Without a Developer ID signature, macOS warns that ClipCraft "cannot be checked for
malicious software" on other Macs, and an ad-hoc signed build makes it forget the
Accessibility permission and the keychain access every time the app changes (a local
identity, below, fixes that on your own Mac). Signing with a Developer ID certificate and notarizing with
Apple removes the warning, and keeps both permissions across updates (macOS ties them to
the bundle id `io.github.murillomaia.clipcraft` plus the team that signed it).

`scripts/package-macos.sh` does everything; it reads the credentials below from the
environment and skips the steps whose credentials are missing.

## The three signing modes

The script picks the first one that applies and says which in its log (`Signing mode: …`).
Its last line sums it up: `signed=1` is Developer ID, `local=1` is the local identity, and
both `0` is ad-hoc.

| Mode | When | Use it for |
| --- | --- | --- |
| **Developer ID** | `APPLE_SIGNING_IDENTITY` is set | Builds for other people. Signed, notarized (with the notary credentials), no Gatekeeper warning. This always wins. |
| **Local identity** | A code-signing identity named `LOCAL_SIGNING_IDENTITY` (default `ClipCraft Local Signing`) is in the keychain | Builds you install on your own Mac. Hardened runtime, no timestamp, not notarized. |
| **Ad-hoc** | Neither of the above (CI without secrets, or a Mac without the local identity) | A quick build on this Mac. |

### Why the local identity matters

macOS remembers the Accessibility (paste) permission and the keychain "Always allow" choice
by the app's *designated requirement*. An ad-hoc app's requirement is only its code hash
(`cdhash`), which changes on every build, so after each reinstall macOS treats ClipCraft as a
new app: the Accessibility switch still shows on, but it belongs to the old build, and pasting
stays blocked. With the local identity the requirement is
`identifier "io.github.murillomaia.clipcraft" and certificate root = H"<certificate hash>"`,
which stays the same from build to build, so both permissions survive rebuilds on that Mac.

(If the switch already shows on but pasting is blocked, remove ClipCraft from the
Accessibility list with −, then press "Ask for permission" in ClipCraft again. The app says
this too.)

The local identity is for local builds only: it is self-signed, so other Macs don't trust it
and it can't be notarized. Builds handed to other people still need a Developer ID (#55).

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

`-T /usr/bin/codesign` lets `codesign` use the key without asking each time. The certificate
does not have to be trusted (it shows as `CSSMERR_TP_NOT_TRUSTED`, and not under "valid
identities"); `codesign` signs with it anyway. Keep the private key on that Mac: don't
export or share it. To use another name, set `LOCAL_SIGNING_IDENTITY`.

After switching from ad-hoc to the local identity, macOS sees one last "new" app: remove the
old ClipCraft entry from Accessibility once and allow the new one. From then on rebuilds keep it.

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

The script signs the binary and the app with the hardened runtime and
`packaging/macos/entitlements.plist`, submits the app to the notary service, staples the
ticket, builds the `.dmg`, signs, notarizes and staples the `.dmg`, and ends with a
Gatekeeper check (`spctl`).

## In GitHub Actions

The release workflow (`.github/workflows/release.yml`) runs the same script. Add these
repository secrets (Settings → Secrets and variables → Actions):

`APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_P8` (the text of the `.p8` file).

If they are absent the workflow still builds an unsigned `.dmg`, and says so in the job log.

## Checking a build

```bash
codesign --verify --strict --verbose=2 dist/ClipCraft.app
codesign -dr - dist/ClipCraft.app   # local identity: "certificate root = H…", not a cdhash
spctl --assess --type execute --verbose=2 dist/ClipCraft.app   # "source=Notarized Developer ID"
xcrun stapler validate dist/ClipCraft_*.dmg
```
