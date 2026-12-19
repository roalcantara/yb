use yb_core::lines::{key_line, log_line, trace_line, where_text};
use yb_core::model::Space;

#[test]
fn formats_log_line() {
    assert_eq!(
        log_line("2026-12-19 12:00:00", "close", "yabai -m window --close exited 1"),
        "2026-12-19 12:00:00 yb close: yabai -m window --close exited 1"
    );
}

#[test]
fn formats_trace_line() {
    assert_eq!(
        trace_line("2026-12-19 12:00:00", "[fn 1] [yb space 1] ok"),
        "[2026-12-19 12:00:00] [fn 1] [yb space 1] ok"
    );
}

#[test]
fn formats_key_lines() {
    assert_eq!(key_line("fn 1", "space 1", 0, None), "[fn 1] [yb space 1] ok");
    assert_eq!(
        key_line("cli", "close", 1, Some("s3 on display 1")),
        "[cli] [yb close] exit 1 · now s3 on display 1"
    );
}

#[test]
fn formats_where_text_with_label_or_index() {
    let unnamed = Space {
        index: 4,
        label: String::new(),
        display: 2,
        ..Space::default()
    };
    assert_eq!(where_text(&unnamed).as_deref(), Some("4 on display 2"));

    let labelled = Space {
        index: 3,
        label: "s3".to_owned(),
        display: 1,
        ..Space::default()
    };
    assert_eq!(where_text(&labelled).as_deref(), Some("s3 on display 1"));

    assert_eq!(where_text(&Space::default()), None);
}
