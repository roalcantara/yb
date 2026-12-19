//! `yb`: native macOS window-management CLI for `yabai`.

mod env;
mod yabai;

use std::io::{self, Write};
use std::process::ExitCode;

const VERSION: &str = match option_env!("YB_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let mut out = io::stdout().lock();
        if writeln!(out, "yb {VERSION}").is_err() {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
