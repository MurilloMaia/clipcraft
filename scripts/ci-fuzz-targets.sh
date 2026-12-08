#!/usr/bin/env bash
# Which fuzz targets does a change reach? fuzz.yml's `plan` job asks, so a pull request builds
# and runs only the fuzz crates whose sources changed (#347).
#
# Reads changed paths (one per line) on stdin and the list of targets from FUZZ_TARGETS, one
# `{ target: <name>, dir: <fuzz crate folder> }` per line (the list in fuzz.yml). Prints three
# lines for $GITHUB_OUTPUT:
#   any=true|false   is there anything to build?
#   dirs=<folders>   the fuzz crates to build, separated by spaces
#   matrix=<json>    {"include":[{"target":..,"dir":..},..]} for the jobs that run them
#
# A fuzz crate is chosen when a changed path is inside it, inside the package its library is
# built from (fuzz/ builds apps/clipcraft/src/main.rs) or inside a path dependency of either, at
# any depth. The dependencies are read from the manifests with `cargo metadata`, so there is
# no second list to keep in step. A path inside a nested package belongs to the innermost
# one: crates/clipcraft-color/fuzz/ is its own package, not part of crates/clipcraft-color.
#
# Everything is chosen (the safe answer) with `--all`, on an empty list, when the root
# Cargo.toml or Cargo.lock, fuzz.yml or this script changed, when a path under apps/, crates/
# or fuzz/ belongs to no package any fuzz crate uses, and when anything here fails. Paths
# elsewhere (docs/, site/, scripts/, assets/) choose nothing: fuzz.yml never started for them.
#
# Run from the repository root. Needs jq and cargo (stable is enough; nothing is downloaded).
set -uo pipefail

all=false
[ "${1:-}" = "--all" ] && all=true

# The list, as "<target> <dir>" lines.
table="$(printf '%s\n' "${FUZZ_TARGETS:-}" |
  sed -n 's/^[[:space:]]*{ target: \([A-Za-z0-9_-]*\), dir: \([A-Za-z0-9_\/.-]*\) }[[:space:]]*$/\1 \2/p')"
if [ -z "$table" ]; then
  echo "ci-fuzz-targets: FUZZ_TARGETS holds no target" >&2
  exit 1
fi
all_dirs="$(printf '%s\n' "$table" | cut -d' ' -f2 | sort -u)"

emit() { # <dirs, one per line>
  local dirs="$1"
  if [ -z "$dirs" ]; then
    printf 'any=false\ndirs=\nmatrix={"include":[]}\n'
    return
  fi
  printf 'any=true\ndirs=%s\n' "$(printf '%s\n' "$dirs" | tr '\n' ' ' | sed 's/ $//')"
  # shellcheck disable=SC2016 # a jq program, not shell
  printf 'matrix=%s\n' "$(printf '%s\n' "$table" | jq -Rnc --arg dirs "$dirs" '
    ($dirs | split("\n")) as $want
    | {include: [inputs | split(" ") | select(.[1] as $d | $want | index($d)) | {target: .[0], dir: .[1]}]}')"
}
everything() {
  echo "ci-fuzz-targets: every target: $1" >&2
  emit "$all_dirs"
  exit 0
}

[ "$all" = true ] && everything "asked for"
command -v jq > /dev/null || everything "jq is missing"
command -v cargo > /dev/null || everything "cargo is missing"
root="$(pwd -P)"

# packages_of <folder>: the folders (relative to the root, one per line) of the package in
# <folder>, of its path dependencies, and of the packages its targets are built from when a
# target's source is another package's file (fuzz/ and the app's main.rs). Fails on any error
# and on a folder outside the repository.
packages_of() {
  local meta paths entry folder
  meta="$(cargo metadata --offline --no-deps --format-version 1 --manifest-path "$1/Cargo.toml" 2> /dev/null)" || return 1
  # shellcheck disable=SC2016 # a jq program, not shell
  paths="$(printf '%s\n' "$meta" | jq -er --arg manifest "$root/$1/Cargo.toml" '
    [.packages[] | select(.manifest_path == $manifest)]
    | if length == 1 then .[0] else error("not one package") end
    | [.manifest_path] + [.dependencies[] | select(.path != null) | .path] + [.targets[].src_path]
    | .[]' 2> /dev/null)" || return 1
  while IFS= read -r entry; do
    # A file: the nearest folder above it with a Cargo.toml.
    [ -d "$entry" ] || entry="$(dirname "$entry")"
    folder="$(cd "$entry" 2> /dev/null && pwd -P)" || return 1
    while [ ! -f "$folder/Cargo.toml" ]; do
      [ "$folder" != "$root" ] && [ "$folder" != "/" ] || return 1
      folder="$(dirname "$folder")"
    done
    case "$folder" in
      "$root"/*) printf '%s\n' "${folder#"$root"/}" ;;
      *) return 1 ;;
    esac
  done <<< "$paths" | sort -u
}

# uses: "<fuzz dir> <package folder>" for every package a fuzz crate is built from.
uses=""
for dir in $all_dirs; do
  [ -f "$dir/Cargo.toml" ] || everything "$dir has no Cargo.toml"
  seen=""
  todo="$dir"
  while [ -n "$todo" ]; do
    next=""
    for pkg in $todo; do
      case " $seen " in *" $pkg "*) continue ;; esac
      seen="$seen $pkg"
      found="$(packages_of "$pkg")" || everything "could not read the dependencies of $pkg"
      next="$next $found"
    done
    todo="$next"
  done
  for pkg in $seen; do uses="$uses$dir $pkg"$'\n'; done
done
packages="$(printf '%s' "$uses" | cut -d' ' -f2 | sort -u)"

chosen=""
any=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  any=true
  case "$path" in
    Cargo.toml | Cargo.lock | .github/workflows/fuzz.yml | scripts/ci-fuzz-targets.sh)
      everything "$path changed"
      ;;
    apps/* | crates/* | fuzz/*) ;;
    *) continue ;;
  esac
  # The innermost package the path is in.
  best=""
  for pkg in $packages; do
    case "$path" in
      "$pkg"/*) [ "${#pkg}" -gt "${#best}" ] && best="$pkg" ;;
    esac
  done
  [ -n "$best" ] || everything "$path is in no package a fuzz crate uses"
  chosen="$chosen$(printf '%s' "$uses" | awk -v p="$best" '$2 == p { print $1 }')"$'\n'
done
[ "$any" = true ] || everything "no changed paths given"

chosen="$(printf '%s' "$chosen" | sed '/^$/d' | sort -u)"
echo "ci-fuzz-targets: chosen: $(printf '%s' "$chosen" | tr '\n' ' ')" >&2
emit "$chosen"
