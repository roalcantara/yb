# 0002. Yabai socket transport with connect-only process fallback

- Status: accepted
- Date: 2026-12-19

## Context

Each hotkey invocation of `yb` sends one to ten messages to `yabai`. Spawning `yabai -m` for every message pays
~6–8 ms per process start. Reading `client_send_message` in `src/yabai.c` (AhsanFazal/yabai `ad8d5ad`, identical to
asmvik/yabai `b96339d`) and timing a Phase 0 spike showed that talking directly to yabai's Unix socket drops single
queries to ~4.1–4.3 ms while producing byte-identical output
([spike record](../superpowers/spikes/2026-12-19-phase0-socket-spike.md)).

At the same time, the integration suite sets `DOTS_YABAI` to a recording stub executable, and a crashed or restarting
yabai may leave a missing or stale socket file.

## Decision

All yabai communication goes through a `Yabai` trait with two transports:

1. **Socket (default):** connect to `/tmp/yabai_$USER.socket`, send a native-endian `i32` byte length followed by each
   argument NUL-terminated and one closing NUL byte (`length = Σ(len(arg) + 1) + 1`), call `shutdown(Shutdown::Write)`,
   and read to EOF. A reply whose first byte is `0x07` (`FAILURE_MESSAGE`) is a failure with the remaining bytes as
   stderr and exit code 1; an empty reply is success with empty stdout, matching yabai's own client.
2. **Process:** spawn `<bin> -m <args…>` where `<bin>` resolves from `DOTS_YABAI`, else the first line of
   `$HOME/.local/state/dots/yabai-bin`, else `/opt/homebrew/bin/yabai`. A spawn failure returns exit code 127 with
   `yb: cannot run <bin>: <err>` on stderr.

Transport selection and fallback rules:

- When `DOTS_YABAI` is set, use the process transport directly so tests never touch the live socket.
- Otherwise, try the socket transport first. If `connect` fails for any reason (missing socket, `ECONNREFUSED` on a
  stale socket, missing `$USER`), fall back to the process transport.
- **Never retry after send:** once connected and bytes have been sent, any I/O error is returned as a failure (logged
  to `yb.log`, non-zero exit), never retried via the process transport, so non-idempotent actions such as
  `window --close` or `space --focus recent` cannot execute twice.

## Consequences

- Hotkeys avoid spawning `yabai -m` on the normal path while remaining compatible with the stubbed integration suite.
- A stale or missing socket degrades cleanly to spawning `yabai -m` without hanging.
- Wire encoding and decoding stay pure in `yb-core::wire`, testable on any OS including Linux CI.
