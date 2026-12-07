#!/usr/bin/env bash
# Pin this helper's keyring 4 crates to the exact versions in ClipCraft's own Cargo.lock, so
# the compatibility check (#85) always tests what the app ships, also on Renovate's PRs.
# keyring 3.6.3 stays as it is (Cargo.toml asks for exactly that).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
app_lock="$here/../../../Cargo.lock"
lock="$here/Cargo.lock"

# versions <lockfile> <crate>: every locked version of that crate, one per line.
versions() {
  awk -v n="$2" '$0 == "name = \"" n "\"" { getline; gsub(/^version = "|"$/, ""); print }' "$1"
}

for crate in keyring keyring-core apple-native-keyring-store windows-native-keyring-store zbus-secret-service-keyring-store; do
  want=$(versions "$app_lock" "$crate")
  if [[ -z "$want" ]]; then echo "::error::$crate is not in ClipCraft's Cargo.lock"; exit 1; fi
  if [[ $(wc -l <<< "$want") -ne 1 ]]; then echo "::error::several $crate versions in ClipCraft's Cargo.lock"; exit 1; fi
  # The helper's copy that keyring 4 uses (for keyring itself: the one that isn't 3.x).
  have=$(versions "$lock" "$crate" | grep -v '^3\.' || true)
  if [[ -z "$have" ]]; then echo "::error::$crate is not in the helper's Cargo.lock"; exit 1; fi
  if [[ "$have" == "$want" ]]; then
    echo "$crate $want: same as ClipCraft"
  else
    echo "$crate: $have -> $want (as in ClipCraft's Cargo.lock)"
    cargo update --manifest-path "$here/Cargo.toml" -p "$crate@$have" --precise "$want"
  fi
done
