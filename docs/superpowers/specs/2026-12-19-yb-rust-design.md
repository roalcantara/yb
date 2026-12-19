# `yb` in Rust: the fn layer without a shell, a `jq` or `usage`

Date: 2026-12-19 · Repository: `roalcantara/yb` (new, `~/Work/yb`) · Cutover: a dots branch · Size: a project

Origin: dots commit `e4bfc93f`, `docs/superpowers/specs/2026-12-19-yb-rust-design.md`. This copy is the working spec of
this repository. It adds the phase 0 result, the owner's revision of criterion 8, the approaches weighed, what reading
the suite showed, and the cutover as the last phase (see [Changes from the dots spec](#changes-from-the-dots-spec)).
Paths `config/…` and `test/…` below are in the dots repository.

## Intent

`yb` (dots `config/bin/yb`, ~900 lines of zsh) is what every fn key and every yabai signal runs (dots
`docs/TILING.md`). Rewrite it as one native Rust binary with the same command line, files and behaviour,
so that:

1. **Keys feel instant.** Today a key costs 30–150 ms, almost all of it starting processes (zsh, `usage`, one
   `yabai -m` and one `jq` per query, `date`, `stat`).
2. **Nothing outside the binary can change its behaviour.** On 2026-12-18 a Homebrew upgrade of `usage` (7.6.1) left
   `usage` as yabai's parent process, macOS refused yabai's Accessibility grant, and tiling silently stopped. `yb`'s
   dependencies become crates pinned in `Cargo.lock`, updated only on purpose.

Out of scope: changing what any key does, the other 16 `usage` scripts in `config/bin` (a separate "R1" runner may
cover them), and the window manager itself (a spike of yabai without the scripting addition is planned; see Risks).

## Baseline (measured 2026-12-19, macOS 27.3, yabai fork live, mean of 20 runs)

| Call                                                                                                           | Today                                            |
| -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| `yb border` (yabai runs it on 3 signals per focus change)                                                      | 50.4 ms                                          |
| `yb event window_focused` (trace signal)                                                                       | 27.5 ms                                          |
| One-call keys (`focus`, `float`, `balance`…), incl. the closing trace                                          | ~30–35 ms                                        |
| `yb move N` (fn + ⇧ 1…0): ~10 yabai calls, ~6 `jq`                                                             | ~100–150 ms plus the wait for the window to land |
| Building blocks: `yabai -m query` 6–8 ms · `jq` ~7 ms · zsh start ~5 ms · `usage` ~3–5 ms · `osascript` ~32 ms |                                                  |

After the zsh quick wins (dots commit `759f8220`), measured the same day: `yb border` 23.8 ms, `yb event
window_focused` 22.7 ms. Every speed result is reported against both baselines.

### Phase 0 result (2026-12-19): go

A 38-line Rust client sending `query --windows --window` over the socket ran **4.3 ± 2.0 ms and 4.1 ± 1.9 ms** (two
runs, `hyperfine -N --warmup 5 --runs 50`) against 7.0 / 6.3 ms for `yabai -m`. Its output matched `yabai -m` byte for
byte, failures included. An empty Rust binary starts in 1.3 ms; the rest, and the variance, is yabai answering after
idle (0.85 ms median back to back, 2.7–4.2 ms after 50–300 ms idle), which no client can avoid. The owner chose go and
relaxed criterion 8 to 7 ms. Details: [the spike record](../spikes/2026-12-19-phase0-socket-spike.md).

## Approaches

- **Port by test group, the dots suite as the oracle (chosen).** Skeleton and transports first, then one suite group
  at a time in the order of phase 2, re-running the suite after each. Every step ends checkable.
- **Port everything, then run the suite.** Rejected: nothing is checkable for most of the work, and drift is found
  late and all at once.
- **Strangler: the Rust binary hands unported commands to the zsh script.** Rejected: it pays only if the binary goes
  live early, and the cutover comes last by design.

## What the suite does and does not check

Read from `test/integration/bin/yb.spec.ts` at `e4bfc93f` (112 tests):

- It always points `DOTS_YABAI` at a recording stub, so it drives only the process transport. The socket transport is
  proven by the fake-socket unit test (criterion 2) and the live runs (criterion 5).
- Its `osascript` stub dispatches on the script's text (`*"is running"*`, `*tui-preflight*`, `*"make new tab"*`…).
  AppleScript passed to `osascript` is ported verbatim, character for character.
- It puts the real `usage` and `jq` on `PATH`, so it cannot catch a run-time dependency on either; criterion 5
  (`PATH=/usr/bin:/bin`) does.
- One test reads dots' `config/yabai/yabairc`, so the suite runs from a dots checkout, never from this repository.

## Design

### Repository and delivery

- A new repository `roalcantara/yb` (`~/Work/yb`), modelled on **xcheck** (`~/Work/xcheck`, `roalcantara/xcheck`):
  the owner's Rust CLI that already ships through the Brewfile. Take from it:
  - the workspace shape: a pure library crate (`crates/yb-core`: yabai messages and replies, the colour and
    placement rules, trace formats; no I/O) and a binary crate (`crates/yb`: `cli.rs`, `commands/<group>.rs`, the
    transports);
  - `Cargo.toml`'s workspace lints (`unsafe_code = "forbid"`, clippy `pedantic`, `unwrap_used`/`expect_used`,
    `print_stdout`/`print_stderr` warnings) and its release profile (`lto = "fat"`, `codegen-units = 1`,
    `panic = "abort"`, `strip`);
  - `rust-toolchain.toml` as the one Rust pin, `mise.toml` + `mise.lock` for tools, `hk.pkl`, `deny.toml`,
    `rustfmt.toml`, `clippy.toml`, `AGENTS.md`/`CLAUDE.md`, `docs/adr/`, tracked `docs/superpowers/`;
  - CI (`.github/workflows/ci.yml`: full checks, macOS checks, MSRV, install from source, build and try each
    archive, a `ready` gate) and the release flow of its ADR 0001, as `/setup:ci-cd-rust` generates them.

  Leave out what `yb` does not need: the code-graph tools (`tools/graph`, `graphify-out`), `DESIGN.md`/brand assets,
  JSON Schema docs. `yb` is macOS-only: the Linux job builds and runs `yb-core`'s tests; everything else runs on the
  macOS job.
- dots installs it from the Brewfile the same way: `cargo "yb", source: "https://github.com/roalcantara/yb?tag=vX.Y.Z"`.
- The binary must answer at `~/.local/bin/yb`, the path Karabiner (`config/karabiner/src/build.ts`) and
  `config/yabai/yabairc` call. How it gets there (link from `~/.cargo/bin`, or bootstrap) is decided in the plan.

### The command line: unchanged

Every command, argument, choice, default and flag of the `#USAGE` block in `config/bin/yb` keeps its spelling and
meaning (36 commands: `space`, `move [--stay]`, `focus`, `swap`, `send-display`, `screen`, `border`, `split`, `arrange`,
`layout`, `float`, `pin`, `zoom`, `scratchpad [--send]`, `resize`, `balance`, `rotate`, `close`, `app`,
`browser [--window]`, `term`, `quick`, `nvim`, `system`, `hotkeys`, `notes`,
`tui <name> --command … [--width 875] [--height 600] [--pause]`, `log [-f]`, `event`, `bar [--svg]`, `spaces`, `sa`,
`update`, `use <bin>`, `run`, `load-sa`). Parsing uses **`usage-rs`** with `#[derive(Cli)]`, as xcheck's
`crates/xc/src/cli.rs` does: the same spec model as today's `#USAGE` block, a `yb.usage.kdl` and `docs/usage.md`
generated from it, and the library pinned in `Cargo.lock`, so a Homebrew update of the `usage` CLI cannot change
`yb`. Invalid input exits non-zero before any yabai call, as `usage` does today.

`yb completion zsh` (usage-rs's built-in `completion`, as `xc completion`) prints the zsh completion; dots commits it
as `config/zsh/opt/completions/_yb`, and `mise run zsh:completions:usage` stops generating `_yb`. Completing a word
must not need the `usage` CLI.

### Talking to yabai

A `Yabai` trait with two transports, choosing the same message (the argument list after `-m`) either way:

- **Socket (default):** the client protocol yabai's own `yabai -m` uses, on `/tmp/yabai_$USER.socket`. Read the
  protocol from the source of the yabai build in use (`client_send_message` / the message format in `src/yabai.c` and
  `src/message.c` of AhsanFazal/yabai `ad8d5ad`, and asmvik/yabai upstream). Do not guess it. Phase 0 read it; it is
  written down in [the spike record](../spikes/2026-12-19-phase0-socket-spike.md#protocol-read-from-source).
- **Process:** spawn `<bin> -m <args…>`. Used when `DOTS_YABAI` is set (the test stub) and as the fallback when the
  socket cannot be reached.
- _Builder's call:_ fall back only when connecting to the socket fails. Once a message is sent, a broken reply is a
  failure (logged, non-zero exit), never a retry through the process: a retried `window --close` or `space --focus
  recent` would act twice.

The binary is the one today's `yb` picks: `DOTS_YABAI`, else the path in `~/.local/state/dots/yabai-bin`, else
`/opt/homebrew/bin/yabai`.

JSON is parsed in-process (`serde_json`): no `jq`.

### Everything else: same files, same environment

- **Files:** `~/.local/state/dots/yb.log` (failures, `YYYY-MM-DD HH:MM:SS yb <args>: <message>`),
  `tiling.log` (the trace, kept under ~512 KB as today), `border`, `yabai-bin`, `yabai-sudoers.sha256`,
  `yb-spaces.lock`. Same paths, same line formats.
- **Environment it honours:** `DOTS_YABAI`, `DOTS_SUDO`, `DOTS_VISUDO`, `DOTS_SUDOERS`, `DOTS_CSRUTIL`, `DOTS_NVRAM`,
  `DOTS_BORDERS`, `DOTS_RESVG`, `DOTS_BROWSER_ID`, `DOTS_DISPLAYS_JSON`, `DOTS_SPACES_WAIT`, `YB_KEY`,
  `YB_TRACE_WHERE`, `YB_WAIT_STEPS`, `YB_TUI_SETTLE`, `YB_TUI_LAUNCH_WAIT`, `YABAI_WINDOW_ID`; and it sets `YB_TUI`
  for the TUI's shell, as today.
- **External programs** (`osascript`, `open`, `sudo`, `visudo`, `csrutil`, `nvram`, `resvg`, `borders`, `pgrep`)
  are resolved through `PATH` or their `DOTS_*` override, never by absolute path, so the tests can stub them.
- **Time, file size, directories:** in-process (`time`/`jiff`, `std::fs`): no `date`, `stat`, `mkdir` processes.

### Module shape (a suggestion, not a contract)

`yb-core`: messages, reply parsing, colour and placement rules, trace line formats (unit-tested, no I/O).
`yb`: `cli` (usage-rs) · `yabai` (trait, socket, process) · `commands/` (one module per group: spaces, windows,
layout, apps, tui, bar, sa) · `trace` (yb.log, tiling.log) · `border`.

## Acceptance criteria

The work is done when all of these hold. Each names how it is checked.

### Behaviour

1. **The existing suite passes unchanged.** From dots: `XC_YB=<path to the Rust yb> bun test
   test/integration/bin/yb.spec.ts` passes every test (112 at `e4bfc93f`, plus any added on `main` since), with the
   spec file unmodified. A test that asserts wording only `usage` produced is listed in the pull request and changed
   only with the owner's approval.
2. **Same yabai messages.** For every command, the argument lists sent to yabai equal today's (the suite's stub
   records them); the socket transport sends the same lists (a unit test with a fake socket server proves it).
3. **Invalid input:** every out-of-range choice, unknown command and missing required argument exits non-zero and
   sends nothing to yabai (covered by the suite's "rejects …" tests, plus one Rust test per argument kind).
4. **Failures are logged as today:** a failing yabai message appends `… yb <args>: yabai -m <message> exited <rc>`
   to `yb.log` and exits with that code; the suite's "failures" and "yb tracing" groups pass.
5. **No runtime dependency outside the binary for window commands:** with `PATH=/usr/bin:/bin` (no `jq`, `usage`,
   zsh in Homebrew), `yb focus west`, `yb move 3`, `yb border` and `yb event window_focused` work against live yabai.
6. **Socket fallback:** with the socket missing, commands fall back to spawning yabai and still succeed (Rust test).

### Speed (live yabai, macOS 27.3, `hyperfine --warmup 5 --runs 50`, reported in the pull request next to the baseline)

7. `yb border` ≤ 8 ms mean (baseline 50.4 ms).
8. `yb event window_focused` ≤ 7 ms mean (baselines 27.5 ms and 22.7 ms). Revised from 6 ms after phase 0: yabai's
   own reply after idle is 2.7–4.2 ms, which left too little margin.
9. `yb float` twice in a row (a pair that leaves the window as it was) ≤ 10 ms mean per call.
10. `yb move N --stay` between two spaces on the same screen ≤ 100 ms mean, measured by `mise run bench` with a 0.3 s
    settle before each run. (Owner's decision, 2026-12-19: was ≤ 35 ms not counting polling, which no client can meet;
    see [the benchmarks](../../benchmarks.md#why-yb-move-needed-a-new-criterion-10).)
11. A benchmark task in the new repository (`mise run bench`) reproduces 7–10.

If the phase-0 spike (below) finds a socket query slower than 4 ms, stop and revise 7–10 with the owner before
porting.

### Quality

12. The repository follows xcheck's layout and gates: workspace lints as in xcheck's `Cargo.toml`,
    `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test` (or nextest) and `cargo deny`
    pass in CI; release archives are built and run on each pull request (the `/setup:ci-cd-rust` pipeline).
13. `yb completion zsh` works with no `usage` CLI on `PATH`, and its output completes every command and choice
    of the spec (a test compares the completion's candidates with `yb.usage.kdl`).
14. No `unwrap`/`expect` on I/O or yabai replies in non-test code: every failure becomes a `yb.log` line and an exit
    code.

### Cutover in dots (a separate branch, after 1–14)

15. The Brewfile installs the tagged release; `~/.local/bin/yb` resolves to it; Karabiner and yabairc need no change.
16. `config/bin/yb` is removed, `config/zsh/opt/completions/_yb` comes from `yb completion zsh`, `config/bin/README.md`
    and `docs/TILING.md` describe the new `yb`, and `test/integration/bin/yb.spec.ts` runs against the installed
    binary by default.
17. dots' quality gate passes: `mise run test:specs`, `hk check --all`, `mise doctor project`.
18. Rollback is one documented step: relink `~/.local/bin/yb` to the zsh script (kept in git history), written in
    `docs/TILING.md`.
19. **It works as planned in this environment**, checked live after the switch and written down in the dots pull
    request: every fn key in a written checklist (one per `yb` command Karabiner binds) does what it did, the yabai
    signals run the new binary (`yb border` recolours on zoom, `tiling.log` gets `[yabai] [window_focused] …` lines),
    a forced failure lands in `yb.log`, `yb <Tab>` completes in a new zsh, and criteria 7–10 are re-measured against
    the installed binary.

## Phases

0. **Spike (go/no-go), done:** a ~30-line Rust client that sends `query --windows --window` over the socket; time it
   with `hyperfine` against `yabai -m query --windows --window` (6–8 ms today). Go if the socket is ≤ 4 ms. Result:
   4.1–4.3 ms; the owner chose go (see Phase 0 result).
1. Repository from xcheck's skeleton and `/setup:ci-cd-rust`; `cli` (usage-rs) with every command parsed; `yabai`
   trait with both transports.
2. Port by test group, running the dots suite with `XC_YB` after each: spaces → windows → layout → apps/browser/term →
   tui → bar → sa/use/run/load-sa → tracing/border/move.
3. Benchmarks (7–11) and the quality gates (12–14), on this repository's own branch and pull request.
4. **Release and cutover, the last phase (15–19).** In order, each pause waiting for the owner's word:
   1. _Pause:_ the owner allows creating `roalcantara/yb` on GitHub, pushing, and tagging the first release.
   2. Release `vX.Y.Z` through the release flow of phase 1; its CI builds and tries the archives.
   3. A dots branch (in its own worktree, never the shared checkout): the Brewfile line for the tagged release, the
      `~/.local/bin/yb` link, the removal of `config/bin/yb`, the committed completion, the docs (15–18).
   4. _Pause:_ the owner allows replacing the live `~/.local/bin/yb`, the one Karabiner and yabai call.
   5. Install from the Brewfile, switch the link, and run the live checks of criterion 19. If any fails, roll back
      (criterion 18) and report.

## Coordination with work in progress

- **Quick wins in zsh `yb` (this session, 2026-12-19):** a lighter closing trace and fewer `yb border` runs change
  `config/bin/yb` and may add or change tests in `yb.spec.ts`. The Rust port follows whatever `main` holds: the
  suite is the contract, so re-run criterion 1 against the latest `main` before the cutover.
- **The yabai agent fix** (branch `fix/yabai-agent-responsible-process`): the LaunchAgent now execs yabai from
  `/bin/sh`, not `yb run`. `yb run` keeps working, but nothing should start yabai through it under launchd again.

## Risks

| Risk                                                                           | Mitigation                                                                                                                              |
| ------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------- |
| The socket protocol differs between yabai builds                               | Read it from the source of the build in use; the process transport is the fallback; criterion 6                                         |
| Most time is yabai itself, not process starts                                  | Phase 0 measures it before any porting                                                                                                  |
| The window manager changes (yabai without the scripting addition, or Amethyst) | The port keeps yabai behind the `Yabai` trait; the spike's outcome may drop `sa`/`load-sa`/`spaces` features, which the suite will show |
| Behaviour drift during the port                                                | The unchanged dots suite (criterion 1) is the contract                                                                                  |
| `osascript` keys stay slow (~32 ms each)                                       | Accepted: out of scope; a later change could use Apple Events natively                                                                  |

## Changes from the dots spec

- Phase 0 ran; its result and the owner's go are recorded above.
- Criterion 8: ≤ 7 ms, was ≤ 6 ms (owner's decision after phase 0).
- Criterion 1 counts 112 tests, the suite at `e4bfc93f`.
- Added: the post-quick-win baselines, Approaches, what the suite does and does not check, criterion 19, and phase 4
  (release and cutover as the plan's last phase, with two owner pauses). The dots spec put the cutover on a later
  branch; the owner asked for it as the final step of this plan.

## Builder's calls (made while writing this copy)

- Socket fallback only on a failed connect (see Talking to yabai).
- The dots suite (criterion 1) runs locally from a detached dots worktree, not in this repository's CI: CI has no
  dots checkout. The pull request of each phase records the suite's pass count.
- `yb --version` prints the release version (`YB_VERSION`, as xcheck's `XC_VERSION`), not the zsh script's `0.2.0`;
  no test asserts it.
- usage-rs 7.6 supports `choices(…)` and `default = …` in its derive, which every `#USAGE` argument needs; phase 1
  proves rejection of each argument kind with its own test (criterion 3), since usage is lax unless told otherwise.
  A parse failure exits 2 (usage-rs, as `xc`); criterion 3 asks only for non-zero.

Added while writing the plan (2026-12-19), so that the plan decides no architecture of its own:

- **Processes that stay processes.** Besides the external programs listed under Design, these macOS tools stay
  processes, resolved through `PATH` (all live in `/usr/bin`, so criterion 5 holds): `sips` (PNG dpi), `plutil`
  (LaunchServices plist), `system_profiler` (built-in display), `tail` (`yb log`), `id` (`id -un`/`id -u` fallbacks).
  Everything else today's script starts (`jq`, `date`, `stat`, `mkdir`, `shasum`, `mktemp`, `base64`, `cut`, `head`,
  `tr`, `mv`, `rm`) is done in-process.
- **Absolute paths kept from today:** `/bin/zsh -lc` in the TUI line, `/opt/homebrew/bin/resvg` as `DOTS_RESVG`'s
  default, `$HOME/.local/share/janky-borders/bin/borders` as `DOTS_BORDERS`'s default, `/opt/homebrew/bin/yabai` as
  the last yabai fallback.
- **Crates beyond the Design's:** `sha2` (sudoers hash), `base64` (bar PNG), `tempfile` (a run-time dependency of `yb`:
  sudoers rule and bar images), `rustix` with `process` (`kill -0` for the border's pid: `unsafe_code` is forbidden, so
  no `libc`). The spaces lock uses `std::fs::File::try_lock` (stable since Rust 1.89), polled every 100 ms up to 30 s,
  as today's `zsystem flock -t 30`.
- **Transport details:** a spawn failure of the process transport is exit 127 with `yb: cannot run <bin>: <err>` on
  stderr; a socket reply that is empty is success with no output, as yabai's own client.
- **Port order:** `border` is ported with the layout group, not last: `zoom` calls it. Otherwise phase 2's order holds.
- **Delivery to `~/.local/bin/yb`:** the Brewfile's `cargo` line installs to `$CARGO_HOME/bin/yb`; a dots bootstrap task
  `.mise/tasks/bootstrap/yabai/yb-link.sh`, modelled on `bootstrap/gopass/pass-link.sh`, links `~/.local/bin/yb` to it.
- **Release archives:** macOS arm64 and x86-64 only; the Linux job runs `yb-core`'s tests and builds no archive.
- **Benchmarks never touch the live state:** `mise run bench` runs with a temporary `HOME` whose `yabai-bin` names the
  live build, `DOTS_BORDERS=/usr/bin/true` (the border logic runs; the live `borders` is never messaged), the socket
  transport. Criterion 9 runs `hyperfine --warmup 5 --runs 50` (55 calls) and one more `yb float`, then checks the
  window's `is-floating` equals its value before. Criterion 10 restores the window before each run with hyperfine's
  `--prepare` (not timed), then waits 0.3 s so each move does not queue behind the previous one's animation; the
  mean of all runs is the result.
- **Live checks that move windows are the owner's:** criterion 5's `yb focus west` and `yb move 3`, and criterion 10's
  benchmark, run only after the owner says yes. `yb border` and `yb event window_focused` (read-only, temporary `HOME`)
  run without asking.
- **Where the work happens:** phases 1–3 in `~/Work/yb` itself on branch `feat/yb-rust`, never in a worktree of this
  repository. dots is touched only through its own worktrees: `~/.local/share/dots-yb-acceptance` (detached at
  `e4bfc93f`, for criterion 1) and, in phase 4, `~/.local/share/dots-yb-cutover`.

## Left to the builder

- How `yb` reaches `~/.local/bin/yb` (link from `~/.cargo/bin` or a bootstrap step), as the dots spec already said.
- Module layout inside each crate, crate versions, the plan's task granularity.
- Whether `yb-core` gets snapshot tests; xcheck's insta snapshots of output are not required (the dots suite covers
  output).
