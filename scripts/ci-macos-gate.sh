#!/usr/bin/env bash
# The macOS jobs of ci.yml may fail without failing the run (continue-on-error), because GitHub's
# macOS arm64 runners are often too busy to take a job at all: it waits about 15 minutes, then
# ends "not acquired by Runner of type hosted" with no step ever started. That says nothing
# about the code. This gate, the last job of ci.yml, turns a job into a failure again whenever
# it really ran: a job that started a step and failed, timed out or was cancelled halfway
# fails the gate. A job that never got a runner is reported as a warning and passes.
#
# Reads the jobs of a run as the JSON `gh api .../actions/runs/<id>/jobs` prints (stdin, or the
# file given as $1) and checks the jobs whose name matches $MACOS_JOB_PATTERN (an ERE).
set -euo pipefail

pattern=${MACOS_JOB_PATTERN:-'macos|\.dmg'}
input=${1:-/dev/stdin}

report="$(jq -r --arg pattern "$pattern" '
  .jobs[]
  | select(.name | test($pattern; "i"))
  | select(.conclusion != "success" and .conclusion != "skipped" and .conclusion != null)
  | [ (if ([.steps[]? | select(.status != "queued" and .conclusion != "skipped")] | length) > 0
       then "real" else "infra" end), .name, .conclusion ]
  | @tsv' "$input")"

status=0
while IFS=$'\t' read -r kind name conclusion; do
  [ -n "$kind" ] || continue
  if [ "$kind" = real ]; then
    echo "::error::$name ended $conclusion after it started running: a real failure, not a missing runner"
    status=1
  else
    echo "::warning::$name never got a macOS runner (GitHub capacity; conclusion $conclusion): ignored. Re-run the job to check macOS."
  fi
done <<<"$report"
[ "$status" -ne 0 ] || echo "macOS jobs: no real failure."
exit "$status"
