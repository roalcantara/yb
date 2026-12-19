//! Command dispatcher shared across all subcommands.

mod apps;
mod bar;
mod layout;
mod sa;
mod spaces_keys;
mod spaces_sync;
mod tui;
mod windows;

use std::io::{self, Write};

use crate::border;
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
        Command::Border => border::run(ctx),
        Command::Split { orientation } => layout::split(orientation.as_deref(), ctx),
        Command::Arrange { dir } => layout::arrange(dir, ctx),
        Command::Layout => layout::toggle_layout(ctx),
        Command::Float => windows::float(ctx),
        Command::Pin => windows::pin(ctx),
        Command::Zoom { kind } => windows::zoom(kind, ctx),
        Command::Scratchpad { send } => windows::scratchpad(*send, ctx),
        Command::Resize { step } => windows::resize(step, ctx),
        Command::Balance => windows::balance(ctx),
        Command::Rotate { direction } => windows::rotate(direction, ctx),
        Command::Close => windows::close(ctx),
        Command::App { name } => apps::app(name),
        Command::Browser { window } => apps::browser(*window, ctx),
        Command::Term => apps::ghostty_window(None, ctx),
        Command::Quick => apps::quick(),
        Command::Nvim => apps::ghostty_window(Some("nvim"), ctx),
        Command::System => apps::kb("system.screen"),
        Command::Hotkeys => apps::kb("hotkeys.screen"),
        Command::Notes => apps::notes(),
        Command::Tui {
            name,
            command,
            width,
            height,
            pause,
        } => tui::run(name, command, width, height, *pause, ctx),
        Command::Bar { svg } => bar::run(svg.as_deref(), ctx),
        Command::Spaces => spaces_sync::run(ctx),
        Command::Sa | Command::Update => sa::setup_sa(ctx),
        Command::Use { bin } => sa::use_yabai(bin, ctx),
        Command::Run => sa::run_yabai(ctx),
        Command::LoadSa => sa::load_sa(ctx),
        other => {
            let _ = writeln!(io::stderr().lock(), "yb: {} is not ported yet", other.name());
            1
        }
    }
}
