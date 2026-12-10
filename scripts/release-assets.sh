#!/usr/bin/env bash
# Print the names of the files a release of <version> has, one per line, sorted. The one list
# release.yml uploads and checks and publish.yml requires; all but the last are the contract with
# the in-app updater (apps/clipcraft/src/update.rs); the provenance bundle is not.
# Usage: scripts/release-assets.sh 0.16.0
set -euo pipefail

version="${1:?usage: release-assets.sh <version>}"
printf '%s\n' \
  "ClipCraft_${version}_universal.dmg" \
  "ClipCraft_${version}_x64-setup.exe" \
  "ClipCraft_${version}_x86_64.AppImage" \
  "clipcraft_${version}_amd64.deb" \
  "SHA256SUMS.txt" \
  "SHA256SUMS.txt.minisig" \
  "clipcraft-${version}.intoto.jsonl" |
  LC_ALL=C sort
