# yb Standalone (yb side) Implementation Plan

> **For agentic workers:** run this plan with `/wip:run plan=docs/superpowers/plans/2026-12-19-yb-standalone.md`,
> which executes it with superpowers:executing-plans, task by task, inline. Steps use checkbox (`- [ ]`) syntax for
> tracking.

**Goal:** yb keeps no dots names, paths or tests: its own state folder, an optional config file, `YB_*` variables,
`yb which` for dots' LaunchAgent, and its behaviour suite in its own gate.

**Architecture:** As the spec's Design, "yb PR" steps 1–10. One helper resolves the state and config locations; a
one-time migration runs before `Ctx` is built; settings parsing and precedence are pure (`yb-core`), file reading is
in `yb`; the Bun suite moves to `crates/yb/tests/acceptance/` and `scripts/accept.sh` runs it for both
`mise run accept` and `mise run gate` (macOS).

**Tech Stack:** Rust 2024, usage-rs, `toml` (new), `tempfile` (tests), Bun, mise, hk, cargo-deny, semantic-release.

**Spec:** [docs/superpowers/specs/2026-12-19-yb-standalone-design.md](../specs/2026-12-19-yb-standalone-design.md).
Read it whole before Task 1. TODO item: `WPEc` in `TODO.yaml`.

## Authority: the spec decides, the plan executes

- The spec is the only source of architectural decisions: folders, file names and formats, the config keys and
  their precedence, variable names, the new command's name, output and help, help texts, the migration rule, the
  dependency, where the suite lives and how it runs, the release type. This plan copies them and cites the spec's
  Design step (**D1–D10**) or acceptance criterion (**AC1–AC11**).
- Where this plan and the spec disagree, the spec wins: follow the spec and record the plan's error in the commit
  body (`Deviation: …, because …`).
