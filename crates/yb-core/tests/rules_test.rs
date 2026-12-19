use yb_core::model::Window;
use yb_core::rules::{
    ArrangePlan, BORDER_HIDDEN, BORDER_NORMAL, BORDER_ZOOMED, BrowserKind, TUI_CLOSE, arrange_plan, border_colour,
    browser_id_from_plist, browser_kind, hud_uri, new_window_pick, next_boot_args, parse_positive_points, resize_steps,
    rotate_degrees, sudoers_rule, tui_grid, tui_line, tui_needs_fix, tui_path, tui_window_pick,
};

#[test]
fn maps_resize_steps() {
    assert_eq!(resize_steps("w-"), ("right:-40:0", "left:40:0"));
    assert_eq!(resize_steps("w+"), ("right:40:0", "left:-40:0"));
    assert_eq!(resize_steps("h-"), ("bottom:0:-40", "top:0:40"));
    assert_eq!(resize_steps("h+"), ("bottom:0:40", "top:0:-40"));
}

#[test]
fn maps_rotate_degrees() {
    assert_eq!(rotate_degrees("cw"), "270");
    assert_eq!(rotate_degrees("ccw"), "90");
}

#[test]
fn computes_arrange_plan() {
    let none = Window::default();
    assert_eq!(arrange_plan("left", &none), None);

    let solo = Window {
        split_type: Some("none".to_owned()),
        ..Window::default()
    };
    assert_eq!(arrange_plan("right", &solo), None);

    let wrong_split_and_child = Window {
        split_type: Some("horizontal".to_owned()),
        split_child: Some("second_child".to_owned()),
        ..Window::default()
    };
    assert_eq!(
        arrange_plan("left", &wrong_split_and_child),
        Some(ArrangePlan {
            toggle_split: true,
            swap: Some("west"),
        })
    );

    let already_arranged = Window {
        split_type: Some("vertical".to_owned()),
        split_child: Some("second_child".to_owned()),
        ..Window::default()
    };
    assert_eq!(
        arrange_plan("right", &already_arranged),
        Some(ArrangePlan {
            toggle_split: false,
            swap: None,
        })
    );

    let wrong_child_up = Window {
        split_type: Some("horizontal".to_owned()),
        split_child: Some("second_child".to_owned()),
        ..Window::default()
    };
    assert_eq!(
        arrange_plan("up", &wrong_child_up),
        Some(ArrangePlan {
            toggle_split: false,
            swap: Some("north"),
        })
    );
}

#[test]
fn picks_border_colour() {
    assert_eq!(border_colour(&Window::default()), BORDER_NORMAL);

    let parent_zoom = Window {
        has_parent_zoom: true,
        ..Window::default()
    };
    assert_eq!(border_colour(&parent_zoom), BORDER_ZOOMED);

    let full_zoom = Window {
        has_fullscreen_zoom: true,
        ..Window::default()
    };
    assert_eq!(border_colour(&full_zoom), BORDER_ZOOMED);

    let native_fs = Window {
        is_native_fullscreen: true,
        has_fullscreen_zoom: true,
        ..Window::default()
    };
    assert_eq!(border_colour(&native_fs), BORDER_HIDDEN);
}

#[test]
fn encodes_hud_uri_like_jq() {
    assert_eq!(hud_uri("Floating"), "%7B%22text%22%3A%22Floating%22%7D");
    assert_eq!(hud_uri("Tiled"), "%7B%22text%22%3A%22Tiled%22%7D");
}

#[test]
fn picks_first_new_window_for_app_or_any() {
    let windows = vec![
        Window {
            id: 1,
            app: "Ghostty".to_owned(),
            display: 1,
            is_floating: false,
            ..Window::default()
        },
        Window {
            id: 2,
            app: "Safari".to_owned(),
            display: 2,
            is_floating: true,
            ..Window::default()
        },
        Window {
            id: 3,
            app: "Ghostty".to_owned(),
            display: 2,
            is_floating: false,
            ..Window::default()
        },
    ];
    assert_eq!(new_window_pick("Ghostty", &[1], &windows), Some((3, 2, false)));
    assert_eq!(new_window_pick("Ghostty", &[1, 3], &windows), None);
    assert_eq!(new_window_pick("", &[1], &windows), Some((2, 2, true)));
}

