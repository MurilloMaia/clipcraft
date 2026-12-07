#!/usr/bin/env bash
# Read changed paths (one per line) on stdin; print `true` if any of them can change what CI
# builds or tests, `false` if every one is documentation. ci.yml's `changes` job uses it so
# docs-only pull requests and pushes skip the build but still report every required check.
# An empty list prints `true`: when in doubt, run everything.
set -euo pipefail

# Documentation, by path. Files a test reads are code, even under docs/:
# docs/testing.md (apps/clipcraft/src/hooks.rs) and docs/wireframes/tools/ (tokens.py, apps/clipcraft/src/theme.rs).
# CHANGELOG.md is read only by the release workflow, never by CI, so it counts as docs.
# site/ is the project website: pages.yml builds and checks it; no Rust code or test reads it.
is_docs() {
  case "$1" in
    docs/testing.md | docs/wireframes/tools/*) return 1 ;;
    *.md | docs/* | design/* | site/* | .github/ISSUE_TEMPLATE/*) return 0 ;;
    LICENSE-* | CITATION.cff | .gitleaksignore | .editorconfig) return 0 ;;
    *) return 1 ;;
  esac
}

any=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  any=true
  if ! is_docs "$path"; then
    echo true
    exit 0
  fi
done
if [ "$any" = true ]; then echo false; else echo true; fi
