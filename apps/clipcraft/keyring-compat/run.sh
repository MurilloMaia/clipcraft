#!/usr/bin/env bash
# The keyring 3 -> 4 check (#85), on a CI runner's own throwaway secure store only:
#   run.sh <path to the keyring-compat binary>
# Steps: keyring 3 writes, keyring 4 reads/changes/deletes/writes, keyring 3 reads back.
# Between them it looks at the store itself (one item per secret, none left after a delete;
# on Windows by its target name). The secrets are always deleted again, pass or fail.
set -euo pipefail
bin="$1"
export CLIPCRAFT_KEYRING_COMPAT_CI=1

cleanup() { "$bin" cleanup || true; }
trap cleanup EXIT

fail() { echo "::error::$*"; exit 1; }

# count <account>: how many items of service ClipCraft with this account the store holds.
count() {
  case "$(uname -s)" in
    Darwin)
      local kc
      kc=$(security default-keychain -d user | tr -d ' "')
      security dump-keychain "$kc" | grep -c "\"acct\"<blob>=\"$1\"" || true
      ;;
    MINGW* | MSYS* | CYGWIN*)
      # ClipCraft's Windows target is "<account>.<service>" (keyring's `{user}.{service}`).
      # cmdkey's own view, for the log only: its header line names the target too, so its
      # text can't be counted. The count comes from CredEnumerateW, in the helper.
      MSYS_NO_PATHCONV=1 cmdkey "/list:$1.ClipCraft" | sed 's/^/    cmdkey| /' >&2 || true
      "$bin" count "$1"
      ;;
    *)
      # Secret Service: each item found is printed as "[/org/freedesktop/secrets/...]".
      secret-tool search --all service ClipCraft username "$1" 2>&1 | grep -c '^\[/' || true
      ;;
  esac
}

expect_count() { # <account> <n>
  local n
  n=$(count "$1")
  echo "  store: $1 x $n"
  [[ "$n" == "$2" ]] || fail "expected $2 store item(s) for $1, found $n"
}

"$bin" write3
for a in secret-990001 secret-990002 secret-990003; do expect_count "$a" 1; done

"$bin" use4
expect_count secret-990001 1 # changed in place, not duplicated
expect_count secret-990002 1
expect_count secret-990003 0
expect_count secret-990004 1

"$bin" check3

"$bin" cleanup
for a in secret-990001 secret-990002 secret-990003 secret-990004; do expect_count "$a" 0; done
echo "keyring 3 -> 4 compatibility: ok"
