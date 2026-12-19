//! JSON reply models for `yabai -m query`.

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Screen-space rectangle reported by `yabai`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Frame {
    /// Horizontal origin in screen points.
    pub x: f64,
    /// Vertical origin in screen points.
    pub y: f64,
    /// Width in screen points.
    pub w: f64,
    /// Height in screen points.
    pub h: f64,
}

/// Window record returned by `yabai -m query --windows`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors yabai query --windows JSON boolean flags"
)]
pub struct Window {
    /// Window identifier.
    pub id: u64,
    /// Owning process identifier.
    pub pid: i64,
    /// Application display name.
    pub app: String,
    /// Window title.
    pub title: String,
    /// 1-based display index.
    pub display: u32,
    /// 1-based space index.
    pub space: u32,
    /// Window bounding rectangle.
    pub frame: Frame,
    /// Whether the window floats above the tiling tree.
    pub is_floating: bool,
    /// Whether the window is sticky across spaces.
    pub is_sticky: bool,
    /// Whether the window is in macOS native fullscreen.
    pub is_native_fullscreen: bool,
    /// Whether the window uses yabai fullscreen zoom.
    pub has_fullscreen_zoom: bool,
    /// Whether the window uses yabai parent zoom.
    pub has_parent_zoom: bool,
    /// Whether the window currently has keyboard focus.
    pub has_focus: bool,
    /// Split orientation in the BSP tree, if reported.
    pub split_type: Option<String>,
    /// Split child side in the BSP tree, if reported.
    pub split_child: Option<String>,
}

/// Space record returned by `yabai -m query --spaces`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Space {
    /// 1-based space index.
    pub index: u32,
    /// Optional space label (e.g. `s1`).
    pub label: String,
    /// Space layout type (`bsp`, `stack`, `float`).
    pub r#type: String,
    /// 1-based display index hosting this space.
    pub display: u32,
    /// Identifiers of windows currently on this space.
    pub windows: Vec<u64>,
    /// Whether this space currently has focus.
    pub has_focus: bool,
    /// Whether this space is currently visible on its display.
    pub is_visible: bool,
    /// Whether this space is a macOS native fullscreen space.
    pub is_native_fullscreen: bool,
}

/// Display record returned by `yabai -m query --displays`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Display {
    /// macOS display identifier (`CGDirectDisplayID`).
    pub id: u64,
    /// 1-based display index.
    pub index: u32,
    /// Display bounding rectangle.
    pub frame: Frame,
}

/// Parses JSON bytes from `yabai`, returning `None` on empty or malformed JSON.
#[must_use]
pub fn try_parse<T: DeserializeOwned>(raw: &[u8]) -> Option<T> {
    if raw.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    serde_json::from_slice(raw).ok()
}

/// Parses JSON bytes from `yabai`, falling back to `T::default()` on empty or invalid input.
#[must_use]
pub fn parse<T: DeserializeOwned + Default>(raw: &[u8]) -> T {
    try_parse(raw).unwrap_or_default()
}

/// Extracts the built-in display's `_spdisplays_displayID` from `system_profiler SPDisplaysDataType -json`.
#[must_use]
pub fn builtin_display_from_profiler(raw: &[u8]) -> String {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return String::new();
    };
    let Some(gpus) = value.get("SPDisplaysDataType").and_then(serde_json::Value::as_array) else {
        return String::new();
    };
    for gpu in gpus {
        let Some(ndrvs) = gpu.get("spdisplays_ndrvs").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for drv in ndrvs {
            if drv
                .get("spdisplays_connection_type")
                .and_then(serde_json::Value::as_str)
                == Some("spdisplays_internal")
                && let Some(id_val) = drv.get("_spdisplays_displayID")
            {
                if let Some(s) = id_val.as_str() {
                    return s.to_owned();
                }
                if let Some(n) = id_val.as_u64() {
                    return n.to_string();
                }
                if let Some(n) = id_val.as_i64() {
                    return n.to_string();
                }
            }
        }
    }
    String::new()
}
