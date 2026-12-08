#!/usr/bin/env bash
# Was this commit on main already tested as the head of the pull request that produced it?
# Prints `true` only when every one of these holds, and `false` otherwise (#347):
#
#   1. exactly one merged pull request into the base branch has this commit as its merge
#      (squash) commit;
#   2. the commit has one parent, and that parent is an ancestor of the pull request's head:
#      the pull request was up to date, so what its checks built (GitHub tests the merge of
#      the head with the base) was the head's own tree;
#   3. the commit's tree is the head's tree, byte for byte (the same tree SHA);
#   4. on the head, the newest GitHub Actions check run of every name given, and of the
#      marker "Tested tree is the head's (<base>)", is completed with the conclusion
#      `success`. ci.yml's `head-tree` job reports that marker on a pull request only when the
#      pull request's base is <base> and the merge commit its run tested has the head's own
#      tree. Without it, a run made while the pull request had another base (opened against
#      another branch, then retargeted, which starts no run) or was behind would pass here on
#      checks that built a different tree.
#
# `false` is the safe answer: the caller then runs everything. So a failed request, a missing
# file, an unexpected answer or a missing tool all print `false`, never an error status.
#
# Usage:
#   ci-tree-tested.sh <sha> <check name>...                  asks the GitHub API (needs `gh`
#                                                            with GH_TOKEN, GITHUB_REPOSITORY,
#                                                            and the commit in the checkout)
#   ci-tree-tested.sh --fixtures <dir> <sha> <check name>... reads the answers from <dir>
#                                                            (scripts/tests/ci-scripts.sh)
# BASE_REF names the base branch (default `main`). The reason for the answer goes to stderr.
#
# The answers, as files (what the API mode downloads and the fixtures hold):
#   pulls.json        GET /repos/{repo}/commits/{sha}/pulls
#   commit.json       {"tree":{"sha":..},"parents":[{"sha":..}]} of <sha> (from git)
#   head-commit.json  GET /repos/{repo}/git/commits/{head sha}
#   compare.json      GET /repos/{repo}/compare/{parent}...{head sha}
#   check-runs.json   the `check_runs` of GET /repos/{repo}/commits/{head sha}/check-runs
#                     (filter=all, so older runs of a name are listed too), every page, as
#                     one array
set -uo pipefail

no() {
  echo "ci-tree-tested: not reused: $1" >&2
  echo false
  exit 0
}

dir=""
if [ "${1:-}" = "--fixtures" ]; then
  dir="${2:-}"
  shift 2 || no "usage"
  [ -d "$dir" ] || no "no fixtures folder"
fi
sha="${1:-}"
[ $# -ge 1 ] && shift
base_ref="${BASE_REF:-main}"
hex='^[0-9a-f]{40}$'
[[ "$sha" =~ $hex ]] || no "not a full commit SHA"
[ $# -ge 1 ] || no "no check names given"
command -v jq > /dev/null || no "jq is missing"

live=false
repo=""
if [ -z "$dir" ]; then
  live=true
  command -v gh > /dev/null || no "gh is missing"
  repo="${GITHUB_REPOSITORY:-}"
  [[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || no "GITHUB_REPOSITORY is not set"
  dir="$(mktemp -d)" || no "no temporary folder"
  trap 'rm -rf "$dir"' EXIT
fi

# get <file> <api path> [gh options]: in API mode, download the answer into the file.
get() {
  local file="$dir/$1"
  shift
  [ "$live" = true ] || return 0
  gh api -H "Accept: application/vnd.github+json" "$@" > "$file" 2> /dev/null
}
# q <file> <jq filter> [jq options]: one value from an answer; fails when the file is missing
# or not what the filter expects.
q() {
  local file="$dir/$1" filter="$2"
  shift 2
  [ -s "$file" ] && jq -er "$@" "$filter" "$file" 2> /dev/null
}

# 1. The pull request.
get pulls.json "repos/$repo/commits/$sha/pulls?per_page=100" || no "could not list the pull requests of the commit"
# shellcheck disable=SC2016 # jq programs, not shell (here and below)
head="$(q pulls.json '
  [.[] | select(.merged_at != null and .merge_commit_sha == $sha and .base.ref == $base)]
  | if length == 1 then .[0].head.sha else error("not one") end' --arg sha "$sha" --arg base "$base_ref")" ||
  no "not exactly one merged pull request into $base_ref has this merge commit"
[[ "$head" =~ $hex ]] || no "the pull request has no head SHA"

# 2. and 3. The commit: one parent, and its tree.
if [ "$live" = true ]; then
  tree="$(git rev-parse --verify --quiet "$sha^{tree}")" || no "the commit is not in the checkout"
  # shellcheck disable=SC2016 # a jq program, not shell
  git rev-list --parents -n 1 "$sha" | tr ' ' '\n' | tail -n +2 | jq -Rn --arg tree "$tree" \
    '{tree: {sha: $tree}, parents: [inputs | select(length > 0) | {sha: .}]}' > "$dir/commit.json" ||
    no "could not record the commit"
fi
tree="$(q commit.json '.tree.sha')" || no "the commit has no tree"
parent="$(q commit.json 'if (.parents | length) == 1 then .parents[0].sha else error("parents") end')" ||
  no "the commit does not have exactly one parent (not a squash)"
[[ "$tree" =~ $hex && "$parent" =~ $hex ]] || no "unexpected commit data"

get compare.json "repos/$repo/compare/$parent...$head" || no "could not compare the parent with the head"
q compare.json 'if .behind_by == 0 and (.status == "ahead" or .status == "identical") then true else error("behind") end' > /dev/null ||
  no "the pull request was not up to date with $base_ref when it was merged"

get head-commit.json "repos/$repo/git/commits/$head" || no "could not read the head commit"
head_tree="$(q head-commit.json '.tree.sha')" || no "the head commit has no tree"
[ "$head_tree" = "$tree" ] || no "the tree differs from the pull request head's tree"

# 4. The checks on the head.
if [ "$live" = true ]; then
  gh api -H "Accept: application/vnd.github+json" --paginate \
    "repos/$repo/commits/$head/check-runs?filter=all&per_page=100" --jq '.check_runs[]' 2> /dev/null |
    jq -s . > "$dir/check-runs.json" || no "could not list the check runs of the head"
fi
q check-runs.json 'if type == "array" then true else error("shape") end' > /dev/null || no "no check runs"
for name in "$@" "Tested tree is the head's ($base_ref)"; do
  # shellcheck disable=SC2016
  q check-runs.json '
    [.[] | select(.name == $name and .app.slug == "github-actions")] | max_by(.id)
    | if . != null and .status == "completed" and .conclusion == "success" then true else error("no") end' \
    --arg name "$name" > /dev/null || no "the check \"$name\" did not pass on the head $head"
done

echo "ci-tree-tested: reused: the tree $tree passed as the head $head of its pull request" >&2
echo true
