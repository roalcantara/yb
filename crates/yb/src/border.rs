//! `yb border`: update `JankyBorders` `active_color` only when the colour or borders PID changes.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use rustix::process::{Pid, test_kill_process};
use yb_core::model::{Window, parse};
use yb_core::rules::border_colour;

use crate::ctx::Ctx;

/// Resolves the `borders` executable path: `DOTS_BORDERS`, else `$HOME/.local/share/janky-borders/bin/borders`.
fn borders_bin(ctx: &Ctx) -> PathBuf {
    if let Some(path) = ctx.env.get_non_empty("DOTS_BORDERS") {
        return PathBuf::from(path);
    }
    ctx.env.get_non_empty("HOME").map_or_else(
        || PathBuf::from(".local/share/janky-borders/bin/borders"),
        |h| PathBuf::from(h).join(".local/share/janky-borders/bin/borders"),
    )
}

fn is_executable(path: &PathBuf) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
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
    if !is_executable(&borders) {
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
