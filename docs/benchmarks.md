# Benchmarks

Measured on 2026-12-19 against the live `yabai` fork (`/Users/roalcantara/.local/share/yabai-fork-27.3/yabai`) over
the Unix socket transport in an isolated temporary `HOME` (`DOTS_BORDERS=/usr/bin/true`, `YB_KEY=bench`, `DOTS_YABAI`
unset, `hyperfine -N --warmup 5 --runs 50`).

Reproduce with:

```bash
mise run bench
mise run bench -- --zsh ~/.local/share/dots-yb-acceptance/config/bin/yb
```

## Results

| Command                   | Rust mean ± σ          | zsh now (same run) | zsh 759f8220 | spec baseline | Criterion              | Pass    |
| ------------------------- | ---------------------- | ------------------ | ------------ | ------------- | ---------------------- | ------- |
| `yb border`               | 3.43 ± 1.77 ms         | 16.68 ± 2.08 ms    | 23.8 ms      | 50.4 ms       | ≤ 8 ms (criterion 7)   | PASS    |
| `yb event window_focused` | 4.28 ± 1.88 ms         | 16.60 ± 2.07 ms    | 22.7 ms      | 27.5 ms       | ≤ 7 ms (criterion 8)   | PASS    |
| `yb float` (55 + 1 calls) | 4.48 ± 0.75 ms         | —                  | —            | ~30–35 ms     | ≤ 10 ms (criterion 9)  | PASS    |
| `yb move N --stay`        | pending owner approval | —                  | —            | ~100–150 ms   | ≤ 35 ms (criterion 10) | PENDING |

- Criterion 9 check: `is-floating` verified unchanged (`false` before and after 55 timed calls + 1 restore call).
- Criterion 10 (`yb move N --stay`) moves a window on the live desktop and waits for the owner's approval before
  running (`mise run bench -- --move <window_id> <space_a> <space_b>`).
- Real `~/.local/state/dots/` was verified unchanged before and after the run.
