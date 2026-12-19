# yb stands alone: no knowledge of dots

Status: approved, 2026-12-19. Tracked in `TODO.yaml`.

## Intent

yb started as dots' `config/bin/yb` and is now its own project (`roalcantara/yb`), but it still lives inside dots'
world: it keeps its state in `~/.local/state/dots/`, reads `DOTS_*` variables, names dots' files in its help, and its
behaviour suite lives in dots. dots, in turn, reads yb's internal state file to start yabai. The two projects are
coupled both ways.

The goal is a clean split of artifacts and responsibilities: **yb knows nothing about dots**, and dots only configures
and calls yb through yb's public interface (its commands and its config file). This comes before the feedback work
(`docs/superpowers/specs/2026-12-19-yb-feedback-design.md`), which needs the behaviour suite in this repository.

## Goals

1. yb keeps its own state in `~/.local/state/yb/` and its own settings in `~/.config/yb/config.toml`.
2. No `DOTS_` name, dots path or dots file reference remains in yb's code, help, docs or rules.
3. yb's behaviour suite lives and runs in this repository, and changes with yb's behaviour.
4. dots reaches yb only through yb's commands and config file, never yb's state files.
5. The live machine keeps working through the switch: the running yabai LaunchAgent is not broken by installing the
   new yb before the dots PR lands.

## Non-goals

- A Homebrew formula or tap: dots keeps building yb with `cargo "yb", source: "…?tag=vX"` (future work).
- Moving the SwiftBar plugin (`config/swiftbar/plugins/spaces.sh`) or any other dots wiring that calls yb.
- Changing yb's behaviour beyond names and paths; the feedback work is separate.
- Carrying old logs over.
- Making the border colours configurable: yb keeps its hard-coded gradient and hidden colour, so dots'
  `yb-config.spec.ts` still compares `bordersrc` with yb's values. Accepted for now; future work in `TODO.yaml`.

## Anti-goals

- yb learning a new dots name or path while removing the old ones (for example a default that points into dots'
  checkout).
- Deleting or rewriting anything under `~/.local/state/dots/` (the no-touch list).
- dots reading `~/.local/state/yb/*` directly: that recreates the coupling with a new path.

## Constraints

- Repository rules in `AGENTS.md`: `yb-core` stays pure (no I/O, no `std::env`); no panics on I/O; scoped `#[expect]`
  only; Conventional Commits; agents never merge or tag.
- The no-touch list: never modify `~/.local/bin/yb`, the running `yabai`, the `dev.mise.yabai` LaunchAgent or
  `~/.local/state/dots/*` during development; tests and live checks use a temporary `HOME`; never switch the branch
  of `~/.local/share/dots`.
- dots' yabai LaunchAgent (`config/mise/conf.d/macos.toml`) runs
  `exec "$(cat "$HOME/.local/state/dots/yabai-bin" 2>/dev/null || echo /opt/homebrew/bin/yabai)"` from a plain `sh`,
  because macOS checks Accessibility against the process launchd started, so yabai must become that process.
- The suite today runs from a detached dots worktree pinned at `e4bfc93f` (`scripts/accept.sh`); `yb.spec.ts` is
  unchanged since then, only `support/paths.ts` changed.

## Approaches considered

|   | Approach                                                     | Trade-off                                                                             |
| - | ------------------------------------------------------------ | ------------------------------------------------------------------------------------- |
| 1 | Only move the suite; keep `~/.local/state/dots` and `DOTS_*` | Smallest change, but yb still knows dots, so the coupling stays                       |
| 2 | **Full split in yb, then a matching dots PR (picked)**       | Two PRs and a release between them; ends the coupling both ways                       |
| 3 | Full split plus a Homebrew formula                           | Also frees dots from bumping a tag per release, but adds tap and CI work; future work |

## Conventions

Loosely after mise, only where it costs nothing now:

- A setting's environment variable is `YB_` plus its config key in upper case with dots as underscores:
  `borders.bin` (`[borders] bin`) is `YB_BORDERS_BIN`, `browser.id` is `YB_BROWSER_ID`.
- Precedence: environment variable, then config file, then built-in default.
- No directory overrides (`YB_CONFIG_DIR`, `YB_STATE_DIR`) in this work; tests keep using a temporary `HOME`.
- Everything that can stay hard-coded does (the border colours, timings).

## Design

### yb PR

1. **State folder.** One helper resolves `$XDG_STATE_HOME/yb`, else `$HOME/.local/state/yb`, else (no `HOME`) the
   relative `.local/state/yb`; an empty variable counts as unset. `Ctx::state_dir` and the yabai binary lookup
   (`resolve_bin`, which reads `yabai-bin`) both use it. Every state file (`yb.log`, `tiling.log`, `border`,
   `yabai-bin`, `yabai-sudoers.sha256`, `yb-spaces.lock`) follows it.
