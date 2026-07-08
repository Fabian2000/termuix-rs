//! Reading a yes/no answer.

use std::io;

use super::key::Key;
use super::keyboard::Keyboard;
use crate::raw;

/// Read a yes/no answer from a single key press, returning `true` when `yes` is
/// pressed and `false` when `no` is pressed.
///
/// The two accepted characters are given by the caller so prompts can be
/// localized, for example `'y'`/`'n'` or `'j'`/`'n'`. Matching is
/// case-insensitive (ASCII). The answer is taken from one key press (no Enter),
/// any other key is ignored, and the pressed character is echoed without a line
/// break. The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_bool(yes: char, no: char) -> io::Result<bool> {
    let mut keyboard = Keyboard::new();
    loop {
        let Key::Char(c) = keyboard.read_key()?.key else {
            continue;
        };
        let answer = if c.eq_ignore_ascii_case(&yes) {
            true
        } else if c.eq_ignore_ascii_case(&no) {
            false
        } else {
            continue;
        };
        let mut buf = [0u8; 4];
        raw::write(c.encode_utf8(&mut buf).as_bytes())?;
        return Ok(answer);
    }
}

/// Write `prompt`, then read a yes/no answer from a single key press
/// (see [`read_bool`]).
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_read_bool(prompt: &str, yes: char, no: char) -> io::Result<bool> {
    raw::write(prompt.as_bytes())?;
    read_bool(yes, no)
}
