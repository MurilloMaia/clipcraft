#!/usr/bin/env bash
# Build the Mac App Store edition of ClipCraft: a sandboxed, universal ClipCraft.app and the
# signed .pkg to upload to App Store Connect, in dist/appstore/. Run it on the Mac that holds
# the signing certificates (docs/dev/app-store.md).
#
# Usage:
#   scripts/package-appstore.sh --app-identity NAME --installer-identity NAME --profile FILE
#   scripts/package-appstore.sh --unsigned
#
#   --app-identity NAME        the "Apple Distribution: … (TEAMID)" identity in the keychain
#   --installer-identity NAME  the "3rd Party Mac Developer Installer: … (TEAMID)" identity
#                              (the "Mac Installer Distribution" certificate)
#   --profile FILE             the Mac App Store provisioning profile of br.com.zairon.clipcraft
#   --version X.Y.Z            the version the App Store shows (default: the one in Cargo.toml);
#                              it must be the version on the App Store Connect page
#   --build N                  the build number; each upload of a version needs a higher one
#                              (default: the UTC date and time)
#   --copy-only                build without automatic paste (the answer to a rejection)
#   --unsigned                 only check the build: an ad-hoc signed .app for this Mac, no
#                              profile and no .pkg (nothing to upload)
set -euo pipefail

die() { echo "package-appstore: $*" >&2; exit 1; }
log() { printf '\n==> %s\n' "$*"; }

APP_IDENTITY=""
INSTALLER_IDENTITY=""
PROFILE=""
VERSION=""
BUILD=""
FEATURES="app-store-paste"
UNSIGNED=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --app-identity) APP_IDENTITY="${2:?--app-identity needs a name}"; shift 2 ;;
    --installer-identity) INSTALLER_IDENTITY="${2:?--installer-identity needs a name}"; shift 2 ;;
    --profile) PROFILE="${2:?--profile needs a file}"; shift 2 ;;
    --version) VERSION="${2:?--version needs a number}"; shift 2 ;;
    --build) BUILD="${2:?--build needs a number}"; shift 2 ;;
    --copy-only) FEATURES="app-store"; shift ;;
    --unsigned) UNSIGNED=1; shift ;;
    -h|--help) sed -n '2,/^set /{/^#/s/^# \{0,1\}//p;}' "$0"; exit 0 ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
done

if [[ $UNSIGNED == 0 ]]; then
  [[ -n "$APP_IDENTITY" && -n "$INSTALLER_IDENTITY" && -n "$PROFILE" ]] ||
    die "--app-identity, --installer-identity and --profile are needed (or --unsigned)"
  [[ -f "$PROFILE" ]] || die "no provisioning profile at $PROFILE"
  PROFILE="$(cd "$(dirname "$PROFILE")" && pwd)/$(basename "$PROFILE")"
fi
[[ "$(uname -s)" == Darwin ]] || die "this runs on macOS"

cd "$(dirname "$0")/.."
VERSION="${VERSION:-$(scripts/version.sh)}"
BUILD="${BUILD:-$(date -u +%Y%m%d.%H%M)}"
OUT="dist/appstore"
APP="$OUT/ClipCraft.app"
PKG="$OUT/ClipCraft_${VERSION}_${BUILD}.pkg"
# Its own target folder, so it never replaces the website copy's build.
TARGET="target/appstore"

log "Building ClipCraft $VERSION ($BUILD) for Apple Silicon and Intel, features: $FEATURES"
for triple in aarch64-apple-darwin x86_64-apple-darwin; do
  MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --release --locked -p clipcraft \
    --features "$FEATURES" --target "$triple" --target-dir "$TARGET"
done

log "Making ClipCraft.app"
rm -rf "$APP" "$PKG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# No clipcraft-cli: the store edition serves no control channel.
lipo -create -output "$APP/Contents/MacOS/clipcraft" \
  "$TARGET/aarch64-apple-darwin/release/clipcraft" "$TARGET/x86_64-apple-darwin/release/clipcraft"
cp assets/icons/clipcraft.icns "$APP/Contents/Resources/clipcraft.icns"
cp packaging/macos/appstore/Info.plist "$APP/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$VERSION" "$APP/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$BUILD" "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
lipo -info "$APP/Contents/MacOS/clipcraft"

ENTITLEMENTS="packaging/macos/appstore/entitlements.plist"
if [[ $UNSIGNED == 1 ]]; then
  # The two identifiers are only allowed with a provisioning profile: macOS would kill an
  # ad-hoc signed app that claims them.
  WORK="$(mktemp -d)"
  trap 'rm -rf "$WORK"' EXIT
  cp "$ENTITLEMENTS" "$WORK/entitlements.plist"
  ENTITLEMENTS="$WORK/entitlements.plist"
  /usr/libexec/PlistBuddy -c "Delete :com.apple.application-identifier" \
    -c "Delete :com.apple.developer.team-identifier" "$ENTITLEMENTS"
  APP_IDENTITY="-"
else
  cp "$PROFILE" "$APP/Contents/embedded.provisionprofile"
fi

log "Signing"
# A downloaded profile carries the quarantine attribute, which App Store Connect refuses.
/usr/bin/xattr -cr "$APP"
codesign --force --sign "$APP_IDENTITY" --entitlements "$ENTITLEMENTS" "$APP"
codesign --verify --strict --verbose=2 "$APP"
codesign -d --entitlements - "$APP"

if [[ $UNSIGNED == 1 ]]; then
  log "Done (not signed for upload): $APP"
  exit 0
fi

log "Making $(basename "$PKG")"
productbuild --component "$APP" /Applications --sign "$INSTALLER_IDENTITY" "$PKG"
pkgutil --check-signature "$PKG"

log "Done: $PKG"
echo "Upload it with the Transporter app (Mac App Store), or:"
echo "  xcrun altool --upload-app -t macos -f \"$PKG\" --apiKey <key id> --apiIssuer <issuer id>"
