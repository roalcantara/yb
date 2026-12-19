//! Pure window, layout, and border decision rules.

/// Returns `(far_edge, near_edge)` resize arguments for `yb resize <step>`.
#[must_use]
pub fn resize_steps(step: &str) -> (&'static str, &'static str) {
    match step {
        "w-" => ("right:-40:0", "left:40:0"),
        "w+" => ("right:40:0", "left:-40:0"),
        "h-" => ("bottom:0:-40", "top:0:40"),
        _ => ("bottom:0:40", "top:0:-40"),
    }
}

/// Maps `yb rotate <direction>` to yabai's degree argument (`cw` -> `"270"`, `ccw` -> `"90"`).
#[must_use]
pub fn rotate_degrees(direction: &str) -> &'static str {
    if direction == "ccw" { "90" } else { "270" }
}
