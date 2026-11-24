#!/usr/bin/env bash
# Build ClipCraft.app and ClipCraft_<version>_<arch>.dmg in dist/.
#
# Without credentials it makes an ad-hoc signed app and dmg (fine for this computer only:
# macOS will warn on other Macs, and permissions reset on every build).
# With credentials in the environment it signs with the Developer ID, notarizes and staples.
#
# Environment (all optional):
#   UNIVERSAL=1                  build one binary for Apple Silicon and Intel (default: this Mac only)
#   APPLE_SIGNING_IDENTITY       e.g. "Developer ID Application: Name (TEAMID)"; enables signing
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
ENTITLEMENTS="packaging/macos/entitlements.plist"
VERSION="$(scripts/version.sh)"
OUT="dist"

log() { printf '\n==> %s\n' "$*"; }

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
else
  ARCH="$(uname -m | sed 's/arm64/aarch64/')"
  log "Building $APP_NAME $VERSION for $ARCH"
  cargo build --release
  TRIPLE=""
  BIN_DIR="target/release"
fi
lipo -info "$BIN_DIR/$BIN"

# ---- .app ------------------------------------------------------------------------------
log "Making $APP_NAME.app"
rm -rf "$OUT/$APP_NAME.app"
cargo packager --release ${TRIPLE:+--target "$TRIPLE"} --formats app --out-dir "$OUT"
APP="$OUT/$APP_NAME.app"
test -d "$APP"
# The packaged binary must be the one just built (and universal when asked for).
cmp -s "$BIN_DIR/$BIN" "$APP/Contents/MacOS/$BIN" || { echo "packaged binary is not $BIN_DIR/$BIN" >&2; exit 1; }

# ---- signing ---------------------------------------------------------------------------
KEYCHAIN=""
cleanup() { if [[ -n "$KEYCHAIN" ]]; then security delete-keychain "$KEYCHAIN" >/dev/null 2>&1 || true; fi; }
trap cleanup EXIT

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

SIGNED=0
if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  SIGNED=1
  log "Signing with \"$APPLE_SIGNING_IDENTITY\" (hardened runtime)"
  /usr/bin/xattr -cr "$APP"
  codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" "$APP/Contents/MacOS/$BIN"
  codesign --force --timestamp --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" "$APP"
else
  log "No APPLE_SIGNING_IDENTITY: ad-hoc signing (this Mac only)"
  codesign --force --sign - "$APP"
fi
codesign --verify --strict --verbose=2 "$APP"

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

if [[ $SIGNED == 1 ]]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG"
fi
if [[ $NOTARIZED == 1 ]]; then
  notarize "$DMG" "$DMG"
  log "Gatekeeper check"
  spctl --assess --type execute --verbose=2 "$APP"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi

log "Done"
ls -lh "$DMG"
echo "signed=$SIGNED notarized=$NOTARIZED"
