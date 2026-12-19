//! `yb`: native macOS window-management CLI for `yabai`.

mod cli;
mod env;
mod yabai;

use std::io::{self, Write};
use std::process::ExitCode;

use cli::{Command, YbCli};

fn main() -> ExitCode {
    let cli = YbCli::parse();
    match cli.command {
        Command::Completion(completion) => {
            let mut out = io::stdout().lock();
            let mut err = io::stderr().lock();
            if let Err(error) = completion.run_split("yb", &mut out, &mut err) {
                let _ = writeln!(err, "yb: {error}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        cmd => {
            let mut err = io::stderr().lock();
            let _ = writeln!(err, "yb: {} is not ported yet", cmd.name());
            ExitCode::FAILURE
        }
    }
}
