//! Copy text to the system clipboard via the OSC 52 terminal escape.

use crate::raw;

/// Standard base64 alphabet.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64-encode bytes (standard alphabet, `=` padding).
fn base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0);
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        let push = |out: &mut String, shift: u32| {
            let index = ((n >> shift) & 0x3f) as usize;
            if let Some(&byte) = ALPHABET.get(index) {
                out.push(char::from(byte));
            }
        };
        push(&mut out, 18);
        push(&mut out, 12);
        if chunk.len() > 1 {
            push(&mut out, 6);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            push(&mut out, 0);
        } else {
            out.push('=');
        }
    }
    out
}

/// Copy `text` to the system clipboard using the OSC 52 escape sequence, which
/// terminals forward to the clipboard even over SSH. Best-effort: a write error
/// or a terminal that ignores OSC 52 is silently a no-op.
pub(crate) fn copy(text: &str) {
    let payload = base64(text.as_bytes());
    let sequence = format!("\x1b]52;c;{payload}\x07");
    // Inside tmux, OSC 52 must be wrapped in tmux's passthrough (`ESC P tmux; ...
    // ESC \`) with the inner ESC bytes doubled, or tmux swallows it. This needs
    // `set -g allow-passthrough on` (and `set-clipboard on`) in the tmux config.
    let out = if std::env::var_os("TMUX").is_some() {
        let escaped = sequence.replace('\x1b', "\x1b\x1b");
        format!("\x1bPtmux;{escaped}\x1b\\")
    } else {
        sequence
    };
    let _ = raw::write(out.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_known_vectors() {
        // Classic RFC 4648 examples, covering both padding lengths.
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"hello world"), "aGVsbG8gd29ybGQ=");
    }
}
