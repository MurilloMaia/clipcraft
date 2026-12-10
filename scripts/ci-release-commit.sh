#!/usr/bin/env bash
# Print `true` if <commit> (default HEAD) is a release commit, `false` otherwise: its first
# parent has another `version` in the root Cargo.toml ([workspace.package], read as
# scripts/version.sh reads it). release.yml builds, signs and drafts a release only for such a
# commit on main (#356), and ci.yml and macos.yml then skip their own unsigned installers for
# it. Anything unclear (a commit without a parent, a Cargo.toml or version that cannot be read)
# is `false`: no secret is used and the usual installers are built. A squash merge or a merge
# commit is judged by what it changed in main.
# Usage: scripts/ci-release-commit.sh [<commit> [<repository folder>]]
set -euo pipefail

commit="${1:-HEAD}"
repo="${2:-$(dirname "$0")/..}"

version_at() { # <revision>: the workspace version in that revision's Cargo.toml, or nothing
  git -C "$repo" show "$1:Cargo.toml" 2> /dev/null |
    awk '/^\[workspace.package\]/{p=1; next} /^\[/{p=0} p && /^version *=/{gsub(/.*= *"|".*/, ""); print; exit}'
}

new="$(version_at "$commit")" || new=""
old="$(version_at "$commit^1")" || old=""
if [ -n "$new" ] && [ -n "$old" ] && [ "$new" != "$old" ]; then
  echo true
else
  echo false
fi
