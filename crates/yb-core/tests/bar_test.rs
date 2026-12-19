use yb_core::bar::{BarItem, State, bar_menu, bar_model, bar_svg, bar_symbols};
use yb_core::model::{Display, Space, Window, builtin_display_from_profiler};

const GOLDEN_CFG: &str = "eyJyZW5kZXJpbmdNb2RlIjoiUGFsZXR0ZSIsInNjYWxlIjoibGFyZ2UiLCJ3ZWlnaHQiOiJib2xkIn0=";
const GOLDEN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="36" viewBox="0 0 144 36"><defs><mask id="m1"><rect x="42" y="0" width="34" height="36" fill="white"/><text x="59" y="26.5" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial" font-size="23" font-weight="700" fill="black">2</text></mask><mask id="m2"><rect x="98" y="0" width="46" height="36" fill="white"/><text x="121" y="26.5" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial" font-size="23" font-weight="700" fill="black">10</text></mask></defs><rect x="1.6" y="1.6" width="30.8" height="32.8" rx="7" fill="none" stroke="#000000" stroke-width="3.2"/><text x="17" y="26.5" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial" font-size="23" font-weight="700" fill="#000000">1</text><rect x="42" y="0" width="34" height="36" rx="7" fill="#000000" fill-opacity="0.42" mask="url(#m1)"/><circle cx="89" cy="18" r="2.6" fill="#000000"/><rect x="98" y="0" width="46" height="36" rx="7" fill="#000000" fill-opacity="1" mask="url(#m2)"/></svg>"##;
const GOLDEN_SYMBOLS: &str = ":1.square: :2.square.fill: · :10.square.fill: | symbolize=true sfsize=17 sfconfig=eyJyZW5kZXJpbmdNb2RlIjoiUGFsZXR0ZSIsInNjYWxlIjoibGFyZ2UiLCJ3ZWlnaHQiOiJib2xkIn0= sfcolor=#000000,#FFFFFF sfcolor2=#8A8A8E,#A9B0C2 sfcolor3=#000000,#FFFFFF";
const GOLDEN_MENU: &str = "\
Space 1 — Ghostty, Safari | bash=/home/u/.local/bin/yb param1=space param2=1 terminal=false refresh=true sfimage=1.square
Space 2 | bash=/home/u/.local/bin/yb param1=space param2=2 terminal=false refresh=true sfimage=2.square.fill
Space 10 — Code | bash=/home/u/.local/bin/yb param1=space param2=10 terminal=false refresh=true sfimage=10.square.fill";

#[test]
fn matches_jq_bar_outputs_byte_for_byte() {
    let spaces = vec![
        Space {
            index: 1,
            label: "s1".to_owned(),
            display: 2,
            windows: vec![10, 11],
            has_focus: false,
            is_visible: true,
            is_native_fullscreen: false,
            ..Space::default()
        },
        Space {
            index: 2,
            label: "s2".to_owned(),
            display: 2,
            windows: vec![],
            has_focus: false,
            is_visible: false,
            is_native_fullscreen: false,
            ..Space::default()
        },
        Space {
            index: 3,
            label: "s10".to_owned(),
            display: 1,
            windows: vec![12],
            has_focus: true,
            is_visible: true,
            is_native_fullscreen: false,
            ..Space::default()
        },
        Space {
            index: 4,
            label: String::new(),
            display: 1,
            windows: vec![],
            has_focus: false,
            is_visible: false,
            is_native_fullscreen: true,
            ..Space::default()
        },
    ];
    let displays = vec![
        Display {
            id: 99,
            index: 1,
            ..Display::default()
        },
        Display {
            id: 1,
            index: 2,
            ..Display::default()
        },
    ];
    let windows = vec![
        Window {
            id: 10,
            app: "Ghostty".to_owned(),
            ..Window::default()
        },
        Window {
            id: 11,
            app: "Safari".to_owned(),
            ..Window::default()
        },
        Window {
            id: 12,
            app: "Code".to_owned(),
            ..Window::default()
        },
    ];

    let model = bar_model(&spaces, &displays, &windows, "1");
    assert_eq!(
        model,
        vec![
            BarItem {
                g: 0,
                n: "1".to_owned(),
                s: State::Visible,
                apps: "Ghostty, Safari".to_owned(),
            },
            BarItem {
                g: 0,
                n: "2".to_owned(),
                s: State::Hidden,
                apps: String::new(),
            },
            BarItem {
                g: 1,
                n: "10".to_owned(),
                s: State::Focused,
                apps: "Code".to_owned(),
            },
        ]
    );

    assert_eq!(bar_svg(&model, "#000000"), GOLDEN_SVG);
    assert_eq!(bar_symbols(&model, GOLDEN_CFG), GOLDEN_SYMBOLS);
    assert_eq!(bar_menu(&model, "/home/u/.local/bin/yb"), GOLDEN_MENU);
}

#[test]
fn parses_builtin_display_from_system_profiler_json() {
    let json = br#"{"SPDisplaysDataType":[{"spdisplays_ndrvs":[{"spdisplays_connection_type":"spdisplays_displayport","_spdisplays_displayID":"99"},{"spdisplays_connection_type":"spdisplays_internal","_spdisplays_displayID":"1"}]}]}"#;
    assert_eq!(builtin_display_from_profiler(json), "1");
    assert_eq!(builtin_display_from_profiler(b"{}"), "");
}
