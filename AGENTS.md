# AGENTS.md

## Project overview

`yb` (repository `roalcantara/yb`): a single native Rust CLI for macOS window management with `yabai`.

## Repository map

- `crates/yb-core/`: pure domain logic (the yabai wire format, reply types, colour, placement, spaces and bar rules,
  trace line formats). No CLI, binary or I/O dependencies.
- `crates/yb/`: binary crate. `cli.rs` declares the command line (`usage-rs`), `yabai/` implements the socket and
  process transports, `commands/` implements one module per command group.
- `docs/adr/`: architecture decision records.
- `docs/superpowers/`: tracked specs, plans, research notes and spikes ([ADR 0003](docs/adr/0003-tracked-specs-and-plans.md)).
- `docs/usage.md`: flags and commands, generated from `yb.usage.kdl` (`hk fix --all` regenerates it).

## Core engineering rules

- **Core purity:** `yb-core` must never depend on `usage-rs`, `usage`, or `yb`, directly or transitively, and performs
  no I/O (`std::fs`, `std::process`, `std::net`, `std::env`). The `core-purity` hk step enforces dependency purity; do
  not bypass it.
- **Quality gates:** keep workspace lints unchanged (`unsafe_code = "forbid"`, clippy `pedantic`, `unwrap_used`,
  `expect_used`, `print_stdout`, `print_stderr`, `-D warnings`). No crate- or module-wide `allow`; use scoped
  `#[expect(…, reason = "…")]` only.
- **No panics on runtime I/O:** never use `unwrap` or `expect` on I/O or yabai replies outside tests; every failure
  becomes a `yb.log` line and a non-zero exit code.
- **AppleScript verbatim:** keep every AppleScript passed to `osascript` character for character (same `-e` splits
  and argv order), because the acceptance suite (`crates/yb/tests/acceptance/`) stubs `osascript` by matching script
  text.
- **No-touch list:** never modify `~/.local/bin/yb`, the running `yabai` process, the `dev.mise.yabai` LaunchAgent,
  `~/.local/state/yb/*`, or `~/.local/state/dots/*` (while the migration exists) during development or benchmarking.
  Benchmarks and live checks use a temporary `HOME`. Never switch the branch of `~/.local/share/dots`.

## Naming conventions

- Crate directories kebab-case; Rust files and modules snake_case; one concept per file.
- Prefer `module.rs` with `module/` children; no `mod.rs`.

## Setup

```bash
mise run setup
```

## Validation

```bash
mise run gate
```

It runs, in order, stopping at the first failure: `cargo nextest run`, `cargo test --doc`, `cargo clippy -D warnings`,
`cargo build --release`, `bash scripts/accept.sh` (macOS only), `hk check --all`, `cargo deny check`, and
`cargo doc -D warnings`. `mise run gate --fast` runs only the first three.

Run the behaviour suite against the local binary:

```bash
mise run accept
```

## Testing expectations

- Write the failing test first. Unit tests sit beside the code in `#[cfg(test)]` modules; integration tests live in
  `crates/*/tests/`.
- The behaviour suite lives in `crates/yb/tests/acceptance/` and changes with yb's behaviour; `mise run accept` runs
  it against the local binary.

## Commits

Conventional Commits with a sentence-case subject, at most 72 characters.

The type decides the release ([docs/adr/0001-releases.md](docs/adr/0001-releases.md)): `feat`, `fix` and `perf` ship on
the next merge to `main`; `ref`, `docs`, `chore`, `test`, `ci`, `build` and `style` do not.

Stage named paths with `git add <paths>`, then run `git commit`; never `git commit <paths>` and never `git commit -a`.
Format with `hk fix --all` before running the gate; `hk check --all` and `mise run gate` only check.

## Specs, plans and releases

- Design specs, implementation plans, research notes and spikes go in `docs/superpowers/` and are tracked
  ([ADR 0003](docs/adr/0003-tracked-specs-and-plans.md)).
- CI runs the same mise tasks as a terminal (`mise run gate`, `mise run audit`); a check exists in one place only.
- Agents never merge pull requests, push to `main`, or create or move tags: the owner merges, and releases are made by
  CI ([ADR 0001](docs/adr/0001-releases.md)).
