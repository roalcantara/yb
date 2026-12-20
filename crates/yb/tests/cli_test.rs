use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

const ALL_COMMANDS: &[&str] = &[
    "space",
    "move",
    "focus",
    "swap",
    "send-display",
    "screen",
    "border",
    "split",
    "arrange",
    "layout",
    "float",
    "pin",
    "zoom",
    "scratchpad",
    "resize",
    "balance",
    "rotate",
    "close",
    "app",
    "browser",
    "term",
    "quick",
    "nvim",
    "system",
    "hotkeys",
    "notes",
    "tui",
    "log",
    "event",
    "bar",
    "spaces",
    "sa",
    "update",
    "use",
    "run",
    "which",
    "load-sa",
];

#[expect(clippy::expect_used, reason = "test setup helper: a failed setup is a failed test")]
fn write_recording_yabai(dir: &Path) -> (PathBuf, PathBuf) {
    let log = dir.join("yabai-calls.log");
    let script = dir.join("fake-yabai");
    fs::write(
        &script,
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n", log.display()),
    )
    .expect("write recording yabai stub");
    let mut perms = fs::metadata(&script).expect("stat stub").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).expect("chmod stub");
    (script, log)
}

#[test]
fn rejects_each_argument_kind() {
    let dir = TempDir::new().unwrap();
    let home = dir.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let (yabai, log) = write_recording_yabai(dir.path());

    let cases: &[&[&str]] = &[
        &["space", "11"],
        &["space", "0"],
        &["move", "11"],
        &["focus", "up"],
        &["swap", "ne"],
        &["send-display", "x"],
        &["screen", "x"],
        &["split", "diagonal"],
        &["arrange", "west"],
        &["zoom", "half"],
        &["resize", "w"],
        &["rotate", "180"],
        &["frobnicate"],
        &["space"],
        &["app"],
        &["tui", "x"],
        &["event"],
        &["use"],
    ];

    for args in cases {
        let out = Command::new(env!("CARGO_BIN_EXE_yb"))
            .args(*args)
            .env("HOME", &home)
            .env_remove("XDG_STATE_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env("YB_YABAI", &yabai)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?}, stdout={}, stderr={}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        assert!(
            !log.exists(),
            "yabai must not be called on rejected args {args:?}, log={:?}",
            fs::read_to_string(&log)
        );
    }
}

#[expect(clippy::expect_used, reason = "test helper: spawning yb binary must succeed")]
fn complete_candidates(line: &str) -> BTreeSet<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_yb"))
        .args(["__complete_word__", "--shell", "zsh", "--line", line])
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("run yb __complete_word__");
    assert!(
        out.status.success(),
        "__complete_word__ failed for {line:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split('\t').next())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn completion_needs_no_usage_cli() {
    let out = Command::new(env!("CARGO_BIN_EXE_yb"))
        .args(["completion", "zsh"])
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "yb completion zsh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let script = String::from_utf8_lossy(&out.stdout);
    assert!(script.starts_with("#compdef yb\n"), "script header: {script}");
    assert!(script.contains("__complete_word__"));

    let top = complete_candidates("yb ");
    for cmd in ALL_COMMANDS {
        assert!(top.contains(*cmd), "completion missing command {cmd:?}; got {top:?}");
    }

    let focus = complete_candidates("yb focus ");
    let expected: BTreeSet<String> = ["west", "east", "north", "south"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(focus, expected);
}

fn parse_kdl_choices(kdl: &str) -> Vec<(String, BTreeSet<String>)> {
    let mut result = Vec::new();
    let mut current_cmd: Option<String> = None;
    for line in kdl.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("cmd ") {
            let name = rest.split_whitespace().next().unwrap_or("").trim_matches('"');
            current_cmd = Some(name.to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("choices ")
            && let Some(cmd) = current_cmd.clone()
        {
            let mut choices = BTreeSet::new();
            for token in rest.split_whitespace() {
                choices.insert(token.trim_matches('"').to_owned());
            }
            result.push((cmd, choices));
        }
    }
    result
}

#[test]
fn kdl_matches_the_cli() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let committed = fs::read_to_string(root.join("yb.usage.kdl")).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_yb"))
        .arg("__usage_spec__")
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "yb __usage_spec__ failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let generated = String::from_utf8_lossy(&out.stdout);
    assert_eq!(committed, generated);

    let choice_sets = parse_kdl_choices(&committed);
    assert!(!choice_sets.is_empty(), "expected choices blocks in yb.usage.kdl");
    for (cmd, expected) in choice_sets {
        let actual = complete_candidates(&format!("yb {cmd} "));
        assert_eq!(actual, expected, "completion choices mismatch for command {cmd}");
    }
}

#[expect(clippy::unwrap_used, reason = "test helper: spawning yb binary must succeed")]
fn run_which(home: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_yb"))
        .arg("which")
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("YB_YABAI")
        .output()
        .unwrap()
}

#[test]
fn which_prints_the_chosen_yabai_binary() {
    let dir = TempDir::new().unwrap();
    let state = dir.path().join(".local/state/yb");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("yabai-bin"), "/opt/y/yabai\n").unwrap();
    let out = run_which(dir.path());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "/opt/y/yabai\n");
}

#[test]
fn which_prints_homebrew_yabai_without_a_chosen_file() {
    let dir = TempDir::new().unwrap();
    let out = run_which(dir.path());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "/opt/homebrew/bin/yabai\n");
}

#[test]
fn which_writes_no_log_or_trace() {
    let dir = TempDir::new().unwrap();
    let state = dir.path().join(".local/state/yb");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("yabai-bin"), "/opt/y/yabai\n").unwrap();
    let out = run_which(dir.path());
    assert_eq!(out.status.code(), Some(0));
    assert!(!state.join("yb.log").exists());
    assert!(!state.join("tiling.log").exists());
}

#[test]
fn malformed_config_keeps_the_exit_code_and_logs_one_line() {
    let dir = TempDir::new().unwrap();
    let home = dir.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let run = |home: &Path| {
        Command::new(env!("CARGO_BIN_EXE_yb"))
            .arg("bar")
            .env("HOME", home)
            .env_remove("XDG_STATE_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env("YB_YABAI", "/nonexistent/yabai")
            .output()
            .unwrap()
    };

    let clean = run(&home);
    assert_eq!(clean.status.code(), Some(0));
    assert!(!home.join(".local/state/yb/yb.log").exists());

    let config = home.join(".config/yb/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "[borders").unwrap();
    let malformed = run(&home);
    assert_eq!(malformed.status.code(), clean.status.code());

    let content = fs::read_to_string(home.join(".local/state/yb/yb.log")).unwrap();
    let config_lines: Vec<&str> = content.lines().filter(|line| line.contains("config: ")).collect();
    assert_eq!(config_lines.len(), 1, "expected one config log line: {content:?}");
    assert!(
        config_lines[0].contains(&config.display().to_string()),
        "config log line must name the path: {content:?}"
    );
}

#[test]
fn non_utf8_argument_is_a_usage_error_not_a_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = TempDir::new().unwrap();
    let (yabai, _log) = write_recording_yabai(dir.path());
    let out = Command::new(env!("CARGO_BIN_EXE_yb"))
        .arg("focus")
        .arg(OsStr::from_bytes(b"west\xff"))
        .env("HOME", dir.path())
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env("YB_YABAI", &yabai)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
