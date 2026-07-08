//! Prompt helpers that write text and then read a line of input.

use std::io;

use super::line::{read, read_line};
use crate::raw;

/// Write `prompt`, then read a line of input, leaving the cursor at the end of
/// the typed text (see [`read`](super::read)).
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if writing to or reading from the terminal fails.
pub fn write_read(prompt: &str) -> io::Result<String> {
    raw::write(prompt.as_bytes())?;
    read()
}

/// Write `prompt`, then read a line of input and advance to the next line
/// (see [`read_line`](super::read_line)).
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if writing to or reading from the terminal fails.
pub fn write_read_line(prompt: &str) -> io::Result<String> {
    raw::write(prompt.as_bytes())?;
    read_line()
}
