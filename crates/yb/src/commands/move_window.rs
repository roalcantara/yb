//! `yb move <n> [--stay]`: move the focused window to space `s<n>` (handling macOS cross-display moves).

use std::thread;
use std::time::Duration;

use yb_core::model::{Display, Space, Window, parse};
use yb_core::placement::move_plan;

use crate::ctx::Ctx;

/// Polls until `window_id` reports `space == target_space`, up to `YB_WAIT_STEPS` (50 ms apart).
fn window_on(window_id: u64, target_space: u32, ctx: &Ctx) -> bool {
    let id_str = window_id.to_string();
    let steps = ctx.wait_steps();
    for _ in 0..steps {
        if let Some(raw) = ctx.yq(&["query", "--windows", "--window", &id_str]) {
            let win: Window = parse(&raw);
            if win.space == target_space {
                return true;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Runs `yb move <n> [--stay]`.
#[must_use]
pub fn run(n: &str, stay: bool, ctx: &Ctx) -> i32 {
    let label = format!("s{n}");
    let raw_win = match ctx.y(&["query", "--windows", "--window"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let raw_spaces = match ctx.y(&["query", "--spaces"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let raw_displays = match ctx.y(&["query", "--displays"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };

    let win: Window = parse(&raw_win);
    let spaces: Vec<Space> = parse(&raw_spaces);
    let displays: Vec<Display> = parse(&raw_displays);

    let Some(plan) = move_plan(&label, &win, &spaces, &displays) else {
        ctx.log(&format!("no space labelled {label}; run yb spaces"));
        return 1;
    };

    let id_str = plan.id.to_string();
    if plan.via != 0 {
        let step = if let Some(point) = &plan.point {
            ctx.y(&["window", &id_str, "--move", point])
        } else {
            let via_str = plan.via.to_string();
            ctx.y(&["window", &id_str, "--space", &via_str])
        };
        if let Err(rc) = step {
            return rc;
        }
        if !window_on(plan.id, plan.via, ctx) {
            ctx.log(&format!("window {} did not reach the other screen", plan.id));
        }
    }

    if plan.via != plan.to {
        let to_str = plan.to.to_string();
        if let Err(rc) = ctx.y(&["window", &id_str, "--space", &to_str]) {
            return rc;
        }
    }

    if !window_on(plan.id, plan.to, ctx) {
        ctx.log(&format!(
            "window {} did not reach {label} (macOS refused the move? see docs/TILING.md)",
            plan.id
        ));
        return 1;
    }

    if !stay && let Err(rc) = ctx.y(&["space", "--focus", &label]) {
        return rc;
    }

    0
}
