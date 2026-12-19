//! `yb event <name>` and `yb log [-f]`.

use std::process::{Command, Stdio};

use yb_core::model::{Window, parse};

use crate::ctx::Ctx;

/// `yb event <name>`: record a yabai signal event into `tiling.log`.
#[must_use]
pub fn trace_event(name: &str, ctx: &Ctx) -> i32 {
    let detail = match name {
        "window_created" | "window_focused" | "application_front_switched" => {
            let raw = match ctx.env.get_non_empty("YABAI_WINDOW_ID") {
                Some(wid) => ctx.yq(&["query", "--windows", "--window", wid]),
                None => ctx.yq(&["query", "--windows", "--window"]),
            };
            match raw {
                Some(bytes) if !bytes.is_empty() => {
                    let win: Window = parse(&bytes);
                    let app = if win.app.is_empty() { "?" } else { &win.app };
                    let id = if win.id == 0 {
                        "?".to_owned()
                    } else {
                        win.id.to_string()
                    };
                    let space = if win.space == 0 {
                        "?".to_owned()
                    } else {
                        win.space.to_string()
                    };
                    let display = if win.display == 0 {
                        "?".to_owned()
                    } else {
                        win.display.to_string()
                    };
                    format!("{app} #{id} on space {space}, display {display}")
                }
                _ => "?".to_owned(),
            }
        }
        "window_destroyed" => format!("#{}", ctx.env.get_non_empty("YABAI_WINDOW_ID").unwrap_or("?")),
        _ => format!("now {}", ctx.current_where().unwrap_or_default()),
    };

    ctx.trace(&format!("[yabai] [{name}] {detail}"));
    0
}

/// `yb log [-f]`: show (or follow) the last 50 lines of `tiling.log`.
#[must_use]
pub fn show_log(follow: bool, ctx: &Ctx) -> i32 {
    let tracefile = ctx.state_dir().join("tiling.log");
    let mut cmd = Command::new("tail");
    cmd.args(["-n", "50"]);
    if follow {
        cmd.arg("-f");
    } else {
        cmd.stderr(Stdio::null());
    }
    cmd.arg(tracefile);
    match cmd.status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => 127,
    }
}
