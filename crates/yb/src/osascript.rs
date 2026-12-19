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

/// Verifies Ghostty `AppleScript` availability before opening a TUI window.
pub const GHOSTTY_COUNT_WINDOWS: &[&str] = &[r#"tell application "Ghostty" to count windows"#];

/// Closes other `tui:*` terminals and focuses an existing `tui:<name>` window if present.
pub const GHOSTTY_TUI_PREPARE: &[&str] = &[
    "on run argv",
    "set reqTitle to item 1 of argv",
    r#"tell application "Ghostty""#,
    r#"close (every terminal whose name starts with "tui:" and name is not (item 1 of argv))"#,
    "set foundWin to missing value",
    "set foundTerm to missing value",
    "repeat with w in (every window)",
    "try",
    "set t to focused terminal of selected tab of w",
    "if name of t is reqTitle then",
    "if foundTerm is missing value then",
    "set foundTerm to t",
    "set foundWin to w",
    "else",
    "close t",
    "end if",
    "end if",
    "end try",
    "end repeat",
    "if foundTerm is not missing value then",
    "focus foundTerm",
    "activate window foundWin",
    "return true",
    "end if",
    "return false",
    "end tell",
    "end run",
];

/// Creates a new Ghostty TUI window with `command`, `YB_TUI`, `PATH`, and tab/terminal title overrides.
pub const GHOSTTY_TUI_CREATE: &[&str] = &[
    "on run argv",
    r#"tell application "Ghostty""#,
    "set cfg to new surface configuration",
    "set command of cfg to item 1 of argv",
    r#"set environment variables of cfg to {"PATH=" & item 3 of argv, "YB_TUI=" & item 2 of argv}"#,
    "set w to new window with configuration cfg",
    "set name override of (selected tab of w) to item 2 of argv",
    "set t to focused terminal of selected tab of w",
    "set name override of t to item 2 of argv",
    "activate window w",
    "end tell",
    "end run",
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
