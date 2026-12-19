//! Command dispatcher shared across all subcommands.

use std::io::{self, Write};

use crate::cli::Command;
use crate::ctx::Ctx;

/// Dispatches a parsed subcommand and returns its process exit code.
#[must_use]
pub fn run(cmd: &Command, ctx: &Ctx) -> i32 {
    match cmd {
        Command::Close => match ctx.y(&["window", "--close"]) {
            Ok(_) => 0,
            Err(rc) => rc,
        },
        other => {
            let _ = writeln!(io::stderr().lock(), "yb: {} is not ported yet", other.name());
            1
        }
    }
}
