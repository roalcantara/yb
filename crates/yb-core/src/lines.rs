//! Pure line formatters for `yb.log` and `tiling.log`.

use crate::model::Space;

/// Formats one failure log entry for `yb.log`.
#[must_use]
pub fn log_line(now: &str, args: &str, msg: &str) -> String {
    format!("{now} yb {args}: {msg}")
}

/// Formats one timestamped trace line for `tiling.log`.
#[must_use]
pub fn trace_line(now: &str, body: &str) -> String {
    format!("[{now}] {body}")
}

/// Formats the closing key trace body (`[<key>] [yb <args>] ok|exit <rc>[ · now <where>]`).
#[must_use]
pub fn key_line(key: &str, args: &str, rc: i32, now_where: Option<&str>) -> String {
    let result = if rc == 0 { "ok".to_owned() } else { format!("exit {rc}") };
    match now_where {
        Some(where_str) if !where_str.is_empty() => format!("[{key}] [yb {args}] {result} · now {where_str}"),
        _ => format!("[{key}] [yb {args}] {result}"),
    }
}

/// Formats the current space location (`<label or index> on display <display>`).
#[must_use]
pub fn where_text(space: &Space) -> Option<String> {
    if space.label.is_empty() && space.index == 0 && space.display == 0 {
        return None;
    }
    let label = if space.label.is_empty() {
        space.index.to_string()
    } else {
        space.label.clone()
    };
    Some(format!("{label} on display {}", space.display))
}
