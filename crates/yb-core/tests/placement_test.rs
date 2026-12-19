use yb_core::model::{Display, Frame, Space, Window};
use yb_core::placement::{MovePlan, move_plan};

#[test]
fn plans_move_same_screen_other_screen_floating_and_missing_label() {
    let spaces = vec![
        Space {
            index: 1,
            label: "s1".to_owned(),
            display: 1,
            is_visible: true,
            ..Space::default()
        },
        Space {
            index: 2,
            label: "s2".to_owned(),
            display: 1,
            is_visible: false,
            ..Space::default()
        },
        Space {
            index: 6,
            label: "s6".to_owned(),
            display: 2,
            is_visible: true,
            ..Space::default()
        },
        Space {
            index: 9,
            label: "s9".to_owned(),
            display: 2,
            is_visible: false,
            ..Space::default()
        },
    ];
    let displays = vec![
        Display {
            id: 1,
            index: 1,
            frame: Frame {
                x: 0.0,
                y: 0.0,
                w: 1512.0,
                h: 982.0,
            },
        },
        Display {
            id: 2,
            index: 2,
            frame: Frame {
                x: 1512.0,
                y: -200.4,
                w: 2560.0,
                h: 1440.0,
            },
        },
    ];
    let tiled = Window {
        id: 7,
        display: 1,
        is_floating: false,
        ..Window::default()
    };
    let floating = Window {
        id: 8,
        display: 1,
        is_floating: true,
        ..Window::default()
    };

    // Same screen -> via = 0, no point.
    assert_eq!(
        move_plan("s2", &tiled, &spaces, &displays),
        Some(MovePlan {
            id: 7,
            to: 2,
            via: 0,
            point: None,
        })
    );

    // Other screen, tiled -> via = target display's visible space (6), no point.
    assert_eq!(
        move_plan("s9", &tiled, &spaces, &displays),
        Some(MovePlan {
            id: 7,
            to: 9,
            via: 6,
            point: None,
        })
    );

    // Other screen, floating -> via = 6, point from target display frame + 100 floored.
    assert_eq!(
        move_plan("s9", &floating, &spaces, &displays),
        Some(MovePlan {
            id: 8,
            to: 9,
            via: 6,
            point: Some("abs:1612:-101".to_owned()),
        })
    );

    // Missing label -> None.
    assert_eq!(move_plan("s99", &tiled, &spaces, &displays), None);
}
