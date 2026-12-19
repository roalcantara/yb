//! `yb bar [--svg <colour>]`: `SwiftBar` space-strip plugin output.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use yb_core::bar::{BarItem, bar_menu, bar_model, bar_svg, bar_symbols};
use yb_core::model::{Display, Space, Window, parse};

use crate::ctx::Ctx;

const SF_CONFIG_JSON: &str = r#"{"renderingMode":"Palette","scale":"large","weight":"bold"}"#;

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

fn fetch_bar_model(ctx: &Ctx) -> Option<Vec<BarItem>> {
    let raw_spaces = ctx.yq(&["query", "--spaces"])?;
    let raw_displays = ctx.yq(&["query", "--displays"])?;
    if raw_spaces.is_empty() || raw_displays.is_empty() {
        return None;
    }
    let spaces: Vec<Space> = parse(&raw_spaces);
    let displays: Vec<Display> = parse(&raw_displays);
    let windows: Vec<Window> = ctx.yq(&["query", "--windows"]).map_or_else(Vec::new, |raw| parse(&raw));
    let builtin = ctx.builtin_display();
    Some(bar_model(&spaces, &displays, &windows, &builtin))
}

fn bar_image(model: &[BarItem], ctx: &Ctx) -> Option<String> {
    let resvg = ctx.env.get_non_empty("DOTS_RESVG").unwrap_or("/opt/homebrew/bin/resvg");
    if !is_executable(Path::new(resvg)) {
        return None;
    }
    let dir = tempfile::tempdir().ok()?;
    let svg_path = dir.path().join("strip.svg");
    let png_path = dir.path().join("strip.png");
    let mut encoded: Vec<String> = Vec::with_capacity(2);

    for colour in ["#000000", "#ffffff"] {
        let mut svg = bar_svg(model, colour);
        svg.push('\n');
        fs::write(&svg_path, svg.as_bytes()).ok()?;

        let status = Command::new(resvg)
            .arg(&svg_path)
            .arg(&png_path)
            .stderr(Stdio::null())
            .status()
            .ok()?;
        if !status.success() {
            return None;
        }

        let _ = Command::new("sips")
            .args(["-s", "dpiWidth", "144", "-s", "dpiHeight", "144"])
            .arg(&png_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        let png = fs::read(&png_path).ok()?;
        encoded.push(STANDARD.encode(png));
    }

    Some(format!("| image={},{}", encoded[0], encoded[1]))
}

/// Runs `yb bar [--svg <colour>]`.
#[must_use]
pub fn run(svg_colour: Option<&str>, ctx: &Ctx) -> i32 {
    let mut out = io::stdout().lock();
    let model = if ctx.yabai_present() {
        fetch_bar_model(ctx)
    } else {
        None
    };

    let Some(model) = model else {
        let _ = writeln!(out, "· | symbolize=false");
        let _ = writeln!(out, "---");
        let _ = writeln!(out, "yabai is not answering");
        return 0;
    };

    if let Some(colour) = svg_colour {
        let _ = writeln!(out, "{}", bar_svg(&model, colour));
        return 0;
    }

    if let Some(image_line) = bar_image(&model, ctx) {
        let _ = writeln!(out, "{image_line}");
    } else {
        let cfg = STANDARD.encode(SF_CONFIG_JSON.as_bytes());
        let _ = writeln!(out, "{}", bar_symbols(&model, &cfg));
    }

    let _ = writeln!(out, "---");
    let home = ctx.env.get("HOME").unwrap_or_default();
    let yb_path = format!("{home}/.local/bin/yb");
    let menu = bar_menu(&model, &yb_path);
    if !menu.is_empty() {
        let _ = writeln!(out, "{menu}");
    }
    0
}
