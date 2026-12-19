//! Writers for `$HOME/.local/state/dots/yb.log` and `tiling.log` (with size rotation).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use yb_core::lines::{log_line, trace_line};

/// Rotation threshold for `tiling.log` in bytes (512 KiB).
pub const TRACE_MAX_BYTES: u64 = 524_288;

/// Number of trailing lines retained when rotating `tiling.log`.
pub const TRACE_KEEP_LINES: usize = 2000;

/// Appends one failure line to `<state_dir>/yb.log`, creating `<state_dir>` if needed.
pub fn append_log(state_dir: &Path, now: &str, args: &str, msg: &str) {
    let _ = fs::create_dir_all(state_dir);
    let path = state_dir.join("yb.log");
    let mut line = log_line(now, args, msg);
    line.push('\n');
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Appends one line to `<state_dir>/tiling.log` and rotates to the last 2000 lines when above 512 KiB.
pub fn append_trace(state_dir: &Path, now: &str, body: &str) {
    let _ = fs::create_dir_all(state_dir);
    let path = state_dir.join("tiling.log");
    let mut line = trace_line(now, body);
    line.push('\n');
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
    let size = fs::metadata(&path).map_or(0, |meta| meta.len());
    if size > TRACE_MAX_BYTES {
        rotate_trace(&path);
    }
}

fn rotate_trace(path: &Path) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(TRACE_KEEP_LINES);
    let mut kept = lines[start..].join("\n");
    if !kept.is_empty() {
        kept.push('\n');
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp_path = std::path::PathBuf::from(tmp);
    if fs::write(&tmp_path, kept.as_bytes()).is_ok() {
        let _ = fs::rename(&tmp_path, path);
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;

    use tempfile::TempDir;

    use super::{TRACE_KEEP_LINES, append_log, append_trace};

    #[test]
    fn fresh_home_creates_state_directory_and_writes_logs() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join(".local/state/dots");
        assert!(!state.exists());

        append_log(&state, "2026-12-19 12:00:00", "app Visual Studio Code", "boom");
        append_trace(&state, "2026-12-19 12:00:00", "[cli] [yb app Visual Studio Code] ok");

        assert!(state.is_dir());
        assert_eq!(
            fs::read_to_string(state.join("yb.log")).unwrap(),
            "2026-12-19 12:00:00 yb app Visual Studio Code: boom\n"
        );
        assert_eq!(
            fs::read_to_string(state.join("tiling.log")).unwrap(),
            "[2026-12-19 12:00:00] [cli] [yb app Visual Studio Code] ok\n"
        );
    }

    #[test]
    fn rotates_tiling_log_above_512k_keeping_last_2000_lines() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join(".local/state/dots");
        fs::create_dir_all(&state).unwrap();
        let trace_path = state.join("tiling.log");

        // Write > 600 KiB of numbered lines (1..=6000, ~105 bytes each).
        let total_seed = 6000usize;
        let mut seed = String::with_capacity(650_000);
        for i in 1..=total_seed {
            writeln!(
                seed,
                "[2026-12-19 12:00:00] line-{i:05} xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
            )
            .unwrap();
        }
        assert!(seed.len() > 600_000);
        fs::write(&trace_path, &seed).unwrap();

        append_trace(&state, "2026-12-19 12:00:01", "newest-entry");

        let after = fs::read_to_string(&trace_path).unwrap();
        let lines: Vec<&str> = after.lines().collect();
        assert_eq!(lines.len(), TRACE_KEEP_LINES);
        // Last 1999 seeded lines (4002..=6000) plus the new entry = 2000 lines.
        assert!(lines[0].contains("line-04002"), "first kept line was: {}", lines[0]);
        assert!(
            lines[TRACE_KEEP_LINES - 2].contains("line-06000"),
            "penultimate line was: {}",
            lines[TRACE_KEEP_LINES - 2]
        );
        assert_eq!(lines[TRACE_KEEP_LINES - 1], "[2026-12-19 12:00:01] newest-entry");
        assert!(!state.join("tiling.log.tmp").exists());
    }
}
