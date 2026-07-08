//! Ringing the terminal bell.

use std::io;

use crate::raw;

/// Ring the terminal bell.
///
/// Depending on the terminal's configuration this is an audible beep, a visual
/// flash, or nothing.
///
/// # Errors
///
/// Returns an error if writing to the terminal fails.
pub fn bell() -> io::Result<()> {
    raw::write(b"\x07")
}
