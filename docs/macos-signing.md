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
both `0` is ad-hoc. `trusted=1` means the signing certificate is trusted for code signing;
`local=1 trusted=0` means the local identity still needs the trust step below, and the
script prints a WARNING with the commands.

| Mode | When | Use it for |
| --- | --- | --- |
| **Developer ID** | `APPLE_SIGNING_IDENTITY` is set | Builds for other people. Signed, notarized (with the notary credentials), no Gatekeeper warning. This always wins. |
| **Local identity** | A code-signing identity named `LOCAL_SIGNING_IDENTITY` (default `ClipCraft Local Signing`) is in the keychain | Builds you install on your own Mac. Hardened runtime, no timestamp, not notarized. |
| **Ad-hoc** | Neither of the above (CI without secrets, or a Mac without the local identity) | A quick build on this Mac. Hardened runtime, not notarized. |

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
