//! Pure `SwiftBar` space-strip model, SVG renderer, SF Symbol fallback, and menu formatter.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::model::{Display, Space, Window};

/// Visual state of a space in the status bar strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Focused space (filled opaque square).
    Focused,
    /// Visible on an unfocused display (outlined square).
    Visible,
    /// Hidden space (translucent filled square).
    Hidden,
}

/// One space entry in strip order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarItem {
    /// Display group index (`0` = built-in or primary, `1` = external, ...).
    pub g: usize,
    /// Displayed space number (digits after `s` in label, else space index).
    pub n: String,
    /// Visual state.
    pub s: State,
    /// Sorted, deduplicated comma-separated list of application names on the space.
    pub apps: String,
}

fn space_number(space: &Space) -> String {
    if let Some(rest) = space.label.strip_prefix('s')
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
    {
        return rest.to_owned();
    }
    space.index.to_string()
}

/// Builds the ordered space strip model matching `BAR_MODEL`.
#[must_use]
pub fn bar_model(spaces: &[Space], displays: &[Display], windows: &[Window], builtin: &str) -> Vec<BarItem> {
    let mut ordered_displays: Vec<&Display> = displays.iter().collect();
    ordered_displays.sort_by_key(|d| (u8::from(d.id.to_string() != builtin), d.index));

    let mut items = Vec::new();
    for (g, disp) in ordered_displays.iter().enumerate() {
        for space in spaces {
            if space.display != disp.index || space.is_native_fullscreen {
                continue;
            }
            let s = if space.has_focus {
                State::Focused
            } else if space.is_visible {
                State::Visible
            } else {
                State::Hidden
            };
            let mut apps_set = BTreeSet::new();
            for &wid in &space.windows {
                for win in windows {
                    if win.id == wid {
                        apps_set.insert(win.app.as_str());
                    }
                }
            }
            let apps = apps_set.into_iter().collect::<Vec<_>>().join(", ");
            items.push(BarItem {
                g,
                n: space_number(space),
                s,
                apps,
            });
        }
    }
    items
}

/// Renders the strip as a 36 px high SVG matching `BAR_SVG` byte for byte.
#[must_use]
pub fn bar_svg(items: &[BarItem], colour: &str) -> String {
    let mut x: i64 = 0;
    let mut out = String::new();
    let mut masks = String::new();

    for (idx, item) in items.iter().enumerate() {
        if idx > 0 && item.g != items[idx - 1].g {
            let _ = write!(out, r#"<circle cx="{}" cy="18" r="2.6" fill="{colour}"/>"#, x + 5);
            x += 14;
        }
        let w: i64 = if item.n.len() > 1 { 46 } else { 34 };
        let cx = x + w / 2;
        let text_open = format!(
            r#"<text x="{cx}" y="26.5" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial" font-size="23" font-weight="700""#
        );
        if item.s == State::Visible {
            let inner_w = if w == 46 { "42.8" } else { "30.8" };
            let _ = write!(
                out,
                r#"<rect x="{}.6" y="1.6" width="{inner_w}" height="32.8" rx="7" fill="none" stroke="{colour}" stroke-width="3.2"/>{text_open} fill="{colour}">{}</text>"#,
                x + 1,
                item.n
            );
        } else {
            let _ = write!(
                masks,
                r#"<mask id="m{idx}"><rect x="{x}" y="0" width="{w}" height="36" fill="white"/>{text_open} fill="black">{}</text></mask>"#,
                item.n
            );
            let opacity = if item.s == State::Focused { "1" } else { "0.42" };
            let _ = write!(
                out,
                r#"<rect x="{x}" y="0" width="{w}" height="36" rx="7" fill="{colour}" fill-opacity="{opacity}" mask="url(#m{idx})"/>"#
            );
        }
        x += w + 8;
    }

    let total_w = (x - 8).max(0);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="36" viewBox="0 0 {total_w} 36"><defs>{masks}</defs>{out}</svg>"#
    )
}

/// Renders the SF Symbol fallback header line matching `BAR_SYMBOLS`.
#[must_use]
pub fn bar_symbols(items: &[BarItem], cfg: &str) -> String {
    let mut title_parts: Vec<String> = Vec::new();
    let mut color_parts: Vec<String> = Vec::new();

    for (idx, item) in items.iter().enumerate() {
        if idx > 0 && item.g != items[idx - 1].g {
            title_parts.push("·".to_owned());
        }
        let suffix = if item.s == State::Visible { "" } else { ".fill" };
        title_parts.push(format!(":{}.square{suffix}:", item.n));

        let key = if idx == 0 {
            "sfcolor".to_owned()
        } else {
            format!("sfcolor{}", idx + 1)
        };
        let colour = if item.s == State::Hidden {
            "#8A8A8E,#A9B0C2"
        } else {
            "#000000,#FFFFFF"
        };
        color_parts.push(format!("{key}={colour}"));
    }

    format!(
        "{} | symbolize=true sfsize=17 sfconfig={cfg} {}",
        title_parts.join(" "),
        color_parts.join(" ")
    )
}

/// Renders the `SwiftBar` dropdown menu lines matching `BAR_MENU`.
#[must_use]
pub fn bar_menu(items: &[BarItem], yb_path: &str) -> String {
    items
        .iter()
        .map(|item| {
            let apps = if item.apps.is_empty() {
                String::new()
            } else {
                format!(" — {}", item.apps)
            };
            let fill = if item.s == State::Visible { "" } else { ".fill" };
            format!(
                "Space {}{apps} | bash={yb_path} param1=space param2={} terminal=false refresh=true sfimage={}.square{fill}",
                item.n, item.n, item.n
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
