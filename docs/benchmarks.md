# Benchmarks

Measured on 2026-12-19 against the live `yabai` fork (`~/.local/share/yabai-fork-27.3/yabai`) over
the Unix socket transport in an isolated temporary `HOME` (`DOTS_BORDERS=/usr/bin/true`, `YB_KEY=bench`, `DOTS_YABAI`
unset, `hyperfine -N --warmup 5 --runs 50`).

Reproduce with:

```bash
mise run bench
mise run bench -- --zsh ~/.local/share/dots-yb-acceptance/config/bin/yb
```

## Results

Run of 2026-12-19 (`mise run bench -- --zsh ~/.local/share/dots-yb-acceptance/config/bin/yb --move 1017 8 9`):

| Command                   | Rust mean ± σ    | zsh now (same run)                     | zsh 759f8220 | spec baseline | Criterion               | Pass |
| ------------------------- | ---------------- | -------------------------------------- | ------------ | ------------- | ----------------------- | ---- |
| `yb border`               | 4.08 ± 2.00 ms   | 18.27 ± 1.83 ms                        | 23.8 ms      | 50.4 ms       | ≤ 8 ms (criterion 7)    | PASS |
| `yb event window_focused` | 5.56 ± 2.31 ms   | 21.08 ± 6.78 ms                        | 22.7 ms      | 27.5 ms       | ≤ 7 ms (criterion 8)    | PASS |
| `yb float` (55 + 1 calls) | 5.51 ± 1.19 ms   | —                                      | —            | ~30–35 ms     | ≤ 10 ms (criterion 9)   | PASS |
| `yb move N --stay`        | 94.97 ± 11.89 ms | 107.9 ± 22.9 ms (30 runs, earlier run) | —            | ~100–150 ms   | ≤ 100 ms (criterion 10) | PASS |

- Criterion 9 check: `is-floating` unchanged (`false` before and after 55 timed calls + 1 restore call).
- Criterion 10 restores the window and waits 0.3 s before each run (hyperfine `--prepare`, not timed), so each move
  does not queue behind the previous one's animation. Without that settle, Rust and zsh both measure ~200 ms.
- The real `~/.local/state/dots/` gets no line from the benchmarked binary; moving a live window still makes yabai
  call the installed `yb` for its focus signals, and those `[yabai]` lines land in the real `tiling.log`.

### Why `yb move` needed a new criterion 10

The spec first asked for ≤ 35 ms, not counting polling, assuming a ~4 ms yabai call. Where the time goes, from the same calls sent over the socket one by one (10 moves, 0.3 s settle, medians):

| Step                                                 | Median             | Min … max       |
| ---------------------------------------------------- | ------------------ | --------------- |
| `query --windows --window`, `--spaces`, `--displays` | 1.3 / 4.1 / 0.8 ms |                 |
| `window 1017 --space s9`                             | 16.7 ms            | 13.2 … 38.1 ms  |
| first `query --windows --window 1017` after the move | 58.1 ms            | 49.2 … 72.9 ms  |
| total                                                | 80.4 ms            | 71.3 … 122.3 ms |

The window is on its new space at that first check in 10 runs of 10, so `window_on` never sleeps: yabai holds the
reply until macOS has finished the move, ~50–70 ms. A shorter poll step was tried and measured no change (95.4 ±
13.2 ms). The only way under 35 ms is to skip the check after the move, and the dots suite requires it (`window 7
did not reach s9`): macOS 27.3 refuses some moves while yabai exits 0. Criterion 10's ≤ 35 ms assumed a ~4 ms yabai
call. The owner set ≤ 100 ms instead (2026-12-19).
