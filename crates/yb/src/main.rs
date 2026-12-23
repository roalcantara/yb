//! `yb`: native macOS window-management CLI for `yabai`.

mod border;
mod cli;
mod commands;
mod config;
mod ctx;
mod env;
mod migrate;
mod osascript;
mod paths;
mod trace;
mod yabai;

use std::io::{self, Write};
use std::process::ExitCode;

use yb_core::lines::key_line;

use cli::{Command, YbCli};
use ctx::Ctx;
use env::Env;

/// Commands that run without requiring the `yabai` executable to exist up front.
const fn skips_yabai_preflight(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::App { .. }
            | Command::Browser { .. }
            | Command::Term
            | Command::Nvim
            | Command::System
            | Command::Hotkeys
            | Command::Notes
            | Command::Tui { .. }
            | Command::Bar { .. }
            | Command::Log { .. }
            | Command::Sa
            | Command::Update
            | Command::Use { .. }
            | Command::Which
            | Command::Completion(_)
    )
}

/// Commands that do not emit the closing key trace line.
const fn skips_closing_trace(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::Bar { .. }
            | Command::Log { .. }
            | Command::Event { .. }
            | Command::LoadSa
            | Command::Border
            | Command::Which
            | Command::Completion(_)
    )
}

fn exit_code_from_i32(rc: i32) -> ExitCode {
    u8::try_from(rc).map_or(ExitCode::FAILURE, ExitCode::from)
}

fn main() -> ExitCode {
    // `args()` panics on an argument that is not UTF-8; usage-rs parses the OS strings itself.
    let raw_args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let cli = YbCli::parse();

    if let Command::Completion(completion) = &cli.command {
        let mut out = io::stdout().lock();
        let mut err = io::stderr().lock();
        if let Err(error) = completion.run_split("yb", &mut out, &mut err) {
            let _ = writeln!(err, "yb: {error}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let env = Env::from_os();
    migrate::migrate_state(&env);
    let ctx = Ctx::new(env, &raw_args);

    if !skips_yabai_preflight(&cli.command) && !ctx.yabai_present() {
        let bin = ctx.yabai.bin().display();
        ctx.log(&format!("yabai not found at {bin}"));
        let _ = writeln!(io::stderr().lock(), "yb: yabai not found at {bin}");
        return ExitCode::FAILURE;
    }

    let rc = commands::run(&cli.command, &ctx);

    if !skips_closing_trace(&cli.command) {
        let trace_where = ctx.env.get("YB_TRACE_WHERE") != Some("0");
        let now_where = if trace_where && ctx.yabai_present() {
            ctx.current_where()
        } else {
            None
        };
        let key = ctx.env.get_non_empty("YB_KEY").unwrap_or("cli");
        ctx.trace(&key_line(key, &ctx.args, rc, now_where.as_deref()));
    }

    exit_code_from_i32(rc)
}
