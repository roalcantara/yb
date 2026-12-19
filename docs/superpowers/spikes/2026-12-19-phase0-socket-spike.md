# Spike: yabai socket query (phase 0)

Date 2026-12-19 · macOS 27.3 · yabai fork AhsanFazal/yabai `ad8d5ad` (live) · `hyperfine -N --warmup 5 --runs 50`

## Protocol (read from source)

`client_send_message` in `src/yabai.c`, identical in the fork (`ad8d5ad`) and asmvik/yabai (`b96339d`); server side in
`src/event_loop.c` `DAEMON_MESSAGE`:

- socket `/tmp/yabai_$USER.socket` (stream, 0600)
- request: native-endian `int` length, then each argument followed by `\0`, then one more `\0`
  (length = Σ(len(arg)+1) + 1)
- client `shutdown(SHUT_WR)`, reads to EOF; a reply starting with `0x07` (`FAILURE_MESSAGE`) is an error, the rest
  goes to stderr, exit 1

The client's output is byte-identical to `yabai -m` for `query --windows --window`, `query --spaces` and a failing query.

## Numbers

| Command                                             | Mean ± σ                 | Min … max     |
| --------------------------------------------------- | ------------------------ | ------------- |
| `yabai -m query --windows --window` (run 1 / run 2) | 7.0 ± 2.2 / 6.3 ± 2.1 ms | 3.9 … 11.2 ms |
| spike `query --windows --window` (run 1 / run 2)    | 4.3 ± 2.0 / 4.1 ± 1.9 ms | 2.6 … 8.3 ms  |
| spike `query --displays --display`                  | 4.2 ± 1.9 ms             | 2.8 … 8.0 ms  |
| empty C binary / empty Rust binary (start floor)    | 1.0 / 1.3 ms             |               |

Round trip within one process (Python, no process start), `query --windows --window`:

| Idle before the query | Mean    | Median  | p90     |
| --------------------- | ------- | ------- | ------- |
| 0 (back to back)      | 1.20 ms | 0.85 ms | 1.46 ms |
| 5 ms                  | 2.13 ms | 1.81 ms | 4.01 ms |
| 50 ms                 | 4.70 ms | 4.15 ms | 8.41 ms |
| 300 ms                | 3.84 ms | 2.73 ms | 7.54 ms |

Reading: the client costs ~1.3 ms (process start); the rest, and all the variance, is yabai waking to answer after
idle. No client can go below that.

## Outcome

Go (owner, 2026-12-19). Criterion 8 relaxed from 6 ms to 7 ms; 7, 9 and 10 unchanged. The throwaway client is kept
below for reference; the real transport is written fresh in phase 1.

## The client (38 lines, release profile `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip`)

```rust
//! Phase 0 spike: send one yabai message over its socket, the way `yabai -m` does
//! (src/yabai.c `client_send_message`, AhsanFazal/yabai ad8d5ad = asmvik/yabai b96339d).
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let user = std::env::var("USER").unwrap_or_default();
    // Payload: every argument NUL-terminated, then one more NUL. Prefix: its length as a native int.
    let mut payload = Vec::new();
    for a in &args {
        payload.extend_from_slice(a.as_bytes());
        payload.push(0);
    }
    payload.push(0);
    let Ok(len) = i32::try_from(payload.len()) else { return ExitCode::FAILURE };
    let mut msg = len.to_ne_bytes().to_vec();
    msg.extend_from_slice(&payload);

    let run = || -> std::io::Result<Vec<u8>> {
        let mut s = UnixStream::connect(format!("/tmp/yabai_{user}.socket"))?;
        s.write_all(&msg)?;
        s.shutdown(Shutdown::Write)?;
        let mut rsp = Vec::new();
        s.read_to_end(&mut rsp)?;
        Ok(rsp)
    };
    let Ok(rsp) = run() else { return ExitCode::FAILURE };
    // A reply starting with 0x07 (FAILURE_MESSAGE) is an error: the rest goes to stderr.
    if rsp.first() == Some(&0x07) {
        let _ = std::io::stderr().write_all(&rsp[1..]);
        return ExitCode::FAILURE;
    }
    let _ = std::io::stdout().write_all(&rsp);
    ExitCode::SUCCESS
}
```
