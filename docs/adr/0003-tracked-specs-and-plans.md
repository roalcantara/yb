# 0003. Specs and plans are tracked with their rationale

- Status: accepted
- Date: 2026-12-19

## Context

Design specs, implementation plans, research notes and spikes capture the reasoning behind architectural choices:
options weighed, constraints agreed with the owner, and empirical measurements such as the Phase 0 socket spike.
Keeping them git-ignored would lose that rationale across machines and agent sessions.

## Decision

- Every spec, plan, research note and spike under `docs/superpowers/` (`specs/`, `plans/`, `research/`, `spikes/`) is
  tracked in Git.
- An implemented spec stays in place as history. Its lasting architectural decisions also live in `docs/adr/` or
  `AGENTS.md`.
- Tracked specs and plans never contain personal data, credentials, the contents of private repositories, or private
  examples; work drawn from such material is recorded as the lesson only.

## Consequences

- `.gitignore` does not exclude `docs/superpowers/`.
- Specs and plans are checked by the repository's quality gates (formatting, spelling, secrets).