#[test]
fn classifies_browser_bundle_ids_case_insensitively() {
    assert_eq!(browser_kind("org.mozilla.firefox"), BrowserKind::Firefox);
    assert_eq!(
        browser_kind("Org.Mozilla.FirefoxDeveloperedition"),
        BrowserKind::Firefox
    );
    assert_eq!(browser_kind("com.apple.Safari"), BrowserKind::Safari);
    assert_eq!(browser_kind("com.google.Chrome"), BrowserKind::Chromium);
}

#[test]
fn extracts_https_handler_from_launchservices_json() {
    let json = br#"{"LSHandlers":[{"LSHandlerURLScheme":"http","LSHandlerRoleAll":"com.old"},{"LSHandlerURLScheme":"https","LSHandlerRoleAll":"com.brave.Browser"}]}"#;
    assert_eq!(browser_id_from_plist(json).as_deref(), Some("com.brave.Browser"));
    assert_eq!(browser_id_from_plist(b"{}"), None);
    assert_eq!(browser_id_from_plist(b"invalid"), None);
}

#[test]
fn formats_tui_shell_line_with_single_quote_escaping_and_pause() {
    let line = tui_line("echo 'hi'", false);
    assert!(line.starts_with("/bin/zsh -lc 'echo '\\''hi'\\''; "), "line={line}");
    assert!(line.ends_with(&format!("; {TUI_CLOSE}'")), "line={line}");

    let paused = tui_line("ls", true);
    assert_eq!(paused, format!("/bin/zsh -lc 'ls; read -k1 -s; {TUI_CLOSE}'"));
}

#[test]
fn formats_tui_grid_and_checks_fix_tolerances() {
    assert_eq!(tui_grid(1000, 1600, 875, 600), "grid=1000:1600:362:200:875:600");
    assert!(!tui_needs_fix(1, 1, 875, 600, 875, 600));
    assert!(!tui_needs_fix(1, 1, 915, 660, 875, 600));
    assert!(!tui_needs_fix(1, 1, 835, 540, 875, 600));
    assert!(tui_needs_fix(2, 1, 875, 600, 875, 600));
    assert!(tui_needs_fix(1, 1, 916, 600, 875, 600));
    assert!(tui_needs_fix(1, 1, 875, 539, 875, 600));
    assert_eq!(
        tui_path("/Users/u"),
        "/Users/u/.local/bin:/Users/u/.local/share/mise/shims:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/bin:/bin:/usr/sbin:/sbin"
    );
}

#[test]
fn validates_tui_points_and_picks_unique_tui_window() {
    assert_eq!(parse_positive_points("875"), Some(875));
    assert_eq!(parse_positive_points("1"), Some(1));
    assert_eq!(parse_positive_points("0"), None);
    assert_eq!(parse_positive_points("-5"), None);
    assert_eq!(parse_positive_points("875px"), None);
    assert_eq!(parse_positive_points(""), None);

    let one = vec![Window {
        id: 10,
        app: "Ghostty".to_owned(),
        title: "tui:psc".to_owned(),
        display: 2,
        frame: yb_core::model::Frame {
            x: 0.0,
            y: 0.0,
            w: 875.7,
            h: 600.2,
        },
        ..Window::default()
    }];
    assert_eq!(tui_window_pick("tui:psc", &[], &one), Some((10, 2, 875, 600)));
    assert_eq!(tui_window_pick("tui:psc", &[10], &one), None);

    let two = vec![
        one[0].clone(),
        Window {
            id: 11,
            ..one[0].clone()
        },
    ];
    assert_eq!(tui_window_pick("tui:psc", &[], &two), None);
}

#[test]
fn formats_sudoers_rule_and_computes_boot_args() {
    assert_eq!(
        sudoers_rule("tester", "deadbeef", "/opt/homebrew/bin/yabai"),
        "tester ALL=(root) NOPASSWD: sha256:deadbeef /opt/homebrew/bin/yabai --load-sa"
    );
    assert_eq!(next_boot_args(""), Some("-arm64e_preview_abi".to_owned()));
    assert_eq!(
        next_boot_args("boot-args\t-v\n"),
        Some("-v -arm64e_preview_abi".to_owned())
    );
    assert_eq!(next_boot_args("boot-args\t-v -arm64e_preview_abi\n"), None);
    assert_eq!(next_boot_args("boot-args\t-arm64e_preview_abi\n"), None);
}
