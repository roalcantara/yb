use yb_core::model::{Display, Space, Window};
use yb_core::spaces::{PlanEntry, next_step, spaces_plan};

fn sp(index: u32, label: &str, display: u32, windows: Vec<u64>) -> Space {
    Space {
        index,
        label: label.to_owned(),
        display,
        windows,
        ..Space::default()
    }
}

#[test]
fn builds_one_and_two_screen_plans() {
    let one = vec![Display {
        id: 1,
        index: 1,
        ..Display::default()
    }];
    assert_eq!(
        spaces_plan(&one, "1"),
        vec![PlanEntry {
            display: 1,
            lo: 1,
            hi: 10
        }]
    );

    // Built-in screen (id=1, index=2) comes first (1..=5), external (id=99, index=1) gets 6..=10.
    let two = vec![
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
    assert_eq!(
        spaces_plan(&two, "1"),
        vec![
            PlanEntry {
                display: 2,
                lo: 1,
                hi: 5
            },
            PlanEntry {
                display: 1,
                lo: 6,
                hi: 10
            },
        ]
    );
}

#[test]
fn next_step_covers_all_rules_and_labels_only() {
    let plan = vec![
        PlanEntry {
            display: 1,
            lo: 1,
            hi: 5,
        },
        PlanEntry {
            display: 2,
            lo: 6,
            hi: 10,
        },
    ];

    // Rule 1: cross-screen move of an in-range space when source has > 1 spaces.
    let spaces = vec![sp(1, "s1", 1, vec![]), sp(2, "s6", 1, vec![]), sp(3, "s7", 2, vec![])];
    assert_eq!(
        next_step(&spaces, &[], &plan, false),
        Some(vec![
            "space".to_owned(),
            "2".to_owned(),
            "--display".to_owned(),
            "2".to_owned()
        ])
    );

    // Rule 2: rebalance when source has more than want and target has fewer than want.
    let spaces = vec![
        sp(1, "s1", 1, vec![]),
        sp(2, "s2", 1, vec![]),
        sp(3, "s3", 1, vec![]),
        sp(4, "s4", 1, vec![]),
        sp(5, "s5", 1, vec![]),
        sp(6, "", 1, vec![]),
        sp(7, "s6", 2, vec![]),
    ];
    assert_eq!(
        next_step(&spaces, &[], &plan, false),
        Some(vec![
            "space".to_owned(),
            "6".to_owned(),
            "--display".to_owned(),
            "2".to_owned()
        ])
    );

    // Rule 3: create missing space when display has fewer than want.
    let one_plan = vec![PlanEntry {
        display: 1,
        lo: 1,
        hi: 2,
    }];
    let spaces = vec![sp(1, "s1", 1, vec![])];
    assert_eq!(
        next_step(&spaces, &[], &one_plan, false),
        Some(vec!["space".to_owned(), "--create".to_owned(), "1".to_owned()])
    );

    // Rule 4a/4b: empty out non-sticky window from surplus space, then destroy empty surplus space.
    let sticky_win = Window {
        id: 99,
        is_sticky: true,
        ..Window::default()
    };
    let normal_win = Window {
        id: 42,
        is_sticky: false,
        ..Window::default()
    };
    let surplus_with_win = vec![
        sp(1, "s1", 1, vec![99]),
        sp(2, "s2", 1, vec![99]),
        sp(3, "", 1, vec![99, 42]),
    ];
    assert_eq!(
        next_step(&surplus_with_win, &[sticky_win.clone(), normal_win], &one_plan, false),
        Some(vec![
            "window".to_owned(),
            "42".to_owned(),
            "--space".to_owned(),
            "1".to_owned()
        ])
    );
    let surplus_only_sticky = vec![
        sp(1, "s1", 1, vec![99]),
        sp(2, "s2", 1, vec![99]),
        sp(3, "", 1, vec![99]),
    ];
    assert_eq!(
        next_step(&surplus_only_sticky, &[sticky_win], &one_plan, false),
        Some(vec!["space".to_owned(), "3".to_owned(), "--destroy".to_owned()])
    );
}

#[test]
fn next_step_labels_sorts_and_settles() {
    let one_plan = vec![PlanEntry {
        display: 1,
        lo: 1,
        hi: 2,
    }];

    // Rule 5: label unlabelled space (also works under labels_only = true).
    let unlabelled = vec![sp(1, "s1", 1, vec![]), sp(2, "", 1, vec![])];
    assert_eq!(
        next_step(&unlabelled, &[], &one_plan, false),
        Some(vec![
            "space".to_owned(),
            "2".to_owned(),
            "--label".to_owned(),
            "s2".to_owned()
        ])
    );
    let fewer_labels_only = vec![sp(1, "", 1, vec![])];
    assert_eq!(
        next_step(&fewer_labels_only, &[], &one_plan, true),
        Some(vec![
            "space".to_owned(),
            "1".to_owned(),
            "--label".to_owned(),
            "s1".to_owned()
        ])
    );

    // Rule 6: bubble-sort move out-of-order labels; skipped when labels_only = true.
    let disordered = vec![sp(1, "s2", 1, vec![]), sp(2, "s1", 1, vec![])];
    assert_eq!(
        next_step(&disordered, &[], &one_plan, false),
        Some(vec![
            "space".to_owned(),
            "2".to_owned(),
            "--move".to_owned(),
            "prev".to_owned()
        ])
    );
    assert_eq!(next_step(&disordered, &[], &one_plan, true), None);

    // Settled: returns None.
    let settled = vec![sp(1, "s1", 1, vec![]), sp(2, "s2", 1, vec![])];
    assert_eq!(next_step(&settled, &[], &one_plan, false), None);
}
