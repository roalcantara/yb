//! App, browser, Raycast, and Ghostty terminal launch commands.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use yb_core::model::{Display, Window, parse};
use yb_core::rules::{BrowserKind, browser_id_from_plist, browser_kind, new_window_pick};

use crate::ctx::Ctx;
use crate::osascript::{self, GHOSTTY_IS_RUNNING, GHOSTTY_NEW_WINDOW, GHOSTTY_QUICK};

fn run_open(args: &[&str]) -> i32 {
    match Command::new("open").args(args).status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(_) => 127,
    }
}

/// `yb app <name>`: open an app by name.
#[must_use]
pub fn app(name: &str) -> i32 {
    run_open(&["-a", name])
}

/// `yb system` / `yb hotkeys`: open a `kb` Raycast extension screen.
#[must_use]
pub fn kb(screen: &str) -> i32 {
    let url = format!("raycast://extensions/roalcantara/kb/{screen}");
    run_open(&[&url])
}

/// `yb notes`: open Raycast Notes.
#[must_use]
pub fn notes() -> i32 {
    run_open(&["raycast://extensions/raycast/raycast-notes/raycast-notes"])
}

/// `yb quick`: toggle the Ghostty Quick Terminal overlay.
#[must_use]
pub fn quick() -> i32 {
    osascript::run_osascript_quiet(GHOSTTY_QUICK, &[])
}

/// Resolves the default `https` browser bundle identifier (`YB_BROWSER_ID`, else `[browser] id`,
/// else `LaunchServices` plist, else Safari).
#[must_use]
pub fn browser_id(ctx: &Ctx) -> String {
    if let Some(id) = yb_core::settings::pick(
        ctx.env.get_non_empty("YB_BROWSER_ID"),
        ctx.settings.browser.id.as_deref(),
    ) {
        return id.to_owned();
    }
    let plist = ctx
        .env
        .get_non_empty("HOME")
        .map_or_else(PathBuf::new, PathBuf::from)
        .join("Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist");
    Command::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(plist)
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| browser_id_from_plist(&out.stdout))
        .unwrap_or_else(|| "com.apple.safari".to_owned())
}

/// `yb browser [--window]`: open a new tab or new window in the default browser.
#[must_use]
pub fn browser(new_window_flag: bool, ctx: &Ctx) -> i32 {
    let id = browser_id(ctx);
    if new_window_flag {
        browser_window(&id, ctx)
    } else {
        browser_tab(&id)
    }
}

