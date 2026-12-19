//! Process transport: spawns `<bin> -m <args...>`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Output, Yabai};

/// Yabai transport backed by spawning `<bin> -m <args...>`.
#[derive(Debug, Clone)]
pub struct Process {
    bin: PathBuf,
}

impl Process {
    /// Creates a process transport for `bin`.
    #[must_use]
    pub fn new(bin: PathBuf) -> Self {
        Self { bin }
    }
}

impl Yabai for Process {
    fn send(&self, args: &[&str]) -> Output {
        match Command::new(&self.bin).arg("-m").args(args).output() {
            Ok(out) => Output {
                code: out.status.code().unwrap_or(1),
                stdout: out.stdout,
                stderr: out.stderr,
            },
            Err(err) => Output {
                code: 127,
                stdout: Vec::new(),
                stderr: format!("yb: cannot run {}: {err}\n", self.bin.display()).into_bytes(),
            },
        }
    }

    fn bin(&self) -> &Path {
        &self.bin
    }
}
