//! Verbatim `osascript` runner and `AppleScript` fragments copied from dots' `config/bin/yb`.
//!
//! Every script keeps the exact `-e` splits and wording of `config/bin/yb` because the dots
//! integration suite stubs `osascript` by matching script text.

use std::process::{Command, Stdio};

use crate::yabai::Output;

/// Checks whether Ghostty is running (`osascript -e 'application "Ghostty" is running'`).
pub const GHOSTTY_IS_RUNNING: &[&str] = &[r#"application "Ghostty" is running"#];

/// Opens a new Ghostty window when Ghostty is already running.
pub const GHOSTTY_NEW_WINDOW: &[&str] = &[r#"tell application "Ghostty" to new window"#];

/// Toggles Ghostty's Quick Terminal overlay via System Events.
pub const GHOSTTY_QUICK: &[&str] = &[
    r#"tell application "Ghostty" to activate"#,
    r#"tell application "System Events" to keystroke "t" using {control down, option down}"#,
];

/// Runs `osascript` with `-e <line>` for each line followed by `argv`, capturing stdout and stderr.
#[must_use]
pub fn run_osascript(lines: &[&str], argv: &[&str]) -> Output {
    let mut cmd = Command::new("osascript");
    for line in lines {
        cmd.arg("-e").arg(line);
    }
    cmd.args(argv);
    match cmd.output() {
        Ok(out) => Output {
            code: out.status.code().unwrap_or(1),
            stdout: out.stdout,
            stderr: out.stderr,
        },
        Err(err) => Output {
            code: 127,
            stdout: Vec::new(),
            stderr: err.to_string().into_bytes(),
        },
    }
}

/// Runs `osascript` with `-e <line>` lines, silencing stdout while keeping stderr inherited.
#[must_use]
pub fn run_osascript_quiet(lines: &[&str], argv: &[&str]) -> i32 {
    let mut cmd = Command::new("osascript");
    for line in lines {
        cmd.arg("-e").arg(line);
    }
    cmd.args(argv).stdout(Stdio::null());
    match cmd.status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => 127,
    }
}
