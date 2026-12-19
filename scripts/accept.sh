#!/usr/bin/env bash
# Runs dots' integration suite (test/integration/bin/yb.spec.ts at e4bfc93f) against target/release/yb
# from a detached worktree, prints per-describe pass counts, and saves target/accept/summary.txt.
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
dots="$HOME/.local/share/dots"
worktree="$HOME/.local/share/dots-yb-acceptance"
junit="$repo/target/accept/junit.xml"
summary="$repo/target/accept/summary.txt"

cargo build --release --locked --manifest-path "$repo/Cargo.toml" -p yb

if [[ ! -d $worktree ]]; then
  git -C "$dots" -c filter.sops.clean=cat -c filter.sops.smudge=cat \
    worktree add --detach ../dots-yb-acceptance e4bfc93f
fi

mkdir -p "$repo/target/accept"

set +e
(
  cd "$worktree"
  XC_YB="$repo/target/release/yb" bun test test/integration/bin/yb.spec.ts \
    --reporter=junit --reporter-outfile="$junit" "$@"
)
bun_rc=$?
set -e

python3 - "$junit" "$summary" <<'PY'
import sys
import xml.etree.ElementTree as ET

junit_path, summary_path = sys.argv[1], sys.argv[2]
root = ET.parse(junit_path).getroot()

rows = []

def walk(elem, path):
    cases = [child for child in elem if child.tag == "testcase"]
    if cases:
        failed = sum(
            1
            for case in cases
            if any(c.tag in ("failure", "error") for c in case)
        )
        passed = len(cases) - failed
        label = " > ".join(path) if path else elem.attrib.get("name", "")
        rows.append((passed, len(cases), label))
    for child in elem:
        if child.tag == "testsuite":
            name = child.attrib.get("name", "")
            next_path = path if name.endswith(".spec.ts") else path + [name]
            walk(child, next_path)

walk(root, [])

total_pass = sum(p for p, _, _ in rows)
total_tests = sum(t for _, t, _ in rows)
lines = [f"{p}/{t} {label}" for p, t, label in rows]
lines.append(f"total: {total_pass}/{total_tests} ({len(rows)} describe paths)")
text = "\n".join(lines) + "\n"

with open(summary_path, "w", encoding="utf-8") as fh:
    fh.write(text)

sys.stdout.write("\n--- acceptance summary ---\n")
sys.stdout.write(text)
PY

exit "$bun_rc"
