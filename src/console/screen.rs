//! Clearing the screen and lines.

use std::io;

use crate::raw;

/// Clear the entire screen and move the cursor to the top-left corner.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear() -> io::Result<()> {
    raw::write(b"\x1b[2J\x1b[H")
}

/// Clear from the cursor to the end of the screen.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear_below() -> io::Result<()> {
    raw::write(b"\x1b[0J")
}

/// Clear from the cursor to the start of the screen.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear_above() -> io::Result<()> {
    raw::write(b"\x1b[1J")
}

/// Clear the entire line the cursor is on.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear_line() -> io::Result<()> {
    raw::write(b"\x1b[2K")
}

/// Clear from the cursor to the end of the line.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear_line_right() -> io::Result<()> {
    raw::write(b"\x1b[0K")
}

/// Clear from the cursor to the start of the line.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn clear_line_left() -> io::Result<()> {
    raw::write(b"\x1b[1K")
}
