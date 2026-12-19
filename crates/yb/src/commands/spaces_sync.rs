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
    let mut plan = spaces_plan(&displays, &builtin);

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
            plan = spaces_plan(&displays, &builtin);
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
                Err(rc) => return rc,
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

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use tempfile::TempDir;

    use super::run;
    use crate::ctx::Ctx;
    use crate::env::Env;
    use crate::yabai::{Output, Yabai};

    struct ScriptedYabai {
        bin: PathBuf,
        calls: Mutex<Vec<Vec<String>>>,
        replies: Mutex<VecDeque<Output>>,
    }

    impl ScriptedYabai {
        fn new(replies: Vec<Output>) -> Self {
            Self {
                bin: PathBuf::from("/bin/true"),
                calls: Mutex::new(Vec::new()),
                replies: Mutex::new(replies.into()),
            }
        }
    }

    impl Yabai for ScriptedYabai {
        fn send(&self, args: &[&str]) -> Output {
            self.calls
                .lock()
                .unwrap()
                .push(args.iter().map(|s| (*s).to_owned()).collect());
            self.replies.lock().unwrap().pop_front().unwrap_or(Output {
                code: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn bin(&self) -> &Path {
            &self.bin
        }
    }

    fn ok_json(json: &str) -> Output {
        Output {
            code: 0,
            stdout: json.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    fn two_screen_settled_spaces() -> String {
        let mut items = Vec::new();
        for i in 1..=5 {
            items.push(format!(r#"{{"index":{i},"label":"s{i}","display":1}}"#));
        }
        for i in 6..=10 {
            items.push(format!(r#"{{"index":{i},"label":"s{i}","display":2}}"#));
        }
        format!("[{}]", items.join(","))
    }

    #[test]
    fn stale_display_refresh_recomputes_plan() {
        let dir = TempDir::new().unwrap();
        let displays_json = dir.path().join("displays.json");
        fs::write(
            &displays_json,
            r#"{"SPDisplaysDataType":[{"spdisplays_ndrvs":[{"spdisplays_connection_type":"spdisplays_internal","_spdisplays_displayID":"10"}]}]}"#,
        )
        .unwrap();

        // Initial query --displays only sees display 1.
        // Loop 1: spaces already has s1..s5 on display 1 and s6..s10 on display 2 -> stale display!
        // Refresh returns displays 1 (built-in) and 2 (external).
        // Loop 2: with the recomputed 2-screen plan, s1..s5 on 1 and s6..s10 on 2 is already settled -> returns 0 with no mutation calls!
        let settled = two_screen_settled_spaces();
        let yabai = ScriptedYabai::new(vec![
            ok_json(r#"[{"id":10,"index":1}]"#),
            ok_json(&settled),
            ok_json("[]"),
            ok_json(r#"[{"id":10,"index":1},{"id":20,"index":2}]"#),
            ok_json(&settled),
            ok_json("[]"),
        ]);
        let env = Env::default()
            .with("HOME", dir.path().to_str().unwrap())
            .with("DOTS_DISPLAYS_JSON", displays_json.to_str().unwrap())
            .with("DOTS_SPACES_WAIT", "0");
        let ctx = Ctx::with_yabai(env, &["spaces".to_owned()], Box::new(yabai));
        assert_eq!(run(&ctx), 0);
    }

    #[test]
    fn post_step_query_spaces_error_propagates_without_labels_only() {
        let dir = TempDir::new().unwrap();
        let displays_json = dir.path().join("displays.json");
        fs::write(&displays_json, r#"{"SPDisplaysDataType":[]}"#).unwrap();

        // Single display with only 1 space -> next_step is `space --create 1`.
        // `space --create 1` succeeds, then the verification `query --spaces` fails with exit 2.
        let yabai = ScriptedYabai::new(vec![
            ok_json(r#"[{"id":10,"index":1}]"#),
            ok_json(r#"[{"index":1,"label":"s1","display":1}]"#),
            ok_json("[]"),
            ok_json(""),
            Output {
                code: 2,
                stdout: Vec::new(),
                stderr: b"yabai died\n".to_vec(),
            },
        ]);
        let env = Env::default()
            .with("HOME", dir.path().to_str().unwrap())
            .with("DOTS_DISPLAYS_JSON", displays_json.to_str().unwrap());
        let ctx = Ctx::with_yabai(env, &["spaces".to_owned()], Box::new(yabai));

        assert_eq!(run(&ctx), 2);
        let log = fs::read_to_string(dir.path().join(".local/state/dots/yb.log")).unwrap_or_default();
        assert!(
            !log.contains("falling back to labelling"),
            "unexpected labels_only fallback in log: {log}"
        );
    }
}
