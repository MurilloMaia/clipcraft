#!/usr/bin/env bash
# Build ClipCraft.app and ClipCraft_<version>_<arch>.dmg in dist/.
#
# It signs in one of four ways (see docs/release/macos-signing.md), first match wins:
#   1. Developer ID: APPLE_SIGNING_IDENTITY is set. Signs, and notarizes when the notary
#      credentials are there too. Not set up yet (#55).
#   2. Project identity: MACOS_SIGNING_P12_BASE64 is set (the release workflow). Signs with the
#      project's self-signed "ClipCraft Release Signing (self-signed)" certificate, pinned below
#      by its SHA-1, with a fixed designated requirement, so every release has the same one and
#      macOS can keep Accessibility and keychain permissions across updates. Not notarized:
#      Gatekeeper still warns on first open. This is what releases use.
#   3. Local identity: a code-signing identity named LOCAL_SIGNING_IDENTITY is in the keychain.
#      Signs with it (hardened runtime, no timestamp) and skips notarization. For builds used
#      on this Mac only: Accessibility and keychain permissions survive rebuilds, but only
#      once the certificate is trusted for code signing (the script warns when it is not).
#   4. Ad-hoc: none of the above. Fine for this Mac only, and macOS forgets the
#      permissions on every build.
#
# Environment (all optional):
#   OUT_DIR                      where the .app and .dmg go (default dist)
#   UNIVERSAL=1                  build one binary for Apple Silicon and Intel (default: this Mac only)
#   APPLE_SIGNING_IDENTITY       e.g. "Developer ID Application: Name (TEAMID)"; enables signing
#   MACOS_SIGNING_P12_BASE64     base64 of the project identity's .p12 (CI only: imported into a
#                                temporary keychain that is deleted on exit); enables mode 2
#   MACOS_SIGNING_P12_PASSWORD   password of that .p12
#   LOCAL_SIGNING_IDENTITY       name of a self-signed code-signing identity for local builds
#                                (default "ClipCraft Local Signing"; used without the two above)
#   APPLE_CERTIFICATE            base64 of the Developer ID .p12 (CI: imported into a temporary keychain)
#   APPLE_CERTIFICATE_PASSWORD   password of that .p12
#   Notarization, either an App Store Connect API key:
#     APPLE_API_KEY              key id          APPLE_API_ISSUER   issuer id
#     APPLE_API_KEY_PATH         path to the AuthKey_<id>.p8 file
#   or an Apple ID:
#     APPLE_ID                   Apple ID e-mail  APPLE_PASSWORD     app-specific password
#     APPLE_TEAM_ID              10-character team id
set -euo pipefail
cd "$(dirname "$0")/.."

APP_NAME="ClipCraft"
BIN="clipcraft"
# The command line (apps/clipcraft-cli) ships inside the app, next to the main binary
# (Contents/MacOS/clipcraft-cli; apps/clipcraft/Cargo.toml lists it in `binaries`).
CLI="clipcraft-cli"
ENTITLEMENTS="packaging/macos/entitlements.plist"
VERSION="$(scripts/version.sh)"
OUT="${OUT_DIR:-dist}"

log() { printf '\n==> %s\n' "$*"; }

# The project's release signing certificate (packaging/macos/clipcraft-release-signing.crt):
# its SHA-1, and the designated requirement every release carries. apps/clipcraft/src/update_install.rs has
# the same requirement (RELEASE_REQUIREMENT): a copy signed this way only accepts an update
# that satisfies it. Change them together, never one alone.
RELEASE_CERT_SHA1="41301FBBAB6D139C1CEDF91CE7F0417AE85ECE30"
RELEASE_REQUIREMENT='identifier "io.github.murillomaia.clipcraft" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30"'
# The command line is signed with the same certificate under its own identifier (codesign would
# otherwise take the file name), so its requirement differs from the app's only by that.
CLI_IDENTIFIER="io.github.murillomaia.clipcraft.cli"
CLI_REQUIREMENT='identifier "io.github.murillomaia.clipcraft.cli" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30"'

