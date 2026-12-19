//! Runtime context shared across all commands.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use std::thread;
use std::time::Duration;

use jiff::ZonedDateTime;
use yb_core::lines::where_text;
use yb_core::model::{Space, builtin_display_from_profiler, parse};
use yb_core::settings::Settings;

use crate::config;
use crate::env::Env;
use crate::trace;
use crate::yabai::{Yabai, connect};

/// Returns `true` when `path` is a regular file with any execute permission bit set (`-x`).
#[must_use]
pub fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

/// Shared runtime state for one `yb` invocation.
pub struct Ctx {
    /// Snapshot of process environment variables.
    pub env: Env,
    /// Selected `yabai` transport (socket default, process fallback or `YB_YABAI`).
    pub yabai: Box<dyn Yabai>,
    /// Raw CLI arguments joined by a single space (matching zsh's `$*`).
    pub args: String,
    /// Settings from `config.toml` (or defaults).
    pub settings: Settings,
    state: PathBuf,
}

impl Ctx {
    /// Builds a runtime context from an environment snapshot and raw CLI arguments (excluding argv0).
    #[must_use]
    pub fn new(env: Env, raw_args: &[String]) -> Self {
        let (settings, config_line) = config::load(&env);
        let yabai = connect(&env);
        let ctx = Self::from_parts(env, raw_args, yabai, settings);
        if let Some(line) = config_line {
            ctx.log(&line);
        }
        ctx
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_yabai(env: Env, raw_args: &[String], yabai: Box<dyn Yabai>) -> Self {
        let (settings, _) = config::load(&env);
        Self::from_parts(env, raw_args, yabai, settings)
    }

    fn from_parts(env: Env, raw_args: &[String], yabai: Box<dyn Yabai>, settings: Settings) -> Self {
        let state = crate::paths::state_dir(&env);
        Self {
            env,
            yabai,
            args: raw_args.join(" "),
            settings,
            state,
        }
    }

    /// Returns yb's state folder (`$XDG_STATE_HOME/yb`, else `$HOME/.local/state/yb`).
    #[must_use]
    pub fn state_dir(&self) -> &Path {
        &self.state
    }

    /// Sends a message to `yabai`; on failure, forwards stderr, logs to `yb.log`, and returns `Err(rc)`.
    pub fn y(&self, args: &[&str]) -> Result<Vec<u8>, i32> {
        let out = self.yabai.send(args);
        if out.code == 0 {
            return Ok(out.stdout);
        }
        if !out.stderr.is_empty() {
            let _ = io::stderr().lock().write_all(&out.stderr);
        }
        self.log(&format!("yabai -m {} exited {}", args.join(" "), out.code));
        Err(out.code)
    }

    /// Sends a message to `yabai`, silently dropping stderr and logging nothing on failure.
    pub fn yq(&self, args: &[&str]) -> Option<Vec<u8>> {
        let out = self.yabai.send(args);
        if out.code == 0 { Some(out.stdout) } else { None }
    }

    /// Appends a failure line to `yb.log`.
    pub fn log(&self, msg: &str) {
        trace::append_log(&self.state, &self.now(), &self.args, msg);
    }

    /// Appends a trace line to `tiling.log` (rotating above 512 KiB).
    pub fn trace(&self, body: &str) {
        trace::append_trace(&self.state, &self.now(), body);
    }

    /// Current local wall-clock timestamp formatted as `YYYY-MM-DD HH:MM:SS`.
    #[must_use]
    pub fn now(&self) -> String {
        let _ = &self.env;
        ZonedDateTime::now().strftime("%F %T").to_string()
    }

    /// Returns `true` when the resolved `yabai` binary exists and is executable (`-x`).
    #[must_use]
    pub fn yabai_present(&self) -> bool {
        is_executable_file(self.yabai.bin())
    }

    /// Queries the focused space and formats `<label or index> on display <display>`.
    #[must_use]
    pub fn current_where(&self) -> Option<String> {
        let raw = self.yq(&["query", "--spaces", "--space"])?;
        if raw.is_empty() {
            return None;
        }
        let space: Space = parse(&raw);
        where_text(&space)
    }

    /// Sleeps for the fractional seconds in env `var`, falling back to `default`.
    pub fn sleep_secs(&self, var: &str, default: f64) {
        let secs = self
            .env
            .get_non_empty(var)
            .and_then(|raw| raw.parse::<f64>().ok())
            .and_then(|val| Duration::try_from_secs_f64(val).ok())
            .or_else(|| Duration::try_from_secs_f64(default).ok())
            .unwrap_or(Duration::ZERO);
        if !secs.is_zero() {
            thread::sleep(secs);
        }
    }

    /// Returns `YB_WAIT_STEPS` parsed as `u32`, defaulting to 20.
    #[must_use]
    pub fn wait_steps(&self) -> u32 {
        self.env
            .get_non_empty("YB_WAIT_STEPS")
            .and_then(|raw| raw.parse::<u32>().ok())
            .unwrap_or(20)
    }

    /// Reads the built-in display ID from `YB_DISPLAYS_JSON` or `system_profiler SPDisplaysDataType -json`.
    #[must_use]
    pub fn builtin_display(&self) -> String {
        let bytes = if let Some(path) = self.env.get_non_empty("YB_DISPLAYS_JSON") {
            fs::read(path).unwrap_or_default()
        } else {
            std::process::Command::new("system_profiler")
                .args(["SPDisplaysDataType", "-json"])
                .stderr(std::process::Stdio::null())
                .output()
                .map(|out| out.stdout)
                .unwrap_or_default()
        };
        builtin_display_from_profiler(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::Ctx;
    use crate::env::Env;

    #[test]
    fn ctx_args_joins_with_spaces_for_log_line() {
        let dir = TempDir::new().unwrap();
        let env = Env::default()
            .with("HOME", dir.path().to_str().unwrap())
            .with("YB_YABAI", "/nonexistent/yabai");
        let raw_args = vec!["app".to_owned(), "Visual Studio Code".to_owned()];
        let ctx = Ctx::new(env, &raw_args);
        assert_eq!(ctx.args, "app Visual Studio Code");

        ctx.log("failed");
        let content = fs::read_to_string(dir.path().join(".local/state/yb/yb.log")).unwrap();
        assert!(
            content.ends_with(" yb app Visual Studio Code: failed\n"),
            "unexpected log line: {content:?}"
        );
        let state_entries: Vec<String> = fs::read_dir(dir.path().join(".local/state"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(state_entries, vec!["yb".to_owned()]);
    }

    #[test]
    fn ctx_new_logs_a_malformed_config_once() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(".config/yb/config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[borders").unwrap();
        let env = Env::default()
            .with("HOME", dir.path().to_str().unwrap())
            .with("YB_YABAI", "/nonexistent/yabai");
        let ctx = Ctx::new(env, &["border".to_owned()]);
        assert_eq!(ctx.settings, yb_core::settings::Settings::default());
        let content = fs::read_to_string(dir.path().join(".local/state/yb/yb.log")).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 1, "expected one log line: {content:?}");
        assert!(lines[0].contains("config: "), "unexpected log line: {lines:?}");
        assert!(
            lines[0].contains(&path.display().to_string()),
            "log line must name the path: {lines:?}"
        );
    }

    #[test]
    fn sleep_secs_ignores_a_value_too_large_for_a_duration() {
        let dir = TempDir::new().unwrap();
        let env = Env::default()
            .with("HOME", dir.path().to_str().unwrap())
            .with("YB_YABAI", "/nonexistent/yabai")
            .with("YB_TUI_SETTLE", "1e30");
        let ctx = Ctx::new(env, &[]);
        ctx.sleep_secs("YB_TUI_SETTLE", 0.0);
    }
}
