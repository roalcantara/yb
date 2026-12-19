//! Pure window, layout, and border decision rules.

use std::fmt::Write as _;

use crate::model::Window;

/// Normal unfocused/unzoomed `JankyBorders` gradient colour.
pub const BORDER_NORMAL: &str = "gradient(top_left=0xee33ccff,bottom_right=0xee00ff99)";

/// Amber border colour while the focused window is zoomed (`zoom-fullscreen` or `zoom-parent`).
pub const BORDER_ZOOMED: &str = "0xffffb000";

/// Transparent border colour while the focused window is in macOS native fullscreen.
pub const BORDER_HIDDEN: &str = "0x00000000";

/// Actions needed to arrange the focused window and its neighbour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrangePlan {
    /// Whether `window --toggle split` must run first.
    pub toggle_split: bool,
    /// Fallback direction for `window --swap <dir>` after `window --swap sibling` fails, if a swap is needed.
    pub swap: Option<&'static str>,
}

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

/// Plans `yb arrange <dir>` for `win`. Returns `None` when the window has no split (`split-type == "none"`).
#[must_use]
pub fn arrange_plan(dir: &str, win: &Window) -> Option<ArrangePlan> {
    let split = win.split_type.as_deref().unwrap_or("none");
    if split == "none" {
        return None;
    }
    let want_split = match dir {
        "left" | "right" => "vertical",
        _ => "horizontal",
    };
    let want_child = match dir {
        "left" | "up" => "first_child",
        _ => "second_child",
    };
    let toward = match dir {
        "left" => "west",
        "right" => "east",
        "up" => "north",
        _ => "south",
    };
    let child = win.split_child.as_deref().unwrap_or("");
    Some(ArrangePlan {
        toggle_split: split != want_split,
        swap: (child != want_child).then_some(toward),
    })
}

/// Selects the `JankyBorders` `active_color` for the focused window.
#[must_use]
pub const fn border_colour(win: &Window) -> &'static str {
    if win.is_native_fullscreen {
        BORDER_HIDDEN
    } else if win.has_fullscreen_zoom || win.has_parent_zoom {
        BORDER_ZOOMED
    } else {
        BORDER_NORMAL
    }
}

/// Encodes `{"text": text}` identically to `jq -rn '{text: $t} | tojson | @uri'`.
#[must_use]
pub fn hud_uri(text: &str) -> String {
    let json = serde_json::json!({ "text": text }).to_string();
    let mut encoded = String::with_capacity(json.len() * 3);
    for byte in json.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Default-browser family for tab/window dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    /// Mozilla Firefox and variants (`org.mozilla.firefox*`).
    Firefox,
    /// Apple Safari (`com.apple.safari`).
    Safari,
    /// Chromium-family and other browsers.
    Chromium,
}

/// Classifies a macOS bundle identifier case-insensitively.
#[must_use]
pub fn browser_kind(bundle_id: &str) -> BrowserKind {
    let lower = bundle_id.to_ascii_lowercase();
    if lower.starts_with("org.mozilla.firefox") {
        BrowserKind::Firefox
    } else if lower == "com.apple.safari" {
        BrowserKind::Safari
    } else {
        BrowserKind::Chromium
    }
}

/// Extracts the default `https` handler bundle ID from `plutil -convert json` output.
#[must_use]
pub fn browser_id_from_plist(json: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(json).ok()?;
    let handlers = value.get("LSHandlers")?.as_array()?;
    handlers.iter().find_map(|entry| {
        let scheme = entry.get("LSHandlerURLScheme")?.as_str()?;
        if scheme != "https" {
            return None;
        }
        entry
            .get("LSHandlerRoleAll")?
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    })
}

/// Returns `(id, display, is_floating)` for the first window of `app` (any app when `app` is empty)
/// whose `id` is not present in `before`.
#[must_use]
pub fn new_window_pick(app: &str, before: &[u64], windows: &[Window]) -> Option<(u64, u32, bool)> {
    windows
        .iter()
        .find(|w| (app.is_empty() || w.app == app) && !before.contains(&w.id))
        .map(|w| (w.id, w.display, w.is_floating))
}
