# Signing and notarizing ClipCraft on macOS

Without a Developer ID signature, macOS warns that ClipCraft "cannot be checked for
malicious software", and it forgets the Accessibility permission and the keychain access
every time the app changes. Signing with a Developer ID certificate and notarizing with
Apple removes the warning, and keeps both permissions across updates (macOS ties them to
the bundle id `io.github.murillomaia.clipcraft` plus the team that signed it).

`scripts/package-macos.sh` does everything; it reads the credentials below from the
environment and skips the steps whose credentials are missing.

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
spctl --assess --type execute --verbose=2 dist/ClipCraft.app   # "source=Notarized Developer ID"
xcrun stapler validate dist/ClipCraft_*.dmg
```