fn browser_tab(id: &str) -> i32 {
    match browser_kind(id) {
        BrowserKind::Firefox => run_open(&["-b", id, "--args", "--new-tab", "about:newtab"]),
        BrowserKind::Safari => {
            let tell = format!(r#"tell application id "{id}""#);
            osascript::run_osascript_quiet(
                &[
                    &tell,
                    "if (count of windows) = 0 then make new document",
                    "tell front window to set current tab to (make new tab)",
                    "activate",
                    "end tell",
                ],
                &[],
            )
        }
        BrowserKind::Chromium => {
            let tell = format!(r#"tell application id "{id}""#);
            osascript::run_osascript_quiet(
                &[
                    &tell,
                    "if (count of windows) = 0 then make new window",
                    "tell front window to make new tab",
                    "activate",
                    "end tell",
                ],
                &[],
            )
        }
    }
}

fn focused_display_index(ctx: &Ctx) -> Option<u32> {
    let raw = ctx.yq(&["query", "--displays", "--display"])?;
    let disp: Display = parse(&raw);
    (disp.index != 0).then_some(disp.index)
}

fn window_ids(ctx: &Ctx, app_filter: Option<&str>) -> Option<Vec<u64>> {
    let raw = ctx.yq(&["query", "--windows"])?;
    if raw.is_empty() {
        return None;
    }
    let windows: Vec<Window> = parse(&raw);
    Some(
        windows
            .into_iter()
            .filter(|w| app_filter.is_none_or(|name| w.app == name))
            .map(|w| w.id)
            .collect(),
    )
}

fn browser_window(id: &str, ctx: &Ctx) -> i32 {
    let (display, before) = if ctx.yabai_present() {
        (focused_display_index(ctx), window_ids(ctx, None))
    } else {
        (None, None)
    };

    let open_rc = if browser_kind(id) == BrowserKind::Safari {
        let make_doc = format!(r#"tell application id "{id}" to make new document"#);
        let activate = format!(r#"tell application id "{id}" to activate"#);
        osascript::run_osascript_quiet(&[&make_doc, &activate], &[])
    } else {
        run_open(&["-nb", id, "--args", "--new-window"])
    };

    if let (Some(target_display), Some(before_ids)) = (display, before) {
        follow_new_window("", &before_ids, target_display, ctx)
    } else {
        open_rc
    }
}

/// `yb term` / `yb nvim`: open a new Ghostty window on the focused screen (optionally running a command).
#[must_use]
pub fn ghostty_window(initial_cmd: Option<&str>, ctx: &Ctx) -> i32 {
    let (display, before) = if ctx.yabai_present() {
        (focused_display_index(ctx), window_ids(ctx, Some("Ghostty")))
    } else {
        (None, None)
    };

    if let Some(d) = display {
        let disp_arg = format!("display={d}");
        let _ = ctx.y(&[
            "rule",
            "--add",
            "--one-shot",
            "label=yb-term",
            "app=^Ghostty$",
            &disp_arg,
        ]);
    }

    let open_rc = ghostty_open(initial_cmd);

    if let (Some(target_display), Some(before_ids)) = (display, before) {
        follow_new_window("Ghostty", &before_ids, target_display, ctx)
    } else {
        open_rc
    }
}

fn ghostty_open(initial_cmd: Option<&str>) -> i32 {
    let running = osascript::run_osascript(GHOSTTY_IS_RUNNING, &[]);
    let is_running = running.code == 0 && String::from_utf8_lossy(&running.stdout).trim() == "true";
    if !is_running {
        let rc = run_open(&["-a", "Ghostty"]);
        if initial_cmd.is_none() {
            return rc;
        }
        thread::sleep(Duration::from_secs(1));
    }

    if let Some(cmd) = initial_cmd {
        let input_line = format!(r#"set initial input of cfg to "{cmd}" & return"#);
        osascript::run_osascript_quiet(
            &[
                r#"tell application "Ghostty""#,
                "set cfg to new surface configuration",
                &input_line,
                "new window with configuration cfg",
                "end tell",
            ],
            &[],
        )
    } else {
        osascript::run_osascript_quiet(GHOSTTY_NEW_WINDOW, &[])
    }
}

fn poll_new_window(app: &str, before: &[u64], ctx: &Ctx) -> Option<(u64, u32, bool)> {
    let steps = ctx.wait_steps();
    for _ in 0..steps {
        if let Some(raw) = ctx.yq(&["query", "--windows"]) {
            let windows: Vec<Window> = parse(&raw);
            if let Some(found) = new_window_pick(app, before, &windows) {
                return Some(found);
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    None
}

fn follow_new_window(app: &str, before: &[u64], target_display: u32, ctx: &Ctx) -> i32 {
    let Some((id, display, _floating)) = poll_new_window(app, before, ctx) else {
        return 0;
    };
    let id_str = id.to_string();
    if display != target_display {
        let disp_str = target_display.to_string();
        let _ = ctx.y(&["window", &id_str, "--display", &disp_str]);
    }
    ctx.y(&["window", "--focus", &id_str]).err().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::browser_id;
    use crate::ctx::Ctx;
    use crate::env::Env;
    use crate::paths::config_file;
    use crate::yabai::{Output, Yabai};

    struct NoYabai(PathBuf);

    impl Yabai for NoYabai {
        fn send(&self, _args: &[&str]) -> Output {
            Output {
                code: 1,
                stdout: Vec::new(),
                stderr: Vec::new(),
            }
        }

        fn bin(&self) -> &Path {
            &self.0
        }
    }

    fn ctx_with(home: &Path, env_id: Option<&str>, config: Option<&str>) -> Ctx {
        let mut env = Env::default()
            .with("HOME", home.to_str().unwrap())
            .with("YB_YABAI", "/nonexistent/yabai");
        if let Some(value) = env_id {
            env = env.with("YB_BROWSER_ID", value);
        }
        if let Some(text) = config {
            let path = config_file(&env);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        Ctx::with_yabai(
            env,
            &["browser".to_owned()],
            Box::new(NoYabai(PathBuf::from("/nonexistent/yabai"))),
        )
    }

    #[test]
    fn browser_env_wins_over_config_and_default() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(
            dir.path(),
            Some("com.env.browser"),
            Some("[browser]\nid = \"com.file.browser\"\n"),
        );
        assert_eq!(browser_id(&ctx), "com.env.browser");
    }

    #[test]
    fn browser_config_wins_over_default_and_empty_env_counts_as_unset() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(dir.path(), Some(""), Some("[browser]\nid = \"com.file.browser\"\n"));
        assert_eq!(browser_id(&ctx), "com.file.browser");
    }

    #[test]
    fn browser_default_is_safari_without_plist() {
        let dir = TempDir::new().unwrap();
        let ctx = ctx_with(dir.path(), None, None);
        assert_eq!(browser_id(&ctx), "com.apple.safari");
    }
}
