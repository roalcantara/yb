//! Window movement planning across spaces and displays.

use crate::model::{Display, Space, Window};
use crate::rules::floor_i64;

/// Steps required to move a window to a target space, staging on a visible space when crossing displays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePlan {
    /// Window identifier.
    pub id: u64,
    /// Target space index.
    pub to: u32,
    /// Intermediate visible space index on the target display, or `0` when staying on the same display.
    pub via: u32,
    /// Absolute coordinates (`abs:<x>:<y>`) for moving a floating window across displays.
    pub point: Option<String>,
}

/// Plans `yb move <n>` for `window` targeting the space labelled `label`.
#[must_use]
pub fn move_plan(label: &str, window: &Window, spaces: &[Space], displays: &[Display]) -> Option<MovePlan> {
    let target = spaces.iter().find(|s| s.label == label)?;
    let visible = spaces
        .iter()
        .find(|s| s.display == target.display && s.is_visible)
        .map_or(0, |s| s.index);
    let via = if target.display == window.display { 0 } else { visible };
    let point = if window.is_floating {
        displays
            .iter()
            .find(|d| d.index == target.display)
            .map(|d| format!("abs:{}:{}", floor_i64(d.frame.x + 100.0), floor_i64(d.frame.y + 100.0)))
    } else {
        None
    };
    Some(MovePlan {
        id: window.id,
        to: target.index,
        via,
        point,
    })
}
