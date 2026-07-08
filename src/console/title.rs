//! Setting the terminal window or tab title.

use std::io;

use crate::raw;

/// Set the terminal window or tab title.
///
/// Emits an OSC sequence understood by terminals on Linux, macOS, and Windows
/// alike (on Windows it relies on the virtual-terminal processing enabled by
/// raw mode). Terminals that do not support it ignore the sequence.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn set_title(title: &str) -> io::Result<()> {
    let mut seq = String::from("\x1b]0;");
    seq.push_str(title);
    seq.push('\x07');
    raw::write(seq.as_bytes())
}
