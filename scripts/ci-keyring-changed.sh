#!/usr/bin/env bash
# Does a change reach what the keyring compatibility check tests? keyring-compat.yml asks, so
# a pull request that only moves other crates in Cargo.lock does not start three runners
# (#347). Prints `true` or `false`.
#
# Usage: ci-keyring-changed.sh <base Cargo.lock> <head Cargo.lock>, changed paths (one per
# line) on stdin.
#
# `true` when a changed path is the vault (apps/clipcraft/src/secrets.rs), the helper
# (apps/clipcraft/keyring-compat/), the workflow or this script; when Cargo.lock changed and
# the locked keyring crates (every package with `keyring` in its name: the ones the helper's
# sync-lock.sh takes from the app's Cargo.lock) differ between the two files; and, as the safe
# answer, on an empty list or when either lockfile cannot be read or names no keyring crate.
set -uo pipefail

base_lock="${1:-}"
head_lock="${2:-}"

# keyring_packages <lockfile>: "name version checksum" of each such package.
keyring_packages() {
  [ -r "$1" ] || return 1
  awk '
    /^\[\[package\]\]/ { flush(); name = ""; version = ""; sum = ""; next }
    /^name = "/ { name = $3 }
    /^version = "/ { version = $3 }
    /^checksum = "/ { sum = $3 }
    function flush() { if (name ~ /keyring/) print name, version, sum }
    END { flush() }
  ' "$1"
}

lock=false
any=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  any=true
  case "$path" in
    apps/clipcraft/src/secrets.rs | apps/clipcraft/keyring-compat/* | \
      .github/workflows/keyring-compat.yml | scripts/ci-keyring-changed.sh)
      echo "ci-keyring-changed: $path changed" >&2
      echo true
      exit 0
      ;;
    Cargo.lock) lock=true ;;
  esac
done
if [ "$any" != true ]; then
  echo true
  exit 0
fi
if [ "$lock" = true ]; then
  before="$(keyring_packages "$base_lock")" && after="$(keyring_packages "$head_lock")" &&
    [ -n "$before" ] && [ -n "$after" ] && [ "$before" = "$after" ] || {
    echo "ci-keyring-changed: the keyring crates in Cargo.lock changed (or could not be compared)" >&2
    echo true
    exit 0
  }
fi
echo false
