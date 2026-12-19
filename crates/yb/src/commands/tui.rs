//! `yb tui`: floating, centred Ghostty window for a named TUI command.

use std::io::{self, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

use yb_core::model::{Display, Window, parse};
use yb_core::rules::{floor_i64, parse_positive_points, tui_grid, tui_line, tui_needs_fix, tui_path, tui_window_pick};

use crate::ctx::Ctx;
use crate::osascript::{self, GHOSTTY_COUNT_WINDOWS, GHOSTTY_IS_RUNNING, GHOSTTY_TUI_CREATE, GHOSTTY_TUI_PREPARE};

struct DisplayGeom {
    index: u32,
    x0: i64,
    y0: i64,
    w: i64,
    h: i64,
}

fn parse_display_geom(raw: &[u8]) -> Option<DisplayGeom> {
    let d: Display = yb_core::model::try_parse(raw)?;
    let dg = DisplayGeom {
        index: d.index,
        x0: floor_i64(d.frame.x),
        y0: floor_i64(d.frame.y),
        w: floor_i64(d.frame.w),
        h: floor_i64(d.frame.h),
    };
    if dg.index == 0 || dg.w <= 0 || dg.h <= 0 {
        return None;
    }
    Some(dg)
}

/// Runs `yb tui <name> --command <command> [--width <w>] [--height <h>] [--pause]`.
#[must_use]
pub fn run(name: &str, command: &str, width_raw: &str, height_raw: &str, pause: bool, ctx: &Ctx) -> i32 {
    let Some(width) = parse_positive_points(width_raw) else {
        let _ = writeln!(io::stderr().lock(), "yb tui: --width must be a whole number of points");
        return 1;
    };
    let Some(height) = parse_positive_points(height_raw) else {
        let _ = writeln!(io::stderr().lock(), "yb tui: --height must be a whole number of points");
        return 1;
    };

    if !ghostty_tui_ready(ctx) {
        return 1;
    }

    let title = format!("tui:{name}");
    match ghostty_tui_prepare(&title) {
        Ok(true) => return 0,
        Ok(false) => {}
        Err(rc) => return rc,
    }

    let mut geom: Option<DisplayGeom> = None;
    let mut before: Vec<u64> = Vec::new();
    if ctx.yabai_present()
        && let Some(raw_display) = ctx.yq(&["query", "--displays", "--display"])
        && let Some(dg) = parse_display_geom(&raw_display)
    {
        if let Some(raw_windows) = ctx.yq(&["query", "--windows"]) {
            let windows: Vec<Window> = parse(&raw_windows);
            before = windows
                .into_iter()
                .filter(|w| w.app == "Ghostty")
                .map(|w| w.id)
                .collect();
        }
        let label = format!("label=tui-{name}");
        let disp_arg = format!("display={}", dg.index);
        let grid_arg = tui_grid(dg.h, dg.w, width, height);
        let _ = ctx.y(&[
            "rule",
            "--add",
            "--one-shot",
            &label,
            "app=^Ghostty$",
            "manage=off",
            &disp_arg,
            &grid_arg,
        ]);
        geom = Some(dg);
    }

    let line = tui_line(command, pause);
    let home = ctx.env.get("HOME").unwrap_or_default();
    let path = tui_path(home);
    if osascript::run_osascript_quiet(GHOSTTY_TUI_CREATE, &[&line, &title, &path]) != 0 {
        if geom.is_some() {
            let rule_label = format!("tui-{name}");
            let _ = ctx.yq(&["rule", "--remove", &rule_label]);
        }
        return 1;
    }

    let Some(dg) = geom else {
        return 0;
    };
    tui_place(name, &title, &before, &dg, width, height, ctx)
}

fn ghostty_tui_ready(ctx: &Ctx) -> bool {
    let running = osascript::run_osascript(GHOSTTY_IS_RUNNING, &[]);
    let is_running = running.code == 0 && String::from_utf8_lossy(&running.stdout).trim() == "true";
    if !is_running {
        let _ = Command::new("open")
            .args(["-a", "Ghostty", "--args", "--initial-window=false"])
            .status();
        ctx.sleep_secs("YB_TUI_LAUNCH_WAIT", 1.0);
    }

    if osascript::run_osascript_quiet(GHOSTTY_COUNT_WINDOWS, &[]) != 0 {
        let _ = writeln!(
            io::stderr().lock(),
            "yb tui: Ghostty AppleScript is unavailable; allow Automation access and use Ghostty 1.3 or newer"
        );
        ctx.trace("tui: Ghostty AppleScript is unavailable");
        return false;
    }
    true
}

fn ghostty_tui_prepare(title: &str) -> Result<bool, i32> {
    let out = osascript::run_osascript(GHOSTTY_TUI_PREPARE, &[title]);
    if out.code != 0 {
        if !out.stderr.is_empty() {
            let _ = io::stderr().lock().write_all(&out.stderr);
        }
        return Err(out.code);
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim() == "true")
}

fn poll_tui_window(title: &str, before: &[u64], ctx: &Ctx) -> Option<(u64, u32, i64, i64)> {
    let steps = ctx.wait_steps();
    for _ in 0..steps {
        if let Some(raw) = ctx.yq(&["query", "--windows"]) {
            let windows: Vec<Window> = parse(&raw);
            if let Some(found) = tui_window_pick(title, before, &windows) {
                return Some(found);
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
    None
}

fn tui_place(name: &str, title: &str, before: &[u64], dg: &DisplayGeom, width: i64, height: i64, ctx: &Ctx) -> i32 {
    let Some((id, on, fw, fh)) = poll_tui_window(title, before, ctx) else {
        let rule_label = format!("tui-{name}");
        let _ = ctx.yq(&["rule", "--remove", &rule_label]);
        ctx.trace(&format!("tui: could not correlate {title}; Ghostty window left open"));
        return 0;
    };

    let id_str = id.to_string();
    if tui_needs_fix(on, dg.index, fw, fh, width, height) {
        if on != dg.index {
            let disp_str = dg.index.to_string();
            let _ = ctx.y(&["window", &id_str, "--display", &disp_str]);
        }
        let resize_arg = format!("abs:{width}:{height}");
        let _ = ctx.y(&["window", &id_str, "--resize", &resize_arg]);
        let move_arg = format!("abs:{}:{}", dg.x0 + (dg.w - width) / 2, dg.y0 + (dg.h - height) / 2);
        let _ = ctx.y(&["window", &id_str, "--move", &move_arg]);
    }

    let _ = ctx.y(&["window", "--focus", &id_str]);
    ctx.sleep_secs("YB_TUI_SETTLE", 0.25);

    let focused_id = ctx
        .yq(&["query", "--windows", "--window"])
        .map_or(0, |raw| parse::<Window>(&raw).id);
    if focused_id != id {
        let _ = ctx.y(&["window", "--focus", &id_str]);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::parse_display_geom;

    #[test]
    fn parse_display_geom_rejects_empty_and_zero_geometry() {
        assert!(parse_display_geom(b"").is_none());
        assert!(parse_display_geom(b"{}").is_none());
        assert!(parse_display_geom(b"not json").is_none());
        assert!(parse_display_geom(br#"{"index":0,"frame":{"x":0,"y":0,"w":1440,"h":900}}"#).is_none());
        assert!(parse_display_geom(br#"{"index":1,"frame":{"x":0,"y":0,"w":0,"h":900}}"#).is_none());

        let dg = parse_display_geom(br#"{"index":2,"frame":{"x":100.9,"y":20.1,"w":2560,"h":1440}}"#).unwrap();
        assert_eq!((dg.index, dg.x0, dg.y0, dg.w, dg.h), (2, 100, 20, 2560, 1440));
    }
}
