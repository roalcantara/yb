#!/usr/bin/env bash
# The rule behind the "Ready to merge" check: reads GitHub's job results and decides whether a change may merge.
#
#   NEEDS           toJSON(needs): an object of job id to an object whose "result" is a string.
#   BUILD_OPTIONAL  The string true when a skipped build is acceptable; anything else means it is not.
#
# The rule fails closed. Every job in NEEDS must have the result "success"; only build may be "skipped" instead, and
# only when BUILD_OPTIONAL is "true". The jobs listed below must also be present, so dropping one from ready.needs in
# ci.yml blocks. Each blocking job is printed on its own line; exit 0 means ready, exit 1 means blocked.
set -euo pipefail

required=(linux macos msrv install build)

if ! command -v jq >/dev/null; then
  echo 'jq is not installed: it reads the job results'
  exit 1
fi

if ! blocking=$(jq -rn --arg needs "${NEEDS-}" --arg required "${required[*]}" --arg optional "${BUILD_OPTIONAL-}" '
  ($needs | fromjson | if type == "object" then . else error("not an object") end) as $jobs
  | ($required | split(" ")) + ($jobs | keys) | unique[]
  | . as $job
  | (($jobs[$job] | objects | .result) // "no result") as $result
  | select($result != "success" and (($job == "build" and $result == "skipped" and $optional == "true") | not))
  | "\($job): \($result)"' 2>/dev/null); then
  echo 'NEEDS is not a JSON object of job results'
  exit 1
fi

if [[ -n $blocking ]]; then
  echo "$blocking"
  exit 1
fi

echo 'Ready to merge'
