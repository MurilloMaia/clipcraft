#!/usr/bin/env bash
# Print the app version. Cargo.toml's [workspace.package] version is the only place it is written;
# the app (env!("CARGO_PKG_VERSION")), the installers and the release read it from there.
set -euo pipefail
cd "$(dirname "$0")/.."
awk '/^\[workspace.package\]/{p=1; next} /^\[/{p=0} p && /^version *=/{gsub(/.*= *"|".*/, ""); print; exit}' Cargo.toml
