#!/usr/bin/env bash
# Build clipcraft-<version>-1.x86_64.rpm from the .deb cargo-packager made (#305).
#
#   scripts/package-rpm.sh <clipcraft_<version>_amd64.deb> [out-dir]
#
# The .rpm holds the .deb's files unchanged (the programs, the desktop entry and the icons) plus
# the two licence files, so the two packages cannot drift apart. The package's settings are in
# packaging/rpm/clipcraft.spec. Needs rpmbuild (Ubuntu and Debian: the `rpm` package) and
# dpkg-deb. out-dir defaults to dist. Nothing is downloaded.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 <clipcraft_<version>_amd64.deb> [out-dir]" >&2
  exit 2
fi
deb="$(cd "$(dirname -- "$1")" && pwd)/$(basename -- "$1")"
out="${2:-dist}"
repo="$(cd "$(dirname -- "$0")/.." && pwd)"

for tool in rpmbuild dpkg-deb; do
  command -v "$tool" > /dev/null || { echo "error: $tool is not installed" >&2; exit 1; }
done

version="$(dpkg-deb --field "$deb" Version)"
arch="$(dpkg-deb --field "$deb" Architecture)"
if [[ "$arch" != amd64 ]]; then
  echo "error: $deb is for $arch; the .rpm is built for amd64 (x86_64) only" >&2
  exit 1
fi
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "error: version '$version' is not X.Y.Z or X.Y.Z-<pre-release>" >&2
  exit 1
fi
# rpm allows no `-` in a version. A `~` sorts before the release, as `-` does for SemVer:
# 0.25.0-rc.1 becomes 0.25.0~rc.1, older than 0.25.0.
rpm_version="${version//-/\~}"
# rpm's changelog date, in English whatever the locale; SOURCE_DATE_EPOCH fixes it if set.
date_args=(-u)
[[ -n "${SOURCE_DATE_EPOCH:-}" ]] && date_args+=(-d "@$SOURCE_DATE_EPOCH")
changelog_date="$(LC_ALL=C date "${date_args[@]}" '+%a %b %d %Y')"

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/root"
dpkg-deb --extract "$deb" "$work/root"
for f in usr/bin/clipcraft usr/bin/clipcraft-cli usr/share/applications/clipcraft.desktop; do
  [[ -f "$work/root/$f" ]] || { echo "error: the .deb has no /$f" >&2; exit 1; }
done

rpmbuild -bb \
  --define "_topdir $work/rpmbuild" \
  --define "cc_version $rpm_version" \
  --define "cc_root $work/root" \
  --define "cc_licenses $repo" \
  --define "cc_date $changelog_date" \
  "$repo/packaging/rpm/clipcraft.spec"

mkdir -p "$out"
rpm="$(find "$work/rpmbuild/RPMS" -type f -name '*.rpm')"
cp -- "$rpm" "$out/"
echo "$out/$(basename -- "$rpm")"
