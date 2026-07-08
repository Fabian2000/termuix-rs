//! Password input and how it is masked on screen.

use std::io;

use super::key::Key;
use super::keyboard::Keyboard;
use crate::raw;

/// How typed password characters are shown while reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordMask {
    /// Echo this character for every typed character, e.g. `Char('*')` shows
    /// `*******`.
    Char(char),
    /// Echo nothing, so the cursor does not move as the user types (the common
    /// behavior of password prompts on Unix).
    Hidden,
}

/// Read a masked password until Enter, optionally advancing to the next line.
fn read_masked(mask: PasswordMask, emit_newline: bool) -> io::Result<String> {
    let mut keyboard = Keyboard::new();
    let mut password = String::new();
    loop {
        let key = match keyboard.read_key() {
            Ok(press) => press.key,
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(error),
        };
        match key {
            Key::Enter => {
                if emit_newline {
                    raw::write(b"\r\n")?;
                }
                break;
            }
            Key::Backspace => {
                // `pop` always runs; only the echoed mask needs erasing.
                if password.pop().is_some() && matches!(mask, PasswordMask::Char(_)) {
                    raw::write(b"\x08 \x08")?;
                }
            }
            Key::Char(c) => {
                password.push(c);
                if let PasswordMask::Char(mask_char) = mask {
                    let mut buf = [0u8; 4];
                    raw::write(mask_char.encode_utf8(&mut buf).as_bytes())?;
                }
            }
            _ => {}
        }
    }
    Ok(password)
}

/// Read a password masked according to `mask`, leaving the cursor at the end of
/// the input.
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_password(mask: PasswordMask) -> io::Result<String> {
    read_masked(mask, false)
}

/// Read a password masked according to `mask`, then advance to the next line.
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_password_line(mask: PasswordMask) -> io::Result<String> {
    read_masked(mask, true)
}

/// Write `prompt`, then read a masked password, leaving the cursor at the end of
/// the input.
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_read_password(prompt: &str, mask: PasswordMask) -> io::Result<String> {
    raw::write(prompt.as_bytes())?;
    read_password(mask)
}

/// Write `prompt`, then read a masked password and advance to the next line.
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_read_password_line(prompt: &str, mask: PasswordMask) -> io::Result<String> {
    raw::write(prompt.as_bytes())?;
    read_password_line(mask)
}
