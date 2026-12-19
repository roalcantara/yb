//! Command dispatcher shared across all subcommands.

mod spaces_keys;
mod windows;

use std::io::{self, Write};

use crate::cli::Command;
use crate::ctx::Ctx;

/// Dispatches a parsed subcommand and returns its process exit code.
#[must_use]
pub fn run(cmd: &Command, ctx: &Ctx) -> i32 {
    match cmd {
        Command::Space { target } => spaces_keys::space(target, ctx),
        Command::Focus { dir } => windows::focus(dir, ctx),
        Command::Swap { dir } => windows::swap(dir, ctx),
        Command::SendDisplay { dir } => windows::send_display(dir, ctx),
        Command::Screen { dir } => windows::screen(dir, ctx),
        Command::Split { orientation: None } => ctx.y(&["window", "--toggle", "split"]).err().unwrap_or(0),
        Command::Float => windows::float(ctx),
        Command::Pin => windows::pin(ctx),
        Command::Zoom { kind } => windows::zoom(kind, ctx),
        Command::Scratchpad { send } => windows::scratchpad(*send, ctx),
        Command::Resize { step } => windows::resize(step, ctx),
        Command::Balance => windows::balance(ctx),
        Command::Rotate { direction } => windows::rotate(direction, ctx),
        Command::Close => windows::close(ctx),
        other => {
            let _ = writeln!(io::stderr().lock(), "yb: {} is not ported yet", other.name());
            1
        }
    }
}
