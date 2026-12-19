//! Socket transport: talks directly to `/tmp/yabai_$USER.socket` with connect-only fallback.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use yb_core::wire::{Reply, decode, encode};

use super::process::Process;
use super::{Output, Yabai};

/// Yabai transport backed by its Unix domain socket, falling back to [`Process`] on `connect` failure.
#[derive(Debug, Clone)]
pub struct Socket {
    path: PathBuf,
    fallback: Process,
}

impl Socket {
    /// Creates a socket transport for `path` with `fallback` when connecting fails.
    #[must_use]
    pub fn new(path: PathBuf, fallback: Process) -> Self {
        Self { path, fallback }
    }
}

fn io_failure(err: &io::Error) -> Output {
    Output {
        code: 1,
        stdout: Vec::new(),
        stderr: format!("{err}\n").into_bytes(),
    }
}

impl Yabai for Socket {
    fn send(&self, args: &[&str]) -> Output {
        let Ok(mut stream) = UnixStream::connect(&self.path) else {
            return self.fallback.send(args);
        };

        let msg = encode(args);
        if let Err(err) = stream.write_all(&msg) {
            return io_failure(&err);
        }
        if let Err(err) = stream.shutdown(Shutdown::Write) {
            return io_failure(&err);
        }

        let mut buf = Vec::new();
        if let Err(err) = stream.read_to_end(&mut buf) {
            return io_failure(&err);
        }

        match decode(buf) {
            Reply::Ok(stdout) => Output {
                code: 0,
                stdout,
                stderr: Vec::new(),
            },
            Reply::Failure(stderr) => Output {
                code: 1,
                stdout: Vec::new(),
                stderr,
            },
        }
    }

    fn bin(&self) -> &Path {
        self.fallback.bin()
    }
}
