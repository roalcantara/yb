use yb_core::model::{Display, Frame, Space, Window, parse, try_parse};

#[test]
fn missing_fields_default() {
    let w: Window = parse(b"{}");
    assert_eq!((w.id, w.split_type), (0, None));
    let s: Space = parse(b"{}");
    assert_eq!((s.index, s.label, s.r#type), (0, String::new(), String::new()));
    let d: Display = parse(b"{}");
    assert_eq!((d.id, d.index, d.frame), (0, 0, Frame::default()));
}

#[test]
fn bad_json_defaults() {
    let s: Vec<Space> = parse(b"");
    assert_eq!(s, []);
    let s2: Vec<Space> = parse(b"not json");
    assert_eq!(s2, []);
}

#[test]
fn odd_titles_survive() {
    let w: Window = parse(br#"{"id":42,"app":"Ghostty","title":"a \"b\" \\ \u00e9 \ud83d\ude00"}"#);
    assert_eq!(w.title, "a \"b\" \\ é 😀");
}

#[test]
fn try_parse_rejects_empty_and_malformed_json() {
    assert_eq!(try_parse::<Vec<Space>>(b""), None);
    assert_eq!(try_parse::<Vec<Space>>(b"   \n"), None);
    assert_eq!(try_parse::<Vec<Space>>(b"{broken"), None);
    let parsed: Vec<Space> = try_parse(br#"[{"index":1,"label":"s1"}]"#).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].label, "s1");
}