- A decision neither makes (a new dependency, file, format, variable, command or flag; a change to a criterion; a
  change to anything listed under a task's **Interfaces**) is not the implementer's: stop and ask the owner, and
  keep going only on tasks it does not block. Private names, module internals and test helpers are the implementer's
  (spec, "Left to the builder").
- A task is done only when every **Done when** line holds, each shown by the command named, with its output quoted
  in the commit body or the handoff.

## Where to work

- In `~/Work/yb` itself, on branch `feat/standalone` (already created; holds the spec, this plan and `TODO.yaml`).
  No worktree or clone of this repository.
- dots is read only, through `git -C ~/.local/share/dots show <commit>:<path>`. Never edit, check out or switch a
  branch in `~/.local/share/dots`. The dots PR is a separate, later plan (TODO `Xer6`).
- Never push, open a PR, merge, tag or release (`AGENTS.md`). The owner does.

## Skills to use

- `superpowers:executing-plans` (through `/wip:run`); `test-driven-development` for every red-green step;
  `verification-before-completion` before every "done"; `systematic-debugging` for any failure not explained by the
  task at hand.
- `rust-best-practices` while writing Rust; `mise-expert` for `mise.toml`/`mise.lock`; `hk-configure` only if an hk
  step must change (ask first: the spec does not plan one).
- `git-commit` or `commit-check` for Conventional Commit messages; `/wip:handoff` at the end.

## Definition of done for every task

1. Its tests were seen failing before the code, then passing.
2. `mise run gate --fast` passes; from Task 7 on, `mise run accept` still ends with `total: 109/109`.
3. Its **Done when** lines hold, with evidence in the commit body.
4. One commit (two where a task says so), files staged by name (`git add <paths>`, then `git commit`), `hk fix --all`
   run first, Conventional Commit subject in sentence case ≤ 72 chars, body ending with
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Global Constraints

- `yb-core` stays pure (no `std::fs`, `std::process`, `std::net`, `std::env`); the `core-purity` hk step must pass.
- Workspace lints unchanged; no crate- or module-wide `allow`; scoped `#[expect(…, reason = "…")]` only; no `unwrap`
  or `expect` on I/O outside tests.
- AppleScript passed to `osascript` stays character for character (the suite matches its text).
- No-touch (AC11): never write to `~/.local/state/dots/*`, `~/.local/bin/yb`, the running yabai or the
  `dev.mise.yabai` LaunchAgent; every test and live check uses a temporary `HOME`.
- No `YB_CONFIG_DIR` or `YB_STATE_DIR`; border colours and timings stay hard-coded; no fallback read of any `DOTS_*`
  name (spec, Conventions and D10).
- Run tools through mise (`mise x -- …`) when a shell lacks them on `PATH`.

## Review Focus

1. **`yb use brew` after the migration** stays effective: the migration never runs once the new folder exists (D2;
   test in Task 2).
2. **A malformed `config.toml`** changes nothing but the defaults and one log line, and never the exit code (D3, AC3;
   test in Task 4).
3. **A newer `config.toml`** with unknown keys reads as defaults without a log line (D3, AC3; test in Task 4).
4. **`HOME` unset or `XDG_STATE_HOME` empty** falls back as D1 says (AC1; tests in Task 1).
5. **An old folder holding only some files** migrates those and creates the new folder (AC2; test in Task 2).

## Record before starting

- [ ] Run `git -C ~/.local/share/dots branch --show-current` and note the output (AC11 compares it at the end).
- [ ] Run `mise run accept` on the branch tip (still dots-based) and confirm `total: 112/112`. If it differs, stop
      and ask: AC7's 109 assumes 112.

---

### Task 1: yb's own state folder (D1)

**Files:** create a folder helper (suggested `crates/yb/src/paths.rs`); modify `crates/yb/src/env.rs` (`ENV_KEYS`
gains `XDG_STATE_HOME`, `XDG_CONFIG_HOME`), `crates/yb/src/ctx.rs` (`from_parts`), `crates/yb/src/yabai.rs`
(`resolve_bin`), the doc comments naming the old path, and every test building `.local/state/dots` (`trace.rs`,
`ctx.rs`, `commands/spaces_sync.rs`, `yabai/tests.rs`).

**Interfaces:**

- Produces: `state_dir(env: &Env) -> PathBuf` and `config_file(env: &Env) -> PathBuf` (D1, D3 locations).
  `Ctx::state_dir(&self) -> &Path` keeps its signature.

- [ ] **Step 1: Failing tests** for the helper: `XDG_STATE_HOME=/x` → `/x/yb`; `XDG_STATE_HOME=""` with `HOME=/h` →
      `/h/.local/state/yb`; no `HOME` → `.local/state/yb`; `XDG_CONFIG_HOME=/c` → `/c/yb/config.toml`; `HOME=/h` only →
      `/h/.config/yb/config.toml`. Change the existing state-path tests to expect `.local/state/yb`.
- [ ] **Step 2:** `cargo nextest run --workspace` fails on them.
- [ ] **Step 3:** Implement; `Ctx` and `resolve_bin` use `state_dir`.
- [ ] **Step 4:** `cargo nextest run --workspace` passes.
- [ ] **Step 5: Commit** `feat!: keep yb's state in its own folder`, body footer
      `BREAKING CHANGE: yb keeps its state in $XDG_STATE_HOME/yb (default ~/.local/state/yb), not ~/.local/state/dots.`

**Done when:**

- AC1's folder cases each have a passing test (quote the test names).
- `rg -n 'state/dots' crates` prints nothing.

### Task 2: One-time migration (D2)

**Files:** create a migration module (suggested `crates/yb/src/migrate.rs`, module doc: "Remove in a later release,
with the old path"); modify `crates/yb/src/main.rs` to call it before `Ctx::new`.

**Interfaces:**

- Consumes: `state_dir(&Env)`.
- Produces: `migrate_state(env: &Env)` — no return value, best effort, never panics.

- [ ] **Step 1: Failing tests** (temp dirs): copies the three files byte for byte and not `yb.log`/`tiling.log`, old
      folder unchanged; nothing copied when the new folder exists without `yabai-bin`; only `border` present → new
      folder with only `border`; no old folder → new folder not created.
- [ ] **Step 2:** they fail. **Step 3:** implement and call it. **Step 4:** `cargo nextest run --workspace` passes.
- [ ] **Step 5: Commit** `feat: copy yb's state from the old dots folder once`.

**Done when:**

- AC2's four cases each have a passing test (quote the names).
- `rg -n 'state/dots' crates` lists only the migration module.

### Task 3: `DOTS_*` → `YB_*` (D4)

**Files:** `crates/yb/src/env.rs` and every reader and test (`yabai.rs`, `yabai/tests.rs`, `border.rs`,
`commands/apps.rs`, `commands/sa.rs`, `ctx.rs`, `commands/spaces_sync.rs`, and the readers of `RESVG`, `CSRUTIL`,
`NVRAM`, `VISUDO`, `SUDOERS`, `SUDO`, `DISPLAYS_JSON`, `SPACES_WAIT`).

Mapping (D4, exact): `DOTS_YABAI`→`YB_YABAI`, `DOTS_SUDO`→`YB_SUDO`, `DOTS_VISUDO`→`YB_VISUDO`,
`DOTS_SUDOERS`→`YB_SUDOERS`, `DOTS_CSRUTIL`→`YB_CSRUTIL`, `DOTS_NVRAM`→`YB_NVRAM`, `DOTS_BORDERS`→`YB_BORDERS_BIN`,
`DOTS_RESVG`→`YB_RESVG`, `DOTS_BROWSER_ID`→`YB_BROWSER_ID`, `DOTS_DISPLAYS_JSON`→`YB_DISPLAYS_JSON`,
`DOTS_SPACES_WAIT`→`YB_SPACES_WAIT`.

- [ ] **Step 1:** Rename the variables in the tests first (test function names too, e.g.
      `yb_yabai_selects_process_and_resolve_bin_precedence`). **Step 2:** they fail.
- [ ] **Step 3:** Rename in `ENV_KEYS` and readers. **Step 4:** `cargo nextest run --workspace` passes.
- [ ] **Step 5: Commit** `feat!: rename yb's environment variables to YB_*`, footer
      `BREAKING CHANGE: DOTS_* variables are now YB_*; DOTS_BORDERS is YB_BORDERS_BIN.`

**Done when:**

- `rg -n 'DOTS_' crates` prints nothing (AC4, Rust half; the suite half is Task 7).

### Task 4: Optional config file (D3, Conventions)

**Files:** create a pure settings module in `yb-core` (suggested `crates/yb-core/src/settings.rs`) and a reader in
`yb` (suggested `crates/yb/src/config.rs`); modify `Cargo.toml` (`toml` in `[workspace.dependencies]`,
`default-features = false`, `features = ["parse", "serde"]`), `crates/yb-core/Cargo.toml`,
`crates/yb-core/src/lib.rs`, `crates/yb/src/ctx.rs`, `crates/yb/src/border.rs` (`borders_bin`),
`crates/yb/src/commands/apps.rs` (`browser_id`).

**Interfaces:**

- Produces (`yb-core`): `Settings { borders: Borders { bin: Option<String> }, browser: Browser { id: Option<String> } }`
  deserialised from `[borders] bin` and `[browser] id`, every field defaulted, unknown keys accepted;
  `parse(text: &str) -> Result<Settings, String>`; `pick(env: Option<&str>, file: Option<&str>) -> Option<&str>`
  returning the first non-empty.
- Produces (`yb`): `load(env: &Env) -> (Settings, Option<String>)` — the second value is the D3 log line
  `config: <path>: <parser message>` or `None`. `Ctx` gains a public `settings: Settings`; `Ctx::new` logs the line
  once when present.

- [ ] **Step 1: Failing tests:** `yb-core` — both keys parsed; unknown keys and tables only → `Ok(default)`;
      `[borders` → `Err`; `pick(Some(""), Some("/f")) == Some("/f")`, `pick(Some("/e"), Some("/f")) == Some("/e")`,
      `pick(None, None) == None`. `yb` (temp `HOME`) — no file → defaults and `None`; `[borders` → defaults and a
      line starting with `config:` containing the path. `borders_bin`: `YB_BORDERS_BIN` over `borders.bin` over
      `$HOME/.local/share/janky-borders/bin/borders`. `browser_id`: `YB_BROWSER_ID` over `browser.id` over the plist.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** `cargo nextest run --workspace` and `cargo deny check`
      pass.
- [ ] **Step 5: Commit** `feat: read settings from ~/.config/yb/config.toml`.

**Done when:**

- Every AC3 case has a passing test (quote the names), including "malformed file: same exit code" (run one command
  with and without the malformed file under a temp `HOME` and compare the codes).
- `cargo deny check` passes with `toml` added; `hk check --all` passes (`core-purity`).

### Task 5: `yb which` (D5)

**Files:** `crates/yb/src/cli.rs` (variant after `Run`), `crates/yb/src/commands.rs`, `crates/yb/src/commands/sa.rs`,
`crates/yb/src/main.rs` (add to `skips_yabai_preflight` and `skips_closing_trace`), `yb.usage.kdl`, `docs/usage.md`
(regenerated by `hk fix --all`); tests in `crates/yb/tests/cli_test.rs`.

**Interfaces:**

- Consumes: `resolve_bin(&Env) -> PathBuf`.
- Produces: `yb which` (D5: output, exit code, help text exactly as there).

- [ ] **Step 1: Failing tests** running the built binary with a temp `HOME` and `PATH=/usr/bin:/bin`: chosen file
      `/opt/y/yabai` → stdout `"/opt/y/yabai\n"`, exit 0; no file → `"/opt/homebrew/bin/yabai\n"`; afterwards neither
      `tiling.log` nor `yb.log` exists under `.local/state/yb`.
- [ ] **Step 2:** they fail. **Step 3:** implement; add the `cmd which` block to `yb.usage.kdl`; `hk fix --all`.
- [ ] **Step 4:** `cargo nextest run --workspace` passes, including `kdl_matches_the_cli`.
- [ ] **Step 5: Commit** `feat: add yb which to print the yabai yb run starts`.

**Done when:**

- AC5 holds (quote the three test names and `grep -n 'which' docs/usage.md`).

### Task 6: Help and comments without dots (D6)

**Files:** `crates/yb/src/cli.rs`, `yb.usage.kdl`, `docs/usage.md` (regenerated), `crates/yb/src/osascript.rs` and
any other comment `rg -n -i dots crates` finds outside the migration module.

- [ ] **Step 1:** Set the four help texts exactly as D6; reword the `osascript.rs` module doc to say the scripts stay
      verbatim because the acceptance suite (`crates/yb/tests/acceptance/`) matches their text. `hk fix --all`.
- [ ] **Step 2:** `cargo nextest run --workspace` passes (`kdl_matches_the_cli` included).
- [ ] **Step 3: Commit** `docs: drop dots paths from yb's help and comments`.

**Done when:**

- `rg -n -i 'dots' crates yb.usage.kdl docs/usage.md` lists only the migration module.
- `target/release/yb tui --help`, `bar --help` and `log --help` show the D6 texts verbatim (quote them).

### Task 7: The behaviour suite in this repository and the gate (D7)

**Files:** create `crates/yb/tests/acceptance/yb.spec.ts`, `crates/yb/tests/acceptance/support/fake-yabai.ts`,
`crates/yb/tests/acceptance/support/paths.ts`; modify `scripts/accept.sh`, `mise.toml` (`[tools]` `bun`, plus `jq` or
`usage` only if the macOS runner lacks them; `[tasks.gate]`; `[tasks.accept]` description), `mise.lock`
(`mise lock`).

Source (D7): `git -C ~/.local/share/dots show e4bfc93f:test/integration/bin/yb.spec.ts`, `…/support/fake-yabai.ts`,
and from `…/support/paths.ts` only `findRealBin`, `realUsageBin`, `realUsageDir`, `scriptPath`.

- [ ] **Step 1:** Copy the files. In the copy: Task 3's mapping for every `DOTS_*`; `.local/state/dots` →
      `.local/state/yb`; `scriptPath("yb")` reads `YB_BIN`, else `<repo>/target/release/yb`; delete the three tests
      that read `config/borders/bordersrc` or `config/yabai/yabairc` ("hides it with the transparent colour bordersrc
      gives unfocused windows", "re-checks on every space change (entering fullscreen moves the window to its own
      space)", "uses the same normal colour as config/borders/bordersrc").
- [ ] **Step 2:** Rewrite `scripts/accept.sh`: build release, then run
      `bun test crates/yb/tests/acceptance --reporter=junit --reporter-outfile=target/accept/junit.xml "$@"` from the
      repo root and keep the per-describe summary; remove the dots worktree logic.
- [ ] **Step 3:** In `[tasks.gate]`, right after `cargo build --workspace --release --locked`, add
      `if [ "$(uname -s)" = Darwin ]; then bash scripts/accept.sh; fi`. Add `bun` to `[tools]`; `mise lock`.
- [ ] **Step 4:** `mise run accept` and `mise run gate` pass.
- [ ] **Step 5: Commit** `test: run yb's behaviour suite from this repository`.

**Done when:**

- `mise run accept` ends with `total: 109/109` (AC7; quote the line).
- `rg -n -i 'dots|DOTS_' crates/yb/tests/acceptance scripts mise.toml` prints nothing (AC4, AC6).
- `mise run gate` shows the suite running (quote its summary line); on Linux the step is skipped by the `uname`
  check (AC8; CI proves it once the owner opens the PR).

### Task 8: Docs and AGENTS.md (D8, D9)

**Files:** create `docs/guide.md`; modify `README.md`, `AGENTS.md`.

- [ ] **Step 1:** Write `docs/guide.md` from dots' `docs/TILING.md` (read at dots `HEAD` with `git show`) by the D8
      rule; paths become `~/.local/state/yb`, variables `YB_*`. Add a "Configuration" section: the file location
      (D3), both keys, their variables, the precedence, that unknown keys are ignored, and one note that yb copies
      three files from the old state folder once. Link it from `README.md`.
- [ ] **Step 2:** Edit `AGENTS.md` per D9: overview without "replacing dots' zsh yb script"; the AppleScript rule
      names `crates/yb/tests/acceptance/`; the no-touch list names `~/.local/state/yb/*` and keeps
      `~/.local/state/dots/*` (with "while the migration exists"); the Validation section lists the acceptance step
      in the gate (macOS); Testing expectations say the suite lives here and changes with yb's behaviour;
      `mise run accept` no longer mentions dots.
- [ ] **Step 3:** `hk fix --all`, then `mise run gate` passes.
- [ ] **Step 4: Commit** `docs: add yb's guide and drop dots from the agent rules`.

**Done when:**

- AC9 holds: `grep -n 'guide.md' README.md`, `grep -n -E 'borders.bin|browser.id|YB_BORDERS_BIN|YB_BROWSER_ID' docs/guide.md`
  (quote both).
- AC6: `rg -n -i 'dots' crates scripts mise.toml yb.usage.kdl docs/usage.md docs/guide.md README.md AGENTS.md`
  lists only the migration module, the `AGENTS.md` no-touch entry and the guide's migration note (quote it).

### Task 9: Close out

- [ ] **Step 1:** `mise run gate` and `mise run audit` pass (AC8; quote the last lines).
- [ ] **Step 2:** `git log --format='%s%n%b' main..HEAD | grep -E '^feat!:|^BREAKING CHANGE:'` shows the two
      breaking commits and their footers (AC10).
- [ ] **Step 3:** `git -C ~/.local/share/dots branch --show-current` matches the value recorded before Task 1, and
      `git status --short` is clean apart from this task's change (AC11).
- [ ] **Step 4:** `xc done WPEc`; commit `chore: mark yb's half of the dots split done` (`TODO.yaml` only).
- [ ] **Step 5:** `/wip:handoff`, listing each AC1–AC11 with its evidence, every `Deviation:` recorded, and anything
      left for the owner (the PR, the release, then TODO `Xer6`).
