#!/usr/bin/env bash
# Exercises .github/ready.sh against every row of the rule's table.
#
# The rule passes a change only when each required job succeeded, or when build was skipped and BUILD_OPTIONAL is
# true. Every other combination blocks, and so does input it cannot read. Run from the repository root or anywhere
# else: `bash .github/ready_test.sh`.
set -uo pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
rule=$here/ready.sh

if [[ ! -f $rule ]]; then
  printf 'missing: %s\n' "$rule"
  exit 1
fi

base='{"linux":{"result":"success"},"macos":{"result":"success"},"msrv":{"result":"success"},"install":{"result":"success"},"build":{"result":"success"}}'

# The same object with one job's result changed.
with_result() {
  jq -cn --argjson base "$base" --arg job "$1" --arg result "$2" '$base | .[$job].result = $result'
}

# The same object with one job replaced by an arbitrary value.
with_entry() {
  jq -cn --argjson base "$base" --arg job "$1" --argjson entry "$2" '$base | .[$job] = $entry'
}

# The same object with one job removed.
without() {
  jq -cn --argjson base "$base" --arg job "$1" '$base | del(.[$job])'
}

cases=0
failures=0

# expect NAME EXPECTED_EXIT [VAR=VALUE ...] — run the rule with those variables only, and compare the exit code.
expect() {
  local name=$1 expected=$2
  shift 2

  cases=$((cases + 1))
  local output status
  output=$(env -u NEEDS -u BUILD_OPTIONAL "$@" bash "$rule" 2>&1)
  status=$?

  if [[ $status -eq $expected ]]; then
    printf 'ok   %02d %s\n' "$cases" "$name"
  else
    failures=$((failures + 1))
    printf 'FAIL %02d %s: expected exit %d, got %d\n' "$cases" "$name" "$expected" "$status"
    printf '%s\n' "$output" | sed 's/^/     /'
  fi
}

expect 'every job succeeded' 0 NEEDS="$base" BUILD_OPTIONAL=false
expect 'build skipped, build optional' 0 NEEDS="$(with_result build skipped)" BUILD_OPTIONAL=true
expect 'build skipped, build required' 1 NEEDS="$(with_result build skipped)" BUILD_OPTIONAL=false
# BUILD_OPTIONAL absent: only the exact string true may excuse a skipped build.
expect 'build skipped, BUILD_OPTIONAL unset' 1 NEEDS="$(with_result build skipped)"
expect 'build failed, build optional' 1 NEEDS="$(with_result build failure)" BUILD_OPTIONAL=true
expect 'build cancelled, build optional' 1 NEEDS="$(with_result build cancelled)" BUILD_OPTIONAL=true

for job in linux macos msrv install; do
  for result in failure cancelled skipped; do
    expect "$job $result" 1 NEEDS="$(with_result "$job" "$result")" BUILD_OPTIONAL=true
  done
done

expect 'install missing' 1 NEEDS="$(without install)" BUILD_OPTIONAL=true
expect 'NEEDS is an empty object' 1 NEEDS='{}' BUILD_OPTIONAL=true
expect 'NEEDS is empty' 1 NEEDS='' BUILD_OPTIONAL=true
expect 'NEEDS is not JSON' 1 NEEDS='not json' BUILD_OPTIONAL=true
expect 'NEEDS is absent' 1 BUILD_OPTIONAL=true

# A job whose result is absent, null, or unknown must not pass.
expect 'linux has no result' 1 NEEDS="$(with_entry linux '{}')" BUILD_OPTIONAL=true
expect 'macos result is null' 1 NEEDS="$(with_entry macos '{"result":null}')" BUILD_OPTIONAL=true
expect 'msrv result is unknown' 1 NEEDS="$(with_entry msrv '{"result":"pending"}')" BUILD_OPTIONAL=true

# A job this rule has never heard of still counts: adding a check to ready.needs in ci.yml is enough to enforce it.
expect 'an added job succeeded' 0 NEEDS="$(with_entry windows '{"result":"success"}')" BUILD_OPTIONAL=false
for result in failure cancelled skipped; do
  expect "an added job $result" 1 NEEDS="$(with_entry windows "{\"result\":\"$result\"}")" BUILD_OPTIONAL=true
done

printf '\n%d cases, %d failed\n' "$cases" "$failures"
if ((failures > 0)); then
  exit 1
fi
