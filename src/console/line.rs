//! Reading a line of text with echo and basic editing.

use std::io;

use super::key::Key;
use super::keyboard::Keyboard;
use crate::raw;

/// Read typed text until Enter, echoing characters and handling Backspace.
///
/// When `emit_newline` is set, a line break is written after Enter so the cursor
/// moves to the next line; otherwise the cursor stays at the end of the input.
fn read_text(emit_newline: bool) -> io::Result<String> {
    let mut keyboard = Keyboard::new();
    let mut line = String::new();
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
                if line.pop().is_some() {
                    // Move back, overwrite with a space, move back again.
                    raw::write(b"\x08 \x08")?;
                }
            }
            Key::Char(c) => {
                line.push(c);
                let mut buf = [0u8; 4];
                raw::write(c.encode_utf8(&mut buf).as_bytes())?;
            }
            _ => {}
        }
    }
    Ok(line)
}

/// Read a line of input, leaving the cursor at the end of the typed text.
///
/// Returns when Enter is pressed; no line break is emitted, mirroring
/// [`write`](super::write). The terminal must be in raw mode.
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read() -> io::Result<String> {
    read_text(false)
}

/// Read a line of input and advance to the next line.
///
/// Returns when Enter is pressed; a line break is emitted afterwards, mirroring
/// [`write_line`](super::write_line). The terminal must be in raw mode.
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_line() -> io::Result<String> {
    read_text(true)
}
