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

1. **State folder.** `Ctx::state_dir` returns `$XDG_STATE_HOME/yb`, else `$HOME/.local/state/yb`. Every user
   (`yb.log`, `tiling.log`, `border`, `yabai-bin`, `yabai-sudoers.sha256`, `yb-spaces.lock`) follows it.
2. **One-time migration.** When the new state folder lacks them and the old one has them, yb copies `yabai-bin`,
   `border` and `yabai-sudoers.sha256` from `~/.local/state/dots/`. Copy only: the old files stay. Logs start fresh.
   The old path appears in this migration code only, marked for removal in a later release. _(This is the one place
   the old dots path may appear in code; goal 2 applies once the migration is removed.)_
3. **Config file.** `$XDG_CONFIG_HOME/yb/config.toml`, else `$HOME/.config/yb/config.toml`. Optional; a missing file
   means defaults, a malformed one is a `yb.log` line and defaults (never a panic). Keys for now: the `borders` path
   and the browser bundle id override. Precedence: environment variable, then config file, then built-in default.
   Parsing and precedence live in `yb-core` (pure: input is the file text and the env snapshot); reading the file
   lives in `yb`.
4. **Variables.** Every `DOTS_*` key in `crates/yb/src/env.rs` becomes `YB_*` with the rest of the name kept
   (`DOTS_YABAI` → `YB_YABAI`, …), except the two that are also settings, which follow the naming rule:
   `DOTS_BORDERS` → `YB_BORDERS_BIN` (`borders.bin`), `DOTS_BROWSER_ID` → `YB_BROWSER_ID` (`browser.id`). Test hooks
   stay environment-only.
5. **Which yabai.** A new read-only command prints the yabai binary the agent should run (the `yabai-bin` choice, else
   the default), so dots' LaunchAgent can `exec "$(yb <command>)"` without reading yb's files. Add it to
   `yb.usage.kdl` and regenerate `docs/usage.md`.
6. **Names in help and comments.** `yb tui` and `yb bar` help no longer name `config/tuis.toml` or `config/swiftbar`;
   `yb log`'s help names the new state path; code comments stop citing dots' `config/bin/yb`.
7. **Behaviour suite.** Copy dots' `test/integration/bin/yb.spec.ts` and `support/fake-yabai.ts`, and the parts of
   `support/paths.ts` they use (`scriptPath`, `findRealBin`, `realUsageDir`), into `crates/yb/tests/acceptance/`.
   Rename the variables the suite sets to `YB_*` and its state paths to `~/.local/state/yb`. Drop the three tests that
   read dots' `config/borders/bordersrc` and `config/yabai/yabairc` (they move to dots). `scripts/accept.sh` runs the
   suite from there, with no dots worktree; pin `bun` in `mise.toml` (and `mise.lock`).
   The suite becomes a step of `mise run gate`, so CI runs it on every PR. It runs on macOS only (it assumes macOS
   tools) and is skipped on Linux; the macOS CI job needs `bun` and the real `usage` binary. `mise run accept` either
   becomes an alias of that step or goes away, so the check exists in one place (`AGENTS.md`). Update the gate's
   step list in `AGENTS.md`.
8. **Docs.** The yb parts of dots' `docs/TILING.md` move into this repository's docs. Rule: text about what yb does
   (its commands, `yb`'s own setup such as `yb use` and `yb sa`, its troubleshooting) moves; text about how dots wires
   it (Karabiner, `yabairc`, SwiftBar, the LaunchAgent, bootstrap) stays in dots.
9. **AGENTS.md.** The AppleScript rule refers to this repository's suite, not dots' `config/bin/yb`; behaviour parity
   becomes "the suite lives here and changes with yb's behaviour"; the no-touch list names `~/.local/state/yb/*`
   (and keeps `~/.local/state/dots/*` until the migration is removed); `mise run accept` no longer mentions dots.
10. **Release.** A major release (v2.0.0): ADR 0001 stabilised the CLI and file formats at v1.0.0, and this moves
    the state folder and renames the variables. The commit that does so carries `feat!` and a `BREAKING CHANGE:`
    footer. The old `DOTS_*` names are not read as a fallback: only dots' tests set them, and reading them would keep
    a dots name in yb. _(Call made from ADR 0001.)_

### dots PR (after the yb release)

Made in its own clone or worktree, never by switching `~/.local/share/dots`' branch.

1. Bump the Brewfile tag to the new yb release.
2. The LaunchAgent runs `exec "$("$HOME/.local/bin/yb" <command> 2>/dev/null || echo /opt/homebrew/bin/yabai)"`.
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

## Left to the builder

- The new command's name (`yb which` is a suggestion) and output format.
- Config key names, and whether the config parser is `toml` or a minimal parser (check `cargo deny` and the
  dependency policy).
- Exactly which `TILING.md` sections move, following the rule in step 8, and where they land in yb's docs.
- Whether a dots helper stays needed in the copied `paths.ts` (for example `realUsageDir` if the Rust yb no longer
  needs `usage` on `PATH`).
- Commit split and order within the yb PR.
