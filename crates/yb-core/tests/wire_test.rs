use yb_core::wire::{Reply, decode, encode};

#[test]
fn encodes_like_client_send_message() {
    let m = encode(&["query", "--windows", "--window"]);
    assert_eq!(&m[..4], &26i32.to_ne_bytes()); // (5+1)+(9+1)+(8+1) + the closing NUL
    assert_eq!(&m[4..], b"query\0--windows\0--window\0\0");
}

#[test]
fn failure_reply_drops_the_bell() {
    assert_eq!(
        decode(b"\x07could not locate".to_vec()),
        Reply::Failure(b"could not locate".to_vec())
    );
    assert_eq!(decode(b"{}\n".to_vec()), Reply::Ok(b"{}\n".to_vec()));
    assert_eq!(decode(Vec::new()), Reply::Ok(Vec::new()));
}
