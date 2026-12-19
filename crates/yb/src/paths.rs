//! Resolves yb's own state folder and config file.

use std::path::PathBuf;

use crate::env::Env;

/// Resolves yb's state folder: `$XDG_STATE_HOME/yb`, else `$HOME/.local/state/yb`, else `.local/state/yb`.
#[must_use]
pub fn state_dir(env: &Env) -> PathBuf {
    if let Some(dir) = env.get_non_empty("XDG_STATE_HOME") {
        return PathBuf::from(dir).join("yb");
    }
    env.get_non_empty("HOME").map_or_else(
        || PathBuf::from(".local/state/yb"),
        |home| PathBuf::from(home).join(".local/state/yb"),
    )
}

/// Resolves yb's config file: `$XDG_CONFIG_HOME/yb/config.toml`, else `$HOME/.config/yb/config.toml`.
#[must_use]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Task 4 reads the config file with this helper")
)]
pub fn config_file(env: &Env) -> PathBuf {
    if let Some(dir) = env.get_non_empty("XDG_CONFIG_HOME") {
        return PathBuf::from(dir).join("yb").join("config.toml");
    }
    env.get_non_empty("HOME").map_or_else(
        || PathBuf::from(".config/yb/config.toml"),
        |home| PathBuf::from(home).join(".config/yb/config.toml"),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{config_file, state_dir};
    use crate::env::Env;

    #[test]
    fn xdg_state_home_sets_the_state_folder() {
        let env = Env::default().with("XDG_STATE_HOME", "/x").with("HOME", "/h");
        assert_eq!(state_dir(&env), PathBuf::from("/x/yb"));
    }

    #[test]
    fn empty_xdg_state_home_falls_back_to_home() {
        let env = Env::default().with("XDG_STATE_HOME", "").with("HOME", "/h");
        assert_eq!(state_dir(&env), PathBuf::from("/h/.local/state/yb"));
    }

    #[test]
    fn no_home_falls_back_to_relative_state_folder() {
        assert_eq!(state_dir(&Env::default()), PathBuf::from(".local/state/yb"));
    }

    #[test]
    fn xdg_config_home_sets_the_config_file() {
        let env = Env::default().with("XDG_CONFIG_HOME", "/c").with("HOME", "/h");
        assert_eq!(config_file(&env), PathBuf::from("/c/yb/config.toml"));
    }

    #[test]
    fn empty_xdg_config_home_falls_back_to_home() {
        let env = Env::default().with("XDG_CONFIG_HOME", "").with("HOME", "/h");
        assert_eq!(config_file(&env), PathBuf::from("/h/.config/yb/config.toml"));
    }

    #[test]
    fn home_sets_the_config_file() {
        let env = Env::default().with("HOME", "/h");
        assert_eq!(config_file(&env), PathBuf::from("/h/.config/yb/config.toml"));
    }
}
