#!/usr/bin/env bash
# Print the names of the files a release of <version> has, one per line, sorted. The one list
# release.yml uploads and checks and publish.yml requires. The four versioned installers the
# updater can install, SHA256SUMS.txt and its signature are the contract with the in-app updater
# (apps/clipcraft/src/update.rs); the .rpm (#305) and the provenance bundle are not: no rule
# picks a .rpm. The five Install-ClipCraft-* files are byte-for-byte copies of the installers under names without the version, so the
# website can link to releases/latest/download/<name> and never needs a change for a release.
# They don't start with "clipcraft", so no copy of the app ever picks one
# (crates/clipcraft-update/src/assets.rs, NAME_PREFIX).
# Usage: scripts/release-assets.sh 0.16.0
set -euo pipefail

version="${1:?usage: release-assets.sh <version>}"
printf '%s\n' \
  "ClipCraft_${version}_universal.dmg" \
  "ClipCraft_${version}_x64-setup.exe" \
  "ClipCraft_${version}_x86_64.AppImage" \
  "clipcraft_${version}_amd64.deb" \
  "clipcraft-${version}-1.x86_64.rpm" \
  "Install-ClipCraft-macOS.dmg" \
  "Install-ClipCraft-Windows-x64.exe" \
  "Install-ClipCraft-Linux-x86_64.AppImage" \
  "Install-ClipCraft-Linux-amd64.deb" \
  "Install-ClipCraft-Linux-x86_64.rpm" \
  "SHA256SUMS.txt" \
  "SHA256SUMS.txt.minisig" \
  "clipcraft-${version}.intoto.jsonl" |
  LC_ALL=C sort