# Temporary keychains made below, deleted however the script ends.
KEYCHAIN=""
RELEASE_KEYCHAIN=""
KC_DIR=""
KC_PASS_FILE=""
ORIGINAL_KEYCHAINS=() # the user's keychain search list before the project keychain joined it
cleanup() {
  local kc
  if [[ ${#ORIGINAL_KEYCHAINS[@]} -gt 0 ]]; then
    security list-keychains -d user -s "${ORIGINAL_KEYCHAINS[@]}" >/dev/null 2>&1 || true
  fi
  for kc in "$KEYCHAIN" "$RELEASE_KEYCHAIN"; do
    if [[ -n "$kc" ]]; then security delete-keychain "$kc" >/dev/null 2>&1 || true; fi
  done
  if [[ -n "$KC_DIR" ]]; then rm -rf "$KC_DIR"; fi
}
trap cleanup EXIT

# ---- project identity: import and check it before building ------------------------------
# Done first so a wrong or missing certificate fails the release in seconds, not after the
# build. The .p12 and its password come only from the environment and are never printed.
PROJECT=0 # 1: signed with the project identity (mode 2)
if [[ -z "${APPLE_SIGNING_IDENTITY:-}" && -n "${MACOS_SIGNING_P12_BASE64:-}" ]]; then
  : "${MACOS_SIGNING_P12_PASSWORD:?MACOS_SIGNING_P12_PASSWORD is needed with MACOS_SIGNING_P12_BASE64}"
  PROJECT=1
  log "Importing the project signing identity into a temporary keychain"
  KC_DIR="$(umask 077 && mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/clipcraft-signing.XXXXXX")"
  RELEASE_KEYCHAIN="$KC_DIR/clipcraft-release-signing.keychain-db"
  KC_PASS="$(openssl rand -hex 32)"
  security create-keychain -p "$KC_PASS" "$RELEASE_KEYCHAIN"
  security set-keychain-settings -lut 7200 "$RELEASE_KEYCHAIN"
  security unlock-keychain -p "$KC_PASS" "$RELEASE_KEYCHAIN"
  (
    umask 077
    p12="$KC_DIR/identity.p12"
    printf '%s' "$MACOS_SIGNING_P12_BASE64" | base64 --decode > "$p12"
    status=0
    security import "$p12" -k "$RELEASE_KEYCHAIN" -f pkcs12 -P "$MACOS_SIGNING_P12_PASSWORD" \
      -T /usr/bin/codesign >/dev/null || status=$?
    rm -f "$p12"
    exit "$status"
  )
  security set-key-partition-list -S apple-tool:,apple: -s -k "$KC_PASS" "$RELEASE_KEYCHAIN" >/dev/null
  # codesign only finds an identity in a keychain that is on the search list, even with
  # --keychain (the v0.8.2 release job failed with "no identity found" without this). Put the
  # temporary keychain first; cleanup() restores the original list.
  while IFS= read -r kc; do
    kc="${kc#"${kc%%[![:space:]]*}"}"; kc="${kc%\"}"; kc="${kc#\"}"
    [[ -n "$kc" ]] && ORIGINAL_KEYCHAINS+=("$kc")
  done < <(security list-keychains -d user)
  security list-keychains -d user -s "$RELEASE_KEYCHAIN" "${ORIGINAL_KEYCHAINS[@]}"
  # Kept (owner-only) to unlock the keychain again right before signing: the build can be long.
  KC_PASS_FILE="$KC_DIR/keychain-password"
  (umask 077 && printf '%s' "$KC_PASS" > "$KC_PASS_FILE")
  unset KC_PASS
  # The identity must be exactly the pinned one (self-signed, so not "valid": no -v).
  found="$(security find-identity -p codesigning "$RELEASE_KEYCHAIN" |
    awk '$1 ~ /^[0-9]+\)$/ { print toupper($2) }' | sort -u)"
  if [[ "$found" != "$RELEASE_CERT_SHA1" ]]; then
    echo "The imported signing identity is not the project's (expected SHA-1 $RELEASE_CERT_SHA1, found: ${found:-none})" >&2
    exit 1
  fi
  echo "Project identity $RELEASE_CERT_SHA1 is ready"
fi

# ---- build -----------------------------------------------------------------------------
if [[ "${UNIVERSAL:-0}" == "1" ]]; then
  ARCH="universal"
  log "Building $APP_NAME $VERSION for Apple Silicon and Intel"
  cargo build --release --target aarch64-apple-darwin
  cargo build --release --target x86_64-apple-darwin
  # cargo-packager finds the binary under target/<triple>/release, so the lipo output goes
  # under a "universal-apple-darwin" triple (--binaries-dir is overridden by --release).
  TRIPLE="universal-apple-darwin"
  BIN_DIR="target/$TRIPLE/release"
  mkdir -p "$BIN_DIR"
  lipo -create -output "$BIN_DIR/$BIN" \
    "target/aarch64-apple-darwin/release/$BIN" "target/x86_64-apple-darwin/release/$BIN"
  lipo -create -output "$BIN_DIR/$CLI" \
    "target/aarch64-apple-darwin/release/$CLI" "target/x86_64-apple-darwin/release/$CLI"
else
  ARCH="$(uname -m | sed 's/arm64/aarch64/')"
  log "Building $APP_NAME $VERSION for $ARCH"
  cargo build --release
  TRIPLE=""
  BIN_DIR="target/release"
fi
lipo -info "$BIN_DIR/$BIN"
lipo -info "$BIN_DIR/$CLI"

# ---- .app ------------------------------------------------------------------------------
log "Making $APP_NAME.app"
# cargo-packager reads paths relative to apps/clipcraft (where its settings are); an existing
# folder is made absolute first, a missing one would be taken as apps/clipcraft/$OUT.
mkdir -p "$OUT"
rm -rf "$OUT/$APP_NAME.app"
cargo packager --release ${TRIPLE:+--target "$TRIPLE"} --formats app --out-dir "$OUT"
APP="$OUT/$APP_NAME.app"
test -d "$APP"
# The packaged binary must be the one just built (and universal when asked for).
cmp -s "$BIN_DIR/$BIN" "$APP/Contents/MacOS/$BIN" || { echo "packaged binary is not $BIN_DIR/$BIN" >&2; exit 1; }
cmp -s "$BIN_DIR/$CLI" "$APP/Contents/MacOS/$CLI" || { echo "packaged $CLI is not $BIN_DIR/$CLI (is it listed in binaries in apps/clipcraft/Cargo.toml?)" >&2; exit 1; }

# ---- signing ---------------------------------------------------------------------------
if [[ -n "${APPLE_CERTIFICATE:-}" ]]; then
  : "${APPLE_CERTIFICATE_PASSWORD:?APPLE_CERTIFICATE_PASSWORD is needed with APPLE_CERTIFICATE}"
  log "Importing the signing certificate into a temporary keychain"
  KEYCHAIN="${RUNNER_TEMP:-$(mktemp -d)}/clipcraft-signing.keychain-db"
  KC_PASS="$(uuidgen)"
  security create-keychain -p "$KC_PASS" "$KEYCHAIN"
  security set-keychain-settings -lut 3600 "$KEYCHAIN"
  security unlock-keychain -p "$KC_PASS" "$KEYCHAIN"
  P12="$(dirname "$KEYCHAIN")/clipcraft-cert.p12"
  printf '%s' "$APPLE_CERTIFICATE" | base64 --decode > "$P12"
  security import "$P12" -k "$KEYCHAIN" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
  rm -f "$P12"
  security set-key-partition-list -S apple-tool:,apple: -s -k "$KC_PASS" "$KEYCHAIN" >/dev/null
  # Put it first in the search list so codesign finds the identity.
  security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
fi

# Whether the keychain has a code-signing identity with this exact name. An untrusted
# self-signed one is listed under "Matching identities" but not as valid; codesign still
# signs with it.
has_identity() {
  security find-identity -p codesigning 2>/dev/null | grep -F "\"$1\"" >/dev/null
}

# Whether that identity is also valid, i.e. its certificate is trusted for code signing.
# macOS privacy permissions (TCC: Accessibility) only accept a "certificate root" code
# requirement whose anchor is trusted, so without this they are refused or forgotten.
identity_is_trusted() {
  security find-identity -v -p codesigning 2>/dev/null | grep -F "\"$1\"" >/dev/null
}

warn_untrusted() { # <identity name>
  cat >&2 <<EOT

WARNING: the signing certificate "$1" is in the keychain but is NOT trusted for
code signing ("security find-identity -v -p codesigning" does not list it as valid).
The app is still signed with it, but macOS privacy permissions (Accessibility, needed to
paste) will not stick: macOS only accepts a trusted certificate, so it keeps refusing the
permission. Trust it once (you will be asked for your login password):

  security find-certificate -c "$1" -p > cert.pem
  security add-trusted-cert -r trustRoot -p codeSign -k ~/Library/Keychains/login.keychain-db cert.pem

Then rebuild. If pasting is still refused (an Accessibility entry saved from an earlier
build keeps its old requirement), reset it and grant it again from the app:

  tccutil reset Accessibility io.github.murillomaia.clipcraft

See "Troubleshooting" in docs/release/macos-signing.md for the full sequence.

EOT
}

LOCAL_IDENTITY="${LOCAL_SIGNING_IDENTITY:-ClipCraft Local Signing}"
SIGNED=0 # 1: Developer ID (can be notarized)
LOCAL=0  # 1: the local identity (never notarized)
TRUSTED=0 # 1: the signing certificate is trusted for code signing (always so for Developer ID)
if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  SIGNED=1
  TRUSTED=1
  log "Signing mode: Developer ID \"$APPLE_SIGNING_IDENTITY\" (hardened runtime)"
  /usr/bin/xattr -cr "$APP"
  # Inner code first: the command line, then the main binary, then the bundle that seals them.
  codesign --force --timestamp --options runtime -i "$CLI_IDENTIFIER" \
    --sign "$APPLE_SIGNING_IDENTITY" "$APP/Contents/MacOS/$CLI"
  codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" "$APP/Contents/MacOS/$BIN"
  codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" "$APP"
elif [[ $PROJECT == 1 ]]; then
  log "Signing mode: project identity $RELEASE_CERT_SHA1 (hardened runtime, self-signed, not notarized)"
  /usr/bin/xattr -cr "$APP"
  security unlock-keychain -p "$(cat "$KC_PASS_FILE")" "$RELEASE_KEYCHAIN"
  # By SHA-1 from the temporary keychain only, with the designated requirement written out so
  # it never depends on what codesign would derive.
  # Inner code first: the command line (its own identifier), the main binary, then the bundle.
  codesign --force --timestamp=none --options runtime -i "$CLI_IDENTIFIER" \
    --keychain "$RELEASE_KEYCHAIN" --sign "$RELEASE_CERT_SHA1" \
    -r "=designated => $CLI_REQUIREMENT" "$APP/Contents/MacOS/$CLI"
  for target in "$APP/Contents/MacOS/$BIN" "$APP"; do
    codesign --force --timestamp=none --options runtime --entitlements "$ENTITLEMENTS" \
      --keychain "$RELEASE_KEYCHAIN" --sign "$RELEASE_CERT_SHA1" \
      -r "=designated => $RELEASE_REQUIREMENT" "$target"
  done
  for target in "$APP/Contents/MacOS/$CLI" "$APP/Contents/MacOS/$BIN" "$APP"; do
    want="$RELEASE_REQUIREMENT"
    if [[ "$target" == */"$CLI" ]]; then want="$CLI_REQUIREMENT"; fi
    dr="$(codesign -d -r- "$target" 2>/dev/null)"
    if [[ "$dr" != "designated => $want" ]]; then
      printf 'Unexpected designated requirement on %s:\n  %s\nexpected:\n  designated => %s\n' \
        "$target" "$dr" "$want" >&2
      exit 1
    fi
  done
  codesign --verify --strict --verbose=2 -R "=$CLI_REQUIREMENT" "$APP/Contents/MacOS/$CLI"
  codesign --verify --strict --verbose=2 -R "=$RELEASE_REQUIREMENT" "$APP"
  echo "Designated requirement: $RELEASE_REQUIREMENT"
elif has_identity "$LOCAL_IDENTITY"; then
  LOCAL=1
  log "Signing mode: local identity \"$LOCAL_IDENTITY\" (hardened runtime, this Mac only, not notarized)"
  if identity_is_trusted "$LOCAL_IDENTITY"; then
    TRUSTED=1
  else
    warn_untrusted "$LOCAL_IDENTITY"
  fi
  echo "Hint: switching from ad-hoc builds? If pasting is refused, run" \
    "\"tccutil reset Accessibility io.github.murillomaia.clipcraft\" and grant it again from the app" \
    "(see docs/release/macos-signing.md, Troubleshooting)."
  /usr/bin/xattr -cr "$APP"
  codesign --force --timestamp=none --options runtime -i "$CLI_IDENTIFIER" \
    --sign "$LOCAL_IDENTITY" "$APP/Contents/MacOS/$CLI"
  codesign --force --timestamp=none --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$LOCAL_IDENTITY" "$APP/Contents/MacOS/$BIN"
  codesign --force --timestamp=none --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$LOCAL_IDENTITY" "$APP"
else
  log "Signing mode: ad-hoc (no APPLE_SIGNING_IDENTITY, no project identity and no \"$LOCAL_IDENTITY\" identity; hardened runtime, this Mac only, permissions reset on every build)"
  # Hardened runtime here too (CI builds from main use this branch): without it another
  # program of the same user could load its own code into ClipCraft (DYLD_INSERT_LIBRARIES)
  # and use ClipCraft's Accessibility and keychain permissions.
  codesign --force --options runtime -i "$CLI_IDENTIFIER" --sign - "$APP/Contents/MacOS/$CLI"
  codesign --force --options runtime --entitlements "$ENTITLEMENTS" \
    --sign - "$APP/Contents/MacOS/$BIN"
  codesign --force --options runtime --entitlements "$ENTITLEMENTS" --sign - "$APP"
fi
# --deep also checks the command line inside; the app's own seal covers it too.
codesign --verify --strict --deep --verbose=2 "$APP"
codesign --verify --strict --verbose=2 "$APP/Contents/MacOS/$CLI"

# ---- notarization ----------------------------------------------------------------------
notary_args=()
if [[ -n "${APPLE_API_KEY:-}" && -n "${APPLE_API_ISSUER:-}" && -n "${APPLE_API_KEY_PATH:-}" ]]; then
  notary_args=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER")
elif [[ -n "${APPLE_ID:-}" && -n "${APPLE_PASSWORD:-}" && -n "${APPLE_TEAM_ID:-}" ]]; then
  notary_args=(--apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID")
fi

notarize() { # <file to submit> <file to staple>
  log "Notarizing $(basename "$2") (this can take a few minutes)"
  xcrun notarytool submit "$1" "${notary_args[@]}" --wait --timeout 30m --output-format json | tee "$OUT/notary.json"
  if ! python3 -c 'import json,sys; sys.exit(json.load(open(sys.argv[1]))["status"] != "Accepted")' "$OUT/notary.json"; then
    id="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$OUT/notary.json")"
    xcrun notarytool log "$id" "${notary_args[@]}" || true
    echo "Notarization was not accepted" >&2
    exit 1
  fi
  xcrun stapler staple "$2"
  rm -f "$OUT/notary.json"
}

NOTARIZED=0
if [[ $SIGNED == 1 && ${#notary_args[@]} -gt 0 ]]; then
  NOTARIZED=1
  ZIP="$OUT/$APP_NAME-notarize.zip"
  ditto -c -k --keepParent "$APP" "$ZIP"
  notarize "$ZIP" "$APP"
  rm -f "$ZIP"
elif [[ $SIGNED == 1 ]]; then
  log "No notarization credentials: skipping notarization (other Macs will warn)"
fi

# ---- .dmg ------------------------------------------------------------------------------
DMG="$OUT/${APP_NAME}_${VERSION}_${ARCH}.dmg"
log "Making $(basename "$DMG")"
STAGE="$(mktemp -d)"
ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG"
rm -rf "$STAGE"

# The project identity does not sign the .dmg: its certificate is not trusted on other Macs,
# so a signature there adds nothing Gatekeeper accepts. The release's SHA256SUMS.txt and its
# build-provenance attestation cover the .dmg; the app inside carries the signature.
if [[ $SIGNED == 1 ]]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG"
elif [[ $LOCAL == 1 ]]; then
  codesign --force --timestamp=none --sign "$LOCAL_IDENTITY" "$DMG"
fi
if [[ $NOTARIZED == 1 ]]; then
  notarize "$DMG" "$DMG"
  log "Gatekeeper check"
  spctl --assess --type execute --verbose=2 "$APP"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi

log "Done"
ls -lh "$DMG"
if [[ $LOCAL == 1 && $TRUSTED == 0 ]]; then
  echo "WARNING: \"$LOCAL_IDENTITY\" is not trusted for code signing, so Accessibility will not stick (see above)." >&2
fi
# signed: Developer ID; project: the project identity; local: the local identity; all 0 means
# ad-hoc. trusted: the signing certificate is trusted for code signing on this Mac.
echo "signed=$SIGNED notarized=$NOTARIZED project=$PROJECT local=$LOCAL trusted=$TRUSTED"
