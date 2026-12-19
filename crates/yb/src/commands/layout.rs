//! Layout commands: `split`, `arrange`, and `layout` (with Raycast HUD).

use std::process::Command;

use yb_core::model::{Space, Window, parse};
use yb_core::rules::{arrange_plan, hud_uri};

use crate::ctx::Ctx;

/// `yb split [vertical|horizontal]`: toggle split, or set it only when current split differs and is not `none`.
#[must_use]
pub fn split(orientation: Option<&str>, ctx: &Ctx) -> i32 {
    let Some(target) = orientation else {
        return ctx.y(&["window", "--toggle", "split"]).err().unwrap_or(0);
    };
    let raw = match ctx.y(&["query", "--windows", "--window"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let win: Window = parse(&raw);
    let current = win.split_type.as_deref().unwrap_or("none");
    if current == "none" || current == target {
        return 0;
    }
    ctx.y(&["window", "--toggle", "split"]).err().unwrap_or(0)
}

/// `yb arrange <left|right|up|down>`.
#[must_use]
pub fn arrange(dir: &str, ctx: &Ctx) -> i32 {
    let raw = match ctx.y(&["query", "--windows", "--window"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let win: Window = parse(&raw);
    let Some(plan) = arrange_plan(dir, &win) else {
        return 0;
    };
    if plan.toggle_split
        && let Err(rc) = ctx.y(&["window", "--toggle", "split"])
    {
        return rc;
    }
    if let Some(toward) = plan.swap
        && ctx.yq(&["window", "--swap", "sibling"]).is_none()
        && let Err(rc) = ctx.y(&["window", "--swap", toward])
    {
        return rc;
    }
    0
}

/// Best-effort Raycast HUD notification; failure is logged and never fails the caller.
pub fn hud(text: &str, ctx: &Ctx) {
    let url = format!(
        "raycast://extensions/roalcantara/kb/hud.screen?arguments={}",
        hud_uri(text)
    );
    match Command::new("open").args(["-g", &url]).status() {
        Ok(st) if st.success() => {}
        Ok(st) => {
            let rc = st.code().unwrap_or(1);
            ctx.log(&format!("hud: open exited {rc}"));
        }
        Err(_) => {
            ctx.log("hud: open exited 127");
        }
    }
}

/// `yb layout`: toggle the current space between `bsp` and `float` (any other layout returns to `bsp`).
#[must_use]
pub fn toggle_layout(ctx: &Ctx) -> i32 {
    let raw = match ctx.y(&["query", "--spaces", "--space"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let space: Space = parse(&raw);
    let current = if space.r#type.is_empty() {
        "bsp"
    } else {
        space.r#type.as_str()
    };
    let next = if current == "bsp" { "float" } else { "bsp" };
    if let Err(rc) = ctx.y(&["space", "--layout", next]) {
        return rc;
    }
    hud(if next == "float" { "Floating" } else { "Tiled" }, ctx);
    0
}
