//! Window and display action commands (`focus`, `swap`, `send-display`, `screen`, `float`, `pin`,
//! `zoom`, `scratchpad`, `resize`, `balance`, `rotate`, `close`).

use yb_core::model::{Window, parse};
use yb_core::rules::{resize_steps, rotate_degrees};

use crate::ctx::Ctx;

/// Runs a single `ctx.y(...)` call and converts its result into a process exit code.
fn status(res: Result<Vec<u8>, i32>) -> i32 {
    res.err().unwrap_or(0)
}

#[must_use]
pub fn focus(dir: &str, ctx: &Ctx) -> i32 {
    if ctx.yq(&["window", "--focus", dir]).is_some() {
        0
    } else {
        status(ctx.y(&["display", "--focus", dir]))
    }
}

#[must_use]
pub fn swap(dir: &str, ctx: &Ctx) -> i32 {
    status(ctx.y(&["window", "--swap", dir]))
}

#[must_use]
pub fn send_display(dir: &str, ctx: &Ctx) -> i32 {
    if let Err(rc) = ctx.y(&["window", "--display", dir]) {
        return rc;
    }
    status(ctx.y(&["display", "--focus", dir]))
}

#[must_use]
pub fn screen(dir: &str, ctx: &Ctx) -> i32 {
    status(ctx.y(&["display", "--focus", dir]))
}

#[must_use]
pub fn float(ctx: &Ctx) -> i32 {
    status(ctx.y(&["window", "--toggle", "float"]))
}

#[must_use]
pub fn pin(ctx: &Ctx) -> i32 {
    let raw = match ctx.y(&["query", "--windows", "--window"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let win: Window = parse(&raw);
    if win.is_sticky {
        if let Err(rc) = ctx.y(&["window", "--toggle", "sticky"]) {
            return rc;
        }
        if let Err(rc) = ctx.y(&["window", "--toggle", "float"]) {
            return rc;
        }
        status(ctx.y(&["window", "--sub-layer", "auto"]))
    } else {
        if let Err(rc) = ctx.y(&["window", "--toggle", "float"]) {
            return rc;
        }
        if let Err(rc) = ctx.y(&["window", "--toggle", "sticky"]) {
            return rc;
        }
        status(ctx.y(&["window", "--sub-layer", "above"]))
    }
}

#[must_use]
pub fn zoom(kind: &str, ctx: &Ctx) -> i32 {
    let arg = if kind == "full" {
        "zoom-fullscreen"
    } else {
        "zoom-parent"
    };
    if let Err(rc) = ctx.y(&["window", "--toggle", arg]) {
        return rc;
    }
    crate::border::run(ctx)
}

#[must_use]
pub fn scratchpad(send: bool, ctx: &Ctx) -> i32 {
    if send {
        status(ctx.y(&["window", "--scratchpad", "scratch"]))
    } else {
        status(ctx.y(&["window", "--toggle", "scratch"]))
    }
}

#[must_use]
pub fn resize(step: &str, ctx: &Ctx) -> i32 {
    let (far, near) = resize_steps(step);
    if ctx.yq(&["window", "--resize", far]).is_some() {
        0
    } else {
        status(ctx.y(&["window", "--resize", near]))
    }
}

#[must_use]
pub fn balance(ctx: &Ctx) -> i32 {
    status(ctx.y(&["space", "--balance"]))
}

#[must_use]
pub fn rotate(direction: &str, ctx: &Ctx) -> i32 {
    status(ctx.y(&["space", "--rotate", rotate_degrees(direction)]))
}

#[must_use]
pub fn close(ctx: &Ctx) -> i32 {
    status(ctx.y(&["window", "--close"]))
}
