#!/usr/bin/env bash
# Benchmarks target/release/yb against live yabai in an isolated temporary HOME
# (never touching ~/.local/state/yb/* or the live borders process).
#
# Usage:
#   mise run bench
#   mise run bench -- --zsh <path to another yb build>
#   mise run bench -- --move <window_id> <space_a_num> <space_b_num>
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
bin="$repo/target/release/yb"
out_dir="$repo/target/bench"
zsh_yb=""
move_win=""
move_a=""
move_b=""

while [[ $# -gt 0 ]]; do
  case "$1" in
  --zsh)
    zsh_yb="${2:?--zsh requires a path to another yb build}"
    shift 2
    ;;
  --move)
    move_win="${2:?--move requires <window_id> <space_a> <space_b>}"
    move_a="${3:?--move requires <window_id> <space_a> <space_b>}"
    move_b="${4:?--move requires <window_id> <space_a> <space_b>}"
    shift 4
    ;;
  *)
    echo "usage: bench.sh [--zsh <path>] [--move <win_id> <space_a> <space_b>]" >&2
    exit 2
    ;;
  esac
done

cargo build --release --locked --manifest-path "$repo/Cargo.toml" -p yb

real_home="$HOME"
real_yabai_bin_file="${XDG_STATE_HOME:-$real_home/.local/state}/yb/yabai-bin"
yabai_bin="/opt/homebrew/bin/yabai"
if [[ -r $real_yabai_bin_file ]]; then
  read -r yabai_bin <"$real_yabai_bin_file" || true
fi

tmp_home=$(mktemp -d)
trap 'rm -rf "$tmp_home"' EXIT
mkdir -p "$tmp_home/.local/state/yb"
if [[ -r $real_yabai_bin_file ]]; then
  cp "$real_yabai_bin_file" "$tmp_home/.local/state/yb/yabai-bin"
fi

rm -rf "$out_dir"
mkdir -p "$out_dir"

export HOME="$tmp_home"
unset XDG_STATE_HOME XDG_CONFIG_HOME
export YB_BORDERS_BIN="/usr/bin/true"
export YB_KEY="bench"
unset YB_YABAI

# Criterion 7: yb border (<= 8 ms mean)
hyperfine --style basic -N --warmup 5 --runs 50 \
  --export-json "$out_dir/rust-border.json" \
  "$bin border"

# Criterion 8: yb event window_focused (<= 7 ms mean)
hyperfine --style basic -N --warmup 5 --runs 50 \
  --export-json "$out_dir/rust-event.json" \
  "$bin event window_focused"

# Criterion 9: yb float (55 calls via warmup 5 + runs 50, then 1 more to restore; <= 10 ms mean)
before_float=$("$yabai_bin" -m query --windows --window | jq -r '."is-floating"')
hyperfine --style basic -N --warmup 5 --runs 50 \
  --export-json "$out_dir/rust-float.json" \
  "$bin float"
"$bin" float
after_float=$("$yabai_bin" -m query --windows --window | jq -r '."is-floating"')
if [[ $before_float != "$after_float" ]]; then
  echo "ERROR: criterion 9 is-floating changed ($before_float -> $after_float)" >&2
  exit 1
fi
echo "criterion 9 check: is-floating before=$before_float after=$after_float (unchanged)"

# Criterion 10 (opt-in after owner approval): yb move <B> --stay
# The 0.3 s settle keeps each move from queueing behind the previous one's animation.
if [[ -n $move_win ]]; then
  focused_before=$("$yabai_bin" -m query --windows --window | jq -r '.id // empty')
  hyperfine --style basic --warmup 5 --runs 50 \
    --prepare "$yabai_bin -m window $move_win --space s$move_a && $yabai_bin -m window --focus $move_win && sleep 0.3" \
    --export-json "$out_dir/rust-move.json" \
    "$bin move $move_b --stay"
  "$yabai_bin" -m window "$move_win" --space "s$move_a"
  sleep 0.3
  "$yabai_bin" -m window --focus "${focused_before:-$move_win}"
fi

# Optional same-run zsh baseline for steps 1-2
if [[ -n $zsh_yb ]]; then
  hyperfine --style basic -N --warmup 5 --runs 50 \
    --export-json "$out_dir/zsh-border.json" \
    "$zsh_yb border"
  hyperfine --style basic -N --warmup 5 --runs 50 \
    --export-json "$out_dir/zsh-event.json" \
    "$zsh_yb event window_focused"
fi

python3 - "$out_dir" <<'PY'
import json
import os
import sys

out_dir = sys.argv[1]

def load_ms(name):
    path = os.path.join(out_dir, name)
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as fh:
        data = json.load(fh)["results"][0]
    if "summary" in data and "time_wall_clock" in data["summary"]:
        wall = data["summary"]["time_wall_clock"]
        mean = wall["mean"] * 1000.0
        stddev = wall["stddev"] * 1000.0
        times = [m["time_wall_clock"]["value"] * 1000.0 for m in data.get("measurements", [])]
    else:
        mean = data["mean"] * 1000.0
        stddev = data["stddev"] * 1000.0
        times = [t * 1000.0 for t in data.get("times", [])]
    return mean, stddev, times

def fmt(entry):
    if entry is None:
        return "—"
    return f"{entry[0]:.2f} ± {entry[1]:.2f} ms"

r_border = load_ms("rust-border.json")
r_event = load_ms("rust-event.json")
r_float = load_ms("rust-float.json")
r_move = load_ms("rust-move.json")
z_border = load_ms("zsh-border.json")
z_event = load_ms("zsh-event.json")

rows = [
    (
        "`yb border`",
        fmt(r_border),
        fmt(z_border),
        "23.8 ms",
        "50.4 ms",
        "≤ 8 ms (criterion 7)",
        "PASS" if r_border and r_border[0] <= 8.0 else "FAIL",
    ),
    (
        "`yb event window_focused`",
        fmt(r_event),
        fmt(z_event),
        "22.7 ms",
        "27.5 ms",
        "≤ 7 ms (criterion 8)",
        "PASS" if r_event and r_event[0] <= 7.0 else "FAIL",
    ),
    (
        "`yb float` (55 + 1 calls)",
        fmt(r_float),
        "—",
        "—",
        "~30–35 ms",
        "≤ 10 ms (criterion 9)",
        "PASS" if r_float and r_float[0] <= 10.0 else "FAIL",
    ),
]

if r_move is not None:
    rust_str = f"{r_move[0]:.2f} ± {r_move[1]:.2f} ms"
    rows.append((
        "`yb move N --stay`",
        rust_str,
        "—",
        "—",
        "~100–150 ms",
        "≤ 100 ms (criterion 10)",
        "PASS" if r_move[0] <= 100.0 else "FAIL",
    ))
else:
    rows.append((
        "`yb move N --stay`",
        "pending owner approval",
        "—",
        "—",
        "~100–150 ms",
        "≤ 100 ms (criterion 10)",
        "PENDING",
    ))

print()
print("| Command | Rust mean ± σ | zsh now (same run) | zsh 759f8220 | spec baseline | Criterion | Pass |")
print("| --- | --- | --- | --- | --- | --- | --- |")
for r in rows:
    print("| " + " | ".join(r) + " |")
PY
