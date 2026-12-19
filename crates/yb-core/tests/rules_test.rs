use yb_core::rules::{resize_steps, rotate_degrees};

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
