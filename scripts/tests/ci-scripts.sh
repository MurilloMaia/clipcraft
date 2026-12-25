#!/usr/bin/env bash
# Tests for the scripts the workflows decide with (#347): scripts/ci-tree-tested.sh,
# scripts/ci-fuzz-targets.sh, scripts/ci-keyring-changed.sh, scripts/ci-code-changed.sh,
# scripts/ci-release-commit.sh and scripts/release-assets.sh.
# Run from anywhere: `scripts/tests/ci-scripts.sh`. Needs jq, and cargo for the fuzz part
# (ci.yml's "CI scripts" job runs it). Nothing is downloaded and nothing outside a temporary
# folder is written.
set -euo pipefail
cd "$(dirname "$0")/../.."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failed=0
check() { # <what> <expected> <actual>
  if [ "$2" = "$3" ]; then
    echo "ok   $1"
  else
    echo "FAIL $1: expected '$2', got '$3'"
    failed=1
  fi
}

# --- ci-tree-tested.sh -------------------------------------------------------------------
sha=1111111111111111111111111111111111111111
parent=2222222222222222222222222222222222222222
head=3333333333333333333333333333333333333333
tree=4444444444444444444444444444444444444444
other=5555555555555555555555555555555555555555
required=("Formatting (rustfmt)" "Build and test (windows-latest)" "Build and test (ubuntu-26.04)")

