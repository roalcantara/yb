//! Snapshot of environment variables read once at startup.

use std::collections::BTreeMap;

/// Keys captured from the process environment.
const ENV_KEYS: &[&str] = &[
    "HOME",
    "USER",
    "PATH",
    "DOTS_YABAI",
    "DOTS_SUDO",
    "DOTS_VISUDO",
    "DOTS_SUDOERS",
    "DOTS_CSRUTIL",
    "DOTS_NVRAM",
    "DOTS_BORDERS",
    "DOTS_RESVG",
    "DOTS_BROWSER_ID",
    "DOTS_DISPLAYS_JSON",
    "DOTS_SPACES_WAIT",
    "YB_KEY",
    "YB_TRACE_WHERE",
    "YB_WAIT_STEPS",
    "YB_TUI_SETTLE",
    "YB_TUI_LAUNCH_WAIT",
    "YABAI_WINDOW_ID",
];

/// Immutable snapshot of relevant environment variables.
#[derive(Debug, Clone, Default)]
pub struct Env {
    #[cfg_attr(not(test), expect(dead_code, reason = "wired into Ctx in Task 6"))]
    vars: BTreeMap<String, String>,
}

impl Env {
    /// Reads the tracked variables once from the OS environment.
    #[expect(dead_code, reason = "wired into main in Task 6")]
    #[must_use]
    pub fn from_os() -> Self {
        let mut vars = BTreeMap::new();
        for &key in ENV_KEYS {
            if let Ok(val) = std::env::var(key) {
                vars.insert(key.to_owned(), val);
            }
        }
        Self { vars }
    }

    /// Inserts or replaces an entry (used by tests).
    #[cfg(test)]
    #[must_use]
    pub fn with(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.vars.insert(key.into(), val.into());
        self
    }

    /// Returns the value of `key`, if present.
    #[cfg_attr(not(test), expect(dead_code, reason = "wired into commands in Task 6"))]
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }

    /// Returns the value of `key` only when set and non-empty.
    #[cfg_attr(not(test), expect(dead_code, reason = "wired into commands in Task 6"))]
    #[must_use]
    pub fn get_non_empty(&self, key: &str) -> Option<&str> {
        self.get(key).filter(|value| !value.is_empty())
    }
}
