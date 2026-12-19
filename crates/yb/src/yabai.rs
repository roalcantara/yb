//! `Yabai` trait and transport selection (socket default, process fallback).

pub mod process;
pub mod socket;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use crate::env::Env;
use process::Process;
use socket::Socket;

/// Default `yabai` binary path when neither `DOTS_YABAI` nor `yabai-bin` is set.
const DEFAULT_YABAI_BIN: &str = "/opt/homebrew/bin/yabai";

/// Result of sending one message to `yabai`.
#[cfg_attr(not(test), expect(dead_code, reason = "wired into Ctx in Task 6"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Exit status (`0` on success).
    pub code: i32,
    /// Captured standard output (or socket success payload).
    pub stdout: Vec<u8>,
    /// Captured standard error (or socket failure text).
    pub stderr: Vec<u8>,
}

/// Transport for sending `-m` messages to `yabai`.
#[cfg_attr(not(test), expect(dead_code, reason = "wired into Ctx in Task 6"))]
pub trait Yabai {
    /// Sends `args` (the tokens after `yabai -m`) and returns the output.
    fn send(&self, args: &[&str]) -> Output;

    /// Path to the resolved `yabai` binary.
    #[expect(dead_code, reason = "wired into commands in Task 6")]
    fn bin(&self) -> &Path;
}

/// Resolves the `yabai` binary path: `DOTS_YABAI`, else `$HOME/.local/state/dots/yabai-bin`, else `/opt/homebrew/bin/yabai`.
#[cfg_attr(not(test), expect(dead_code, reason = "wired into main in Task 6"))]
#[must_use]
pub fn resolve_bin(env: &Env) -> PathBuf {
    if let Some(bin) = env.get_non_empty("DOTS_YABAI") {
        return PathBuf::from(bin);
    }
    if let Some(home) = env.get_non_empty("HOME") {
        let marker = PathBuf::from(home).join(".local/state/dots/yabai-bin");
        if let Ok(content) = fs::read_to_string(marker)
            && let Some(first) = content.lines().next().map(str::trim)
            && !first.is_empty()
        {
            return PathBuf::from(first);
        }
    }
    PathBuf::from(DEFAULT_YABAI_BIN)
}

/// Selects the transport: `Process` when `DOTS_YABAI` is set, else `Socket` with `Process` fallback.
#[cfg_attr(not(test), expect(dead_code, reason = "wired into main in Task 6"))]
#[must_use]
pub fn connect(env: &Env) -> Box<dyn Yabai> {
    let bin = resolve_bin(env);
    if env.get_non_empty("DOTS_YABAI").is_some() {
        return Box::new(Process::new(bin));
    }
    let sock = env
        .get_non_empty("USER")
        .map_or_else(PathBuf::new, |user| PathBuf::from(format!("/tmp/yabai_{user}.socket")));
    Box::new(Socket::new(sock, Process::new(bin)))
}