# A squash of an up-to-date pull request whose head passed: the one case that answers `true`.
good() { # <folder>
  mkdir -p "$1"
  jq -n --arg sha "$sha" --arg head "$head" \
    '[{number: 7, merged_at: "2026-12-08T10:00:00Z", merge_commit_sha: $sha, base: {ref: "main"}, head: {sha: $head}}]' > "$1/pulls.json"
  jq -n --arg tree "$tree" --arg parent "$parent" '{tree: {sha: $tree}, parents: [{sha: $parent}]}' > "$1/commit.json"
  jq -n --arg tree "$tree" '{tree: {sha: $tree}}' > "$1/head-commit.json"
  jq -n '{status: "ahead", ahead_by: 3, behind_by: 0}' > "$1/compare.json"
  jq -n '[
    {id: 10, name: "Formatting (rustfmt)", status: "completed", conclusion: "success", app: {slug: "github-actions"}},
    {id: 11, name: "Build and test (windows-latest)", status: "completed", conclusion: "success", app: {slug: "github-actions"}},
    {id: 12, name: "Build and test (ubuntu-26.04)", status: "completed", conclusion: "success", app: {slug: "github-actions"}},
    {id: 13, name: "Fuzz (color)", status: "completed", conclusion: "failure", app: {slug: "github-actions"}},
    {id: 14, name: "Tested tree is the head'"'"'s (main)", status: "completed", conclusion: "success", app: {slug: "github-actions"}}
  ]' > "$1/check-runs.json"
}
# tested <case> <expected> [check names...]: the case's folder is $work/<case>.
tested() {
  local name="$1" want="$2"
  shift 2
  [ $# -gt 0 ] || set -- "${required[@]}"
  check "tree-tested: $name" "$want" "$(scripts/ci-tree-tested.sh --fixtures "$work/$name" "$sha" "$@" 2> /dev/null)"
}
# change <case> <file> <jq filter>: a copy of the good case with one answer changed.
change() {
  good "$work/$1"
  jq "$3" "$work/$1/$2" > "$work/$1/$2.new" && mv "$work/$1/$2.new" "$work/$1/$2"
}

good "$work/good"
tested good true
change extra-failed check-runs.json .
tested extra-failed false "${required[@]}" "Fuzz (color)" # a name that failed, when asked for
change no-pr pulls.json '[]'
tested no-pr false
change not-merged pulls.json '.[0].merged_at = null'
tested not-merged false
change other-merge-commit pulls.json ".[0].merge_commit_sha = \"$other\""
tested other-merge-commit false # the commit is only part of that pull request, not its squash
change other-base pulls.json '.[0].base.ref = "release/0.13.1"'
tested other-base false
change two-prs pulls.json '. + .'
tested two-prs false
change tree-differs head-commit.json ".tree.sha = \"$other\""
tested tree-differs false
change merge-commit commit.json '.parents += .parents'
tested merge-commit false
change root-commit commit.json '.parents = []'
tested root-commit false
change behind compare.json '.status = "diverged" | .behind_by = 2'
tested behind false
change failed check-runs.json '.[1].conclusion = "failure"'
tested failed false
change running check-runs.json '.[2].status = "in_progress" | .[2].conclusion = null'
tested running false
change skipped check-runs.json '.[0].conclusion = "skipped"'
tested skipped false
change missing check-runs.json 'del(.[2])'
tested missing false
change other-app check-runs.json '.[0].app.slug = "someone-else"'
tested other-app false
# The marker that the run tested the head's own tree, merged into main (ci.yml's `head-tree`).
change no-marker check-runs.json 'del(.[4])'
tested no-marker false
change marker-skipped check-runs.json '.[4].conclusion = "skipped"'
tested marker-skipped false # the newest run was behind main, or had another base
change marker-older check-runs.json '. + [{id: 40, name: .[4].name, status: "completed", conclusion: "skipped", app: {slug: "github-actions"}}]'
tested marker-older false
check "tree-tested: the marker's name is the job's in ci.yml" true \
  "$(grep -qxF "    name: Tested tree is the head's (main)" .github/workflows/ci.yml && echo true)"
# The newest run of a name decides: a rerun that passed after a failure, and the reverse.
change rerun-passed check-runs.json '. + [{id: 5, name: "Formatting (rustfmt)", status: "completed", conclusion: "failure", app: {slug: "github-actions"}}]'
tested rerun-passed true
change rerun-failed check-runs.json '. + [{id: 50, name: "Formatting (rustfmt)", status: "completed", conclusion: "cancelled", app: {slug: "github-actions"}}]'
tested rerun-failed false
# Anything missing or broken is `false`.
for file in pulls.json commit.json head-commit.json compare.json check-runs.json; do
  good "$work/no-$file"
  rm "$work/no-$file/$file"
  tested "no-$file" false
  good "$work/bad-$file"
  echo 'not json' > "$work/bad-$file/$file"
  tested "bad-$file" false
done
check "tree-tested: no folder" false "$(scripts/ci-tree-tested.sh --fixtures "$work/nowhere" "$sha" x 2> /dev/null)"
check "tree-tested: short SHA" false "$(scripts/ci-tree-tested.sh --fixtures "$work/good" 1111111 x 2> /dev/null)"
check "tree-tested: no check names" false "$(scripts/ci-tree-tested.sh --fixtures "$work/good" "$sha" 2> /dev/null)"
check "tree-tested: other base branch" false "$(BASE_REF=release scripts/ci-tree-tested.sh --fixtures "$work/good" "$sha" "${required[@]}" 2> /dev/null)"

# --- ci-keyring-changed.sh ---------------------------------------------------------------
cat > "$work/base.lock" << 'LOCK'
[[package]]
name = "keyring"
version = "4.2.0"
checksum = "aa"

[[package]]
name = "keyring-core"
version = "1.0.0"
checksum = "bb"

[[package]]
name = "serde"
version = "1.0.0"
checksum = "cc"
LOCK
sed 's/^version = "1.0.0"$/version = "1.0.1"/' "$work/base.lock" > "$work/both.lock"         # keyring-core and serde move
awk '/name = "serde"/ { s = 1 } s && /^version/ { sub(/1.0.0/, "1.0.9"); s = 0 } { print }' \
  "$work/base.lock" > "$work/serde.lock"                                                      # only serde moves
grep -v keyring "$work/base.lock" > "$work/none.lock"
keyring() { # <expected> <base> <head> <path>...
  local want="$1" base="$2" head="$3"
  shift 3
  check "keyring-changed: $* ($(basename "$head"))" "$want" \
    "$(printf '%s\n' "$@" | scripts/ci-keyring-changed.sh "$base" "$head" 2> /dev/null)"
}
keyring false "$work/base.lock" "$work/serde.lock" Cargo.lock
keyring true "$work/base.lock" "$work/both.lock" Cargo.lock
keyring true "$work/base.lock" "$work/missing.lock" Cargo.lock
keyring true "$work/base.lock" "$work/none.lock" Cargo.lock
keyring false "$work/base.lock" "$work/both.lock" apps/clipcraft/src/app.rs Cargo.toml
keyring true "$work/base.lock" "$work/base.lock" apps/clipcraft/src/app.rs apps/clipcraft/src/secrets.rs
keyring true "$work/base.lock" "$work/base.lock" apps/clipcraft/keyring-compat/run.sh
keyring true "$work/base.lock" "$work/base.lock" .github/workflows/keyring-compat.yml
check "keyring-changed: empty list" true "$(printf '' | scripts/ci-keyring-changed.sh "$work/base.lock" "$work/base.lock")"

# --- ci-code-changed.sh ------------------------------------------------------------------
check "code-changed: docs" false "$(printf '%s\n' README.md docs/user/privacy.md site/index.html | scripts/ci-code-changed.sh)"
check "code-changed: a script" true "$(printf '%s\n' README.md scripts/ci-tree-tested.sh | scripts/ci-code-changed.sh)"
check "code-changed: empty list" true "$(printf '' | scripts/ci-code-changed.sh)"

# --- ci-release-commit.sh and release-assets.sh ------------------------------------------
# A throwaway repository: a version, a commit that keeps it, a new version, one after it.
rc="$work/release-commit"
mkdir "$rc"
git -C "$rc" init --quiet
git -C "$rc" config user.email test@example.invalid
git -C "$rc" config user.name test
git -C "$rc" config commit.gpgsign false
cargo_toml() { printf '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "%s"\nedition = "2024"\n\n[workspace.lints]\n' "$1" > "$rc/Cargo.toml"; }
commit_all() { git -C "$rc" add -A && git -C "$rc" commit --quiet -m "$1"; }
cargo_toml 0.15.0 && commit_all first
echo x > "$rc/a.txt" && commit_all "same version"
cargo_toml 0.16.0 && commit_all "new version"
echo y > "$rc/b.txt" && commit_all "after the release commit"
cargo_toml 0.16.1-rc.1 && commit_all "pre-release"
release_commit() { scripts/ci-release-commit.sh "$1" "$rc" 2> /dev/null; }
check "release-commit: the first commit has no parent" false "$(release_commit "$(git -C "$rc" rev-parse HEAD~4)")"
check "release-commit: the same version" false "$(release_commit "$(git -C "$rc" rev-parse HEAD~3)")"
check "release-commit: a new version" true "$(release_commit "$(git -C "$rc" rev-parse HEAD~2)")"
check "release-commit: the commit after it" false "$(release_commit "$(git -C "$rc" rev-parse HEAD~1)")"
check "release-commit: a pre-release version" true "$(release_commit HEAD)"
check "release-commit: an unknown commit" false "$(release_commit 1111111111111111111111111111111111111111)"
check "release-commit: not a repository" false "$(scripts/ci-release-commit.sh HEAD "$work" 2> /dev/null)"
# A `version` in another table (a dependency's) is not the workspace's.
printf '[workspace]\n\n[dependencies]\nversion = "9.9.9"\n\n[workspace.package]\nversion = "0.16.1"\n' > "$rc/Cargo.toml" && commit_all "other tables"
check "release-commit: reads [workspace.package] only" true "$(release_commit HEAD)"
check "release-assets: the names the updater reads, the website's copies, and the provenance" \
  "ClipCraft_0.16.0_universal.dmg ClipCraft_0.16.0_x64-setup.exe ClipCraft_0.16.0_x86_64.AppImage Install-ClipCraft-Linux-amd64.deb Install-ClipCraft-Linux-x86_64.AppImage Install-ClipCraft-Linux-x86_64.rpm Install-ClipCraft-Windows-x64.exe Install-ClipCraft-macOS.dmg SHA256SUMS.txt SHA256SUMS.txt.minisig clipcraft-0.16.0-1.x86_64.rpm clipcraft-0.16.0.intoto.jsonl clipcraft_0.16.0_amd64.deb" \
  "$(scripts/release-assets.sh 0.16.0 | tr '\n' ' ' | sed 's/ $//')"
check "release-assets: no version" false "$(scripts/release-assets.sh > /dev/null 2>&1 && echo true || echo false)"

# --- ci-fuzz-targets.sh ------------------------------------------------------------------
# The list is the one in fuzz.yml, so the answers below are about the real crates.
FUZZ_TARGETS="$(sed -n 's/^ *\({ target: [^}]* }\)$/\1/p' .github/workflows/fuzz.yml)"
export FUZZ_TARGETS
every="$(printf '%s\n' "$FUZZ_TARGETS" | sed 's/.*dir: \(.*\) }/\1/' | sort -u | tr '\n' ' ' | sed 's/ $//')"
fuzz() { # <expected dirs> <path>...
  local want="$1" got
  shift
  got="$(printf '%s\n' "$@" | scripts/ci-fuzz-targets.sh 2> /dev/null | sed -n 's/^dirs=//p')"
  check "fuzz-targets: $*" "$want" "$got"
}
check "fuzz-targets: the list was read from fuzz.yml" true "$([ "$(printf '%s\n' "$FUZZ_TARGETS" | wc -l)" -ge 15 ] && echo true)"
check "fuzz-targets: --all" "$every" "$(scripts/ci-fuzz-targets.sh --all < /dev/null 2> /dev/null | sed -n 's/^dirs=//p')"
check "fuzz-targets: empty list" "$every" "$(printf '' | scripts/ci-fuzz-targets.sh 2> /dev/null | sed -n 's/^dirs=//p')"
fuzz "$every" Cargo.lock
fuzz "$every" docs/x.md Cargo.toml
fuzz "$every" .github/workflows/fuzz.yml
fuzz "$every" crates/clipcraft-not-there/src/lib.rs
fuzz "" docs/dev/testing.md scripts/version.sh assets/icon.png
if command -v cargo > /dev/null; then
  fuzz "fuzz" apps/clipcraft/src/app.rs
  fuzz "fuzz" fuzz/fuzz_targets/history_search.rs
  fuzz "crates/clipcraft-search/fuzz fuzz" crates/clipcraft-search/src/lib.rs
  fuzz "apps/clipcraft-cli/fuzz" apps/clipcraft-cli/src/main.rs
  fuzz "crates/clipcraft-color/fuzz" crates/clipcraft-color/fuzz/Cargo.lock
  # A crate reaches its own targets and those of everything built on it.
  fuzz "crates/clipcraft-color/fuzz crates/clipcraft-import/fuzz crates/clipcraft-keymap/fuzz crates/clipcraft-model/fuzz crates/clipcraft-search/fuzz crates/clipcraft-update/fuzz fuzz" crates/clipcraft-color/src/lib.rs
  fuzz "apps/clipcraft-cli/fuzz crates/clipcraft-bridge/fuzz fuzz" crates/clipcraft-bridge/src/lib.rs
  fuzz "apps/clipcraft-cli/fuzz crates/clipcraft-text/fuzz" apps/clipcraft-cli/README.md crates/clipcraft-text/fuzz/corpus/smart/x
  # The matrix holds exactly the targets of the chosen crates.
  check "fuzz-targets: matrix of one crate" "import_snippets import_sources" \
    "$(echo crates/clipcraft-import/fuzz/x | scripts/ci-fuzz-targets.sh 2> /dev/null | sed -n 's/^matrix=//p' |
      jq -r '[.include[] | select(.dir == "crates/clipcraft-import/fuzz") | .target] | sort | join(" ")')"
  check "fuzz-targets: nothing chosen" 'any=false' "$(echo docs/x.md | scripts/ci-fuzz-targets.sh 2> /dev/null | head -n 1)"
  # No cargo: every target.
  check "fuzz-targets: without cargo" "$every" \
    "$(echo fuzz/x | PATH="$(dirname "$(command -v jq)"):/usr/bin:/bin" CARGO_HOME="$work" scripts/ci-fuzz-targets.sh 2> /dev/null | sed -n 's/^dirs=//p')"
else
  echo "skip fuzz-targets: the cases that read the manifests need cargo"
fi

if [ "$failed" -ne 0 ]; then
  echo "Some checks failed."
  exit 1
fi
echo "All checks passed."