2. **One-time migration.** At startup, before anything writes state, if the new state folder does **not exist** and
   `$HOME/.local/state/dots/` does, yb creates the new folder and copies whichever of `yabai-bin`, `border` and
   `yabai-sudoers.sha256` exist there. Once the new folder exists it never runs again: copying file by file would
   bring back a `yabai-bin` that `yb use brew` deleted. Copy only: the old files stay. Logs start fresh. Failures are
   ignored (best effort, never a panic).
   The old path appears in this migration code only, marked for removal in a later release. _(This is the one place
   the old dots path may appear in code; goal 2 applies once the migration is removed.)_
3. **Config file.** `$XDG_CONFIG_HOME/yb/config.toml`, else `$HOME/.config/yb/config.toml`. Optional; a missing file
   means defaults with no log line; an unreadable or malformed one means defaults plus exactly one `yb.log` line
   `config: <path>: <parser message>` per run (never a panic, no change to exit codes). Keys: `[borders] bin` (the
   `borders` executable) and `[browser] id` (the default browser's bundle id). Unknown keys and tables are ignored, so
   an older yb reads a newer file. Parsed with the `toml` crate (default features off, `parse` and `serde` on).
   Precedence per key: non-empty environment variable, then config file, then built-in default. Parsing and
   precedence live in `yb-core` (pure: input is the file text and the values); reading the file lives in `yb`.
4. **Variables.** Every `DOTS_*` key in `crates/yb/src/env.rs` becomes `YB_*` with the rest of the name kept
   (`DOTS_YABAI` → `YB_YABAI`, …), except the two that are also settings, which follow the naming rule:
   `DOTS_BORDERS` → `YB_BORDERS_BIN` (`borders.bin`), `DOTS_BROWSER_ID` → `YB_BROWSER_ID` (`browser.id`). Test hooks
   stay environment-only.
5. **Which yabai.** A new read-only command, `yb which`, prints the yabai binary `yb run` starts (the `yabai-bin`
   choice, else `/opt/homebrew/bin/yabai`) and a newline, exits 0, needs no running yabai, and writes no log or trace
   line. Help: `Print the yabai binary yb run starts (yb use's choice, else Homebrew's)`. dots' LaunchAgent runs
   `exec "$(yb which)"` instead of reading yb's files. Add it to `yb.usage.kdl` and regenerate `docs/usage.md`.
6. **Names in help and comments.** Exact help: `tui` = `Open a TUI in a floating Ghostty window centred on the
   focused screen`, its `NAME` = `The TUI's name (the window is titled tui:<name>)`; `bar` = `Print the space strip
   for a SwiftBar plugin`; `log` = `Show the tiling trace (~/.local/state/yb/tiling.log): keys, yb calls, yabai
   events`. Code comments stop citing dots' `config/bin/yb`.
7. **Behaviour suite.** Copy dots' `test/integration/bin/yb.spec.ts` and `support/fake-yabai.ts`, and the parts of
   `support/paths.ts` they use (`scriptPath`, `findRealBin`, `realUsageDir`), into `crates/yb/tests/acceptance/`.
   Rename the variables the suite sets to `YB_*` and its state paths to `~/.local/state/yb`. Drop the three tests that
   read dots' `config/borders/bordersrc` and `config/yabai/yabairc` (they move to dots). `scripts/accept.sh` runs the
   suite from there, with no dots worktree; pin `bun` in `mise.toml` (and `mise.lock`). The suite finds the binary
   through `YB_BIN`, else `target/release/yb`. Source: dots commit `e4bfc93f` (the suite is unchanged since then),
   read with `git -C ~/.local/share/dots show e4bfc93f:<path>`.
   The suite becomes a step of `mise run gate`, so CI runs it on every PR. It runs on macOS only (it assumes macOS
   tools) and is skipped on Linux; it runs right after `cargo build --release`. The macOS CI job needs `bun`, `jq` and
   the real `usage` binary (pin any the runner lacks in `mise.toml`). `scripts/accept.sh` is the one place the suite
   is invoked; `mise run accept` and the gate both call it. Update the gate's step list in `AGENTS.md`.
8. **Docs.** The yb parts of dots' `docs/TILING.md` move into a new `docs/guide.md`, linked from `README.md`, which
   also documents `config.toml` (keys, variables, precedence). Rule: text about what yb does
   (its commands, `yb`'s own setup such as `yb use` and `yb sa`, its troubleshooting) moves; text about how dots wires
   it (Karabiner, `yabairc`, SwiftBar, the LaunchAgent, bootstrap) stays in dots.
9. **AGENTS.md.** The AppleScript rule refers to this repository's suite, not dots' `config/bin/yb`; behaviour parity
   becomes "the suite lives here and changes with yb's behaviour"; the no-touch list names `~/.local/state/yb/*`
   (and keeps `~/.local/state/dots/*` until the migration is removed); `mise run accept` no longer mentions dots.
10. **Release.** A major release (v2.0.0): ADR 0001 stabilised the CLI and file formats at v1.0.0, and this moves
    the state folder and renames the variables. The commits that do so carry `feat!` and a `BREAKING CHANGE:`
    footer. The old `DOTS_*` names are not read as a fallback: only dots' tests set them, and reading them would keep
    a dots name in yb. _(Call made from ADR 0001.)_

### dots PR (after the yb release)

Made in its own clone or worktree, never by switching `~/.local/share/dots`' branch.

1. Bump the Brewfile tag to the new yb release.
2. The LaunchAgent runs `exec "$("$HOME/.local/bin/yb" which 2>/dev/null || echo /opt/homebrew/bin/yabai)"`.
3. Remove `test/integration/bin/yb.spec.ts`, `support/fake-yabai.ts` and the yb-only parts of `support/paths.ts`;
   keep the three config-consistency tests in a new `yb-config.spec.ts`.
4. Remove the committed `config/zsh/opt/completions/_yb`; generate it from the installed yb at bootstrap
   (`yb completion zsh`).
5. `docs/TILING.md` keeps the dots wiring and links to yb's docs for the rest.
6. dots code that passes a variable **to yb** uses the `YB_*` name. dots' own variables (for example `DOTS_YABAI` read
   by `.mise/tasks/bootstrap/tiling/checks.sh` for its own checks) stay as they are. _(Call made while writing.)_

### The window between the two PRs

Once the new yb is installed and before the dots PR lands, the LaunchAgent still reads
`~/.local/state/dots/yabai-bin`, which the migration left in place, so yabai keeps starting. Running `yb use` in that
window changes only the new file, so the agent would keep the old choice until the dots PR lands. Land the dots PR
right after the yb release.

## Acceptance criteria (yb PR)

Each criterion is checked by the command or test named; "temp `HOME`" means a fresh temporary directory as `HOME`,
never the real one.

1. **State folder.** With a temp `HOME` and no `XDG_STATE_HOME`, a command that logs (for example a failing yabai
   call under the stub) writes `$HOME/.local/state/yb/yb.log` and creates nothing under `$HOME/.local/state/dots`.
   With `XDG_STATE_HOME=/x`, the folder is `/x/yb`; with it empty, `$HOME/.local/state/yb`; with no `HOME`,
   `.local/state/yb`. `resolve_bin` reads `yabai-bin` from the same folder.
2. **Migration.** With only the old folder holding the three files plus `yb.log` and `tiling.log`, one run leaves the
   new folder holding exactly the three files, byte for byte, and the old folder unchanged. With the new folder
   already present (even without `yabai-bin`), nothing is copied. With only some of the three files, those are copied
   and the folder is created. With no old folder, the new folder is not created by the migration.
3. **Config file.** Missing file: defaults, no log line. File `[borders` (malformed): defaults, exactly one `yb.log`
   line starting with `config:` that names the file path, same exit code as without the file. File with unknown keys
   and tables only: defaults, no log line. For `borders.bin` and `browser.id`: a non-empty variable wins over the
   file, the file wins over the default, an empty variable counts as unset.
4. **Variables.** `rg -n 'DOTS_' crates scripts mise.toml yb.usage.kdl docs/usage.md` prints nothing; every renamed
   variable has a test or suite case that sets it under its `YB_*` name.
5. **`yb which`.** With a temp `HOME` whose `.local/state/yb/yabai-bin` holds `/opt/y/yabai`, `yb which` prints
   exactly `/opt/y/yabai` and a newline and exits 0; with no file, `/opt/homebrew/bin/yabai`; `tiling.log` and
   `yb.log` are not created; it runs with `PATH=/usr/bin:/bin` and no yabai present. `kdl_matches_the_cli` passes and
   `docs/usage.md` lists it.
6. **No dots knowledge.** `rg -n -i 'dots' crates scripts mise.toml yb.usage.kdl docs/usage.md docs/guide.md
   README.md AGENTS.md` prints only: the migration module, the `AGENTS.md` no-touch entry for `~/.local/state/dots`,
   and one migration note in `docs/guide.md`. The help texts are exactly those in step 6.
7. **Suite.** `crates/yb/tests/acceptance/` holds the suite; `mise run accept` ends with `total: 109/109` (the
   112/112 measured on 2026-12-19 against dots, less the three tests that stay in dots); no file there names dots.
8. **Gate and CI.** `mise run gate` runs the suite on macOS and skips it on Linux; `mise run gate` and
   `mise run audit` pass locally; the PR's CI checks (macOS and Linux) pass.
9. **Docs and rules.** `docs/guide.md` exists, is linked from `README.md`, and documents both config keys, their
   variables and the precedence; `AGENTS.md` carries the rule changes in step 9 and the new gate step.
10. **Release.** The branch has `feat!:` commits with `BREAKING CHANGE:` footers for the state folder and the
    variables, so semantic-release computes 2.0.0.
11. **No-touch.** During the work nothing writes to `~/.local/state/dots/*`, `~/.local/bin/yb`, the running yabai or
    the `dev.mise.yabai` LaunchAgent, and `git -C ~/.local/share/dots branch --show-current` prints the same branch
    before and after.

## Left to the builder

- Private names, module internals and test helpers (for example a `paths` module for the folder helper).
- Exactly which `TILING.md` sections move, following the rule in step 8.
- Whether `realUsageDir` stays needed in the copied `paths.ts` (if the Rust yb no longer needs `usage` on `PATH`).
- Commit split and order within the yb PR, as long as criterion 10 holds.
