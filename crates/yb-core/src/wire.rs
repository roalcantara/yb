//! Yabai Unix-socket client wire protocol (ADR 0002).
//!
//! Matches `client_send_message` in `src/yabai.c`: a native-endian `i32` byte
//! length followed by each argument NUL-terminated and one closing NUL byte.

/// Failure marker byte sent at offset 0 of an error reply by `yabai`.
pub const FAILURE_MARKER: u8 = 0x07;

/// Decoded reply returned by `yabai` over its Unix socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Successful reply payload (may be empty).
    Ok(Vec<u8>),
    /// Failure reply payload with the leading `0x07` bell byte stripped.
    Failure(Vec<u8>),
}

/// Encodes a yabai message argument list into the binary wire framing.
#[must_use]
pub fn encode(args: &[&str]) -> Vec<u8> {
    let payload_len: usize = args.iter().map(|arg| arg.len() + 1).sum::<usize>() + 1;
    let len_prefix = i32::try_from(payload_len).unwrap_or(i32::MAX);
    let mut out = Vec::with_capacity(4 + payload_len);
    out.extend_from_slice(&len_prefix.to_ne_bytes());
    for arg in args {
        out.extend_from_slice(arg.as_bytes());
        out.push(0);
    }
    out.push(0);
    out
}

/// Decodes raw bytes read from the yabai socket into a [`Reply`].
#[must_use]
pub fn decode(mut raw: Vec<u8>) -> Reply {
    if raw.first() == Some(&FAILURE_MARKER) {
        Reply::Failure(raw.split_off(1))
    } else {
        Reply::Ok(raw)
    }
}
