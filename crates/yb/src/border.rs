//! `yb border`: update `JankyBorders` `active_color` only when the colour or borders PID changes.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use rustix::process::{Pid, test_kill_process};
use yb_core::model::{Window, parse};
use yb_core::rules::border_colour;

use crate::ctx::{Ctx, is_executable_file};

/// Resolves the `borders` executable path: `YB_BORDERS_BIN`, else `[borders] bin`,
/// else `$HOME/.local/share/janky-borders/bin/borders`.
fn borders_bin(ctx: &Ctx) -> PathBuf {
    if let Some(path) = yb_core::settings::pick(
        ctx.env.get_non_empty("YB_BORDERS_BIN"),
        ctx.settings.borders.bin.as_deref(),
    ) {
        return PathBuf::from(path);
    }
    ctx.env.get_non_empty("HOME").map_or_else(
        || PathBuf::from(".local/share/janky-borders/bin/borders"),
        |h| PathBuf::from(h).join(".local/share/janky-borders/bin/borders"),
    )
}

fn pid_alive(pid_str: &str) -> bool {
    let Ok(raw) = pid_str.parse::<i32>() else {
        return false;
    };
    let Some(pid) = Pid::from_raw(raw) else {
        return false;
    };
    test_kill_process(pid).is_ok()
}

/// Applies the focused window's border colour to `borders`, caching `<pid> <colour>` in `state/border`.
#[must_use]
pub fn run(ctx: &Ctx) -> i32 {
    let borders = borders_bin(ctx);
    if !is_executable_file(&borders) {
        return 0;
    }

    let win: Window = ctx
        .yq(&["query", "--windows", "--window"])
        .map_or_else(Window::default, |raw| parse(&raw));
    let colour = border_colour(&win);

    let state_path = ctx.state_dir().join("border");
    let saved_raw = fs::read_to_string(&state_path).ok();
    if let Some(ref text) = saved_raw {
        let trimmed = text.trim_end_matches(['\r', '\n']);
        let mut parts = trimmed.split_whitespace();
        if let (Some(pid), Some(saved_colour)) = (parts.next(), parts.next())
            && saved_colour == colour
            && pid_alive(pid)
        {
            return 0;
        }
    }

    let pgrep_pid = Command::new("pgrep")
        .args(["-x", "borders"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .map(|line| line.trim().to_owned())
        })
        .unwrap_or_default();

    let want = format!("{pgrep_pid} {colour}");
    if saved_raw
        .as_deref()
        .is_some_and(|raw| raw.trim_end_matches(['\r', '\n']) == want)
    {
        return 0;
    }

    let status = Command::new(&borders).arg(format!("active_color={colour}")).status();
    match status {
        Ok(st) if st.success() => {
            let _ = fs::create_dir_all(ctx.state_dir());
            let _ = fs::write(&state_path, format!("{want}\n"));
            0
        }
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::borders_bin;
    use crate::ctx::Ctx;
    use crate::env::Env;
    use crate::paths::config_file;
    use crate::yabai::{Output, Yabai};

    struct NoYabai(PathBuf);

    impl Yabai for NoYabai {
        fn send(&self, _args: &[&str]) -> Output {
            Output {
                code: 1,
                stdout: Vec::new(),
                stderr: Vec::new(),
            }
        }

        fn bin(&self) -> &Path {
            &self.0
        }
    }

    fn ctx_with(home: &Path, env_borders: Option<&str>, config: Option<&str>) -> Ctx {
        let mut env = Env::default()
            .with("HOME", home.to_str().unwrap())
            .with("YB_YABAI", "/nonexistent/yabai");
        if let Some(value) = env_borders {
            env = env.with("YB_BORDERS_BIN", value);
        }
        if let Some(text) = config {
            let path = config_file(&env);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        Ctx::with_yabai(
            env,
            &["border".to_owned()],
            Box::new(NoYabai(PathBuf::from("/nonexistent/yabai"))),
        )
    }

    #[test]
    fn env_wins_over_config_and_default() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(dir.path(), Some("/from/env"), Some("[borders]\nbin = \"/from/file\"\n"));
        assert_eq!(borders_bin(&ctx), PathBuf::from("/from/env"));
    }

    #[test]
    fn config_wins_over_default_and_empty_env_counts_as_unset() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(dir.path(), Some(""), Some("[borders]\nbin = \"/from/file\"\n"));
        assert_eq!(borders_bin(&ctx), PathBuf::from("/from/file"));
    }

    #[test]
    fn default_is_home_janky_borders() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(dir.path(), None, None);
        assert_eq!(
            borders_bin(&ctx),
            dir.path().join(".local/share/janky-borders/bin/borders")
        );
    }
}
