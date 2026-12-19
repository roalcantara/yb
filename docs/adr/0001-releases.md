# 0001. Released by semantic-release, with GitHub Releases as the changelog

- Status: accepted
- Date: 2026-12-19

## Context

`yb` is installed by the owner's `dots` Brewfile from a git tag and ships prebuilt archives on GitHub Releases. Commit
messages follow Conventional Commits (`.quick-commitlint.json`), which is all a release tool needs.

Modelled on `roalcantara/xcheck`'s ADR 0001: releasing without committing a changelog or version bump back to `main`
avoids split-brain states when a tag push is rejected, and keeps GitHub Releases as the single changelog.

## Decision

semantic-release (`.releaserc.yml`) derives each release from the commits since the last tag. It tags `vX.Y.Z` and
creates the GitHub Release, whose notes are the changelog, with two macOS archives (`aarch64-apple-darwin` and
`x86_64-apple-darwin`) and their SHA-256 files. It pushes nothing to `main`: no changelog file, no version commit.

- **Version.** `Cargo.toml`, `Cargo.lock` and `yb.usage.kdl` stay at `0.0.0`. The CLI reports `YB_VERSION` when it is
  set at build time, else the manifest version. CI's build job sets it to the planned version, so release binaries
  report their release; a build from source reports `0.0.0`.
- **Tooling.** semantic-release and its plugins come from the locked install in `.github/release/`
  (`npm ci --ignore-scripts`); `mise run release` runs it. Upgrading them is a lockfile change (Dependabot, weekly).
- **Platform scope.** `yb` is macOS-only: the Linux job runs `yb-core`'s tests, clippy, formatting and `cargo deny`,
  and produces no Linux archive. Release archives are built on macOS for `aarch64-apple-darwin` and
  `x86_64-apple-darwin`.
- **Pipeline.** One workflow, `.github/workflows/ci.yml`, which a terminal can repeat: mise tasks for the checks and the
  release, `.github/package.sh` for an archive, plain cargo for `msrv` and `install`. Every pull request and push to
  `main` runs `linux` (`yb-core`), `macos` (`mise run gate`), `msrv`, `install` and `build` (using `0.0.0-ci` on pull
  requests). The `ready` job ("Ready to merge") checks that every required job passed, and `release` runs on `main`
  only after `ready`.
- **Merging.** Squash merging is off: semantic-release would read only the squash commit's title. Pull requests merge
  with a merge commit or a rebase.

Versions start at `v0.0.1`:

| Version | Rule                                                                       |
| ------- | -------------------------------------------------------------------------- |
| v0.x    | `feat` → minor, `fix`/`perf` → patch, breaking → minor (pre-1.0).          |
| v1.0.0  | The breaking → minor rule is removed; CLI and file formats are stabilised. |

`ref`, `docs`, `chore`, `test`, `ci`, `build` and `style` commits release nothing.

## Consequences

- A commit's type decides whether it ships; `fix(ci)` is the way to make a pipeline fix produce a release.
- The releases page (`https://github.com/roalcantara/yb/releases`) is the only changelog.
- Each archive has a signed proof of origin from `actions/attest`, which `gh attestation verify` checks.
- `cargo install` from a tag reports `0.0.0`; install a release binary to get the version.
- `mise run release -- --dry-run --no-ci` previews the next release locally.
