//! Writing text to the terminal.

use std::io;

use crate::raw;

/// Write text to the terminal without a trailing newline.
///
/// # Errors
///
/// Returns an error if writing to the terminal fails.
pub fn write(text: &str) -> io::Result<()> {
    raw::write(text.as_bytes())
}

/// Write text followed by a line break.
///
/// The line break is `\r\n` so the cursor returns to the start of the next line
/// in raw mode as well as cooked mode.
///
/// # Errors
///
/// Returns an error if writing to the terminal fails.
pub fn write_line(text: &str) -> io::Result<()> {
    let mut out = String::with_capacity(text.len() + 2);
    out.push_str(text);
    out.push_str("\r\n");
    raw::write(out.as_bytes())
}
