//! `yb spaces`: keep ten labelled spaces (`s1`–`s5` built-in, `s6`–`s10` external).

use std::fs::{self, File, OpenOptions};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use yb_core::model::{Display, Space, Window, parse};
use yb_core::spaces::{next_step, spaces_plan};

use crate::ctx::Ctx;

/// Acquires an exclusive lock on `path`, polling every 100 ms up to 30 s.
fn acquire_lock(path: &Path) -> Option<File> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = OpenOptions::new().create(true).append(true).open(path).ok()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if file.try_lock().is_ok() {
            return Some(file);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn trim_newlines(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && matches!(bytes[end - 1], b'\n' | b'\r') {
        end -= 1;
    }
    &bytes[..end]
}

/// Runs `yb spaces` to reconcile spaces with the display layout.
#[must_use]
pub fn run(ctx: &Ctx) -> i32 {
    let builtin = ctx.builtin_display();
    let raw_displays = match ctx.y(&["query", "--displays"]) {
        Ok(bytes) => bytes,
        Err(rc) => return rc,
    };
    let mut displays: Vec<Display> = parse(&raw_displays);
    let plan = spaces_plan(&displays, &builtin);

    let lock_path = ctx.state_dir().join("yb-spaces.lock");
    let Some(_lock_guard) = acquire_lock(&lock_path) else {
        ctx.log("another yb spaces run held the lock for 30 s");
        return 1;
    };

    let mut labels_only = false;
    let mut stale_tries: u32 = 0;

    for _ in 0..60 {
        let raw_spaces = match ctx.y(&["query", "--spaces"]) {
            Ok(bytes) => bytes,
            Err(rc) => return rc,
        };
        let raw_windows = match ctx.y(&["query", "--windows"]) {
            Ok(bytes) => bytes,
            Err(rc) => return rc,
        };
        let spaces: Vec<Space> = parse(&raw_spaces);
        let windows: Vec<Window> = parse(&raw_windows);

        let has_stale_display = spaces.iter().any(|sp| !displays.iter().any(|d| d.index == sp.display));
        if has_stale_display {
            stale_tries += 1;
            if stale_tries > 6 {
                ctx.log("spaces still on a screen yabai no longer reports");
                return 1;
            }
            ctx.sleep_secs("DOTS_SPACES_WAIT", 0.5);
            let refreshed = match ctx.y(&["query", "--displays"]) {
                Ok(bytes) => bytes,
                Err(rc) => return rc,
            };
            displays = parse(&refreshed);
            continue;
        }

        let Some(next) = next_step(&spaces, &windows, &plan, labels_only) else {
            return 0;
        };

        let refs: Vec<&str> = next.iter().map(String::as_str).collect();
        let is_label = refs.get(2).copied() == Some("--label");

        let mut failed = ctx.y(&refs).is_err();
        if !failed && !is_label {
            match ctx.y(&["query", "--spaces"]) {
                Ok(after) if trim_newlines(&after) == trim_newlines(&raw_spaces) => {
                    ctx.log(&format!("yabai -m {} had no effect", refs.join(" ")));
                    failed = true;
                }
                Ok(_) => {}
                Err(_) => {
                    failed = true;
                }
            }
        }

        if failed {
            if refs.first().copied() == Some("space") && is_label {
                return 1;
            }
            if labels_only {
                return 1;
            }
            ctx.log("falling back to labelling the existing spaces");
            labels_only = true;
        }
    }

    ctx.log("spaces did not settle after 60 steps");
    1
}
