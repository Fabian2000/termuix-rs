//! Cursor positioning and visibility.

use std::fmt::Write as _;
use std::io;

use super::state;
use crate::raw;

/// Move the cursor to a zero-based column (`x`) and row (`y`).
///
/// The top-left cell is `(0, 0)`.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn move_to(x: u16, y: u16) -> io::Result<()> {
    state::set_cursor(x, y);
    // ANSI rows/columns are one-based.
    let row = y.saturating_add(1);
    let col = x.saturating_add(1);
    let mut seq = String::from("\x1b[");
    let _ = write!(seq, "{row};{col}H");
    raw::write(seq.as_bytes())
}

fn move_relative(amount: u16, direction: char) -> io::Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let mut seq = String::from("\x1b[");
    let _ = write!(seq, "{amount}{direction}");
    raw::write(seq.as_bytes())
}

/// Move the cursor up by `n` rows.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn up(n: u16) -> io::Result<()> {
    let (x, y) = state::cursor();
    state::set_cursor(x, y.saturating_sub(n));
    move_relative(n, 'A')
}

/// Move the cursor down by `n` rows.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn down(n: u16) -> io::Result<()> {
    let (x, y) = state::cursor();
    state::set_cursor(x, y.saturating_add(n));
    move_relative(n, 'B')
}

/// Move the cursor right by `n` columns.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn right(n: u16) -> io::Result<()> {
    let (x, y) = state::cursor();
    state::set_cursor(x.saturating_add(n), y);
    move_relative(n, 'C')
}

/// Move the cursor left by `n` columns.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn left(n: u16) -> io::Result<()> {
    let (x, y) = state::cursor();
    state::set_cursor(x.saturating_sub(n), y);
    move_relative(n, 'D')
}

/// Move the cursor to the top-left corner.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn home() -> io::Result<()> {
    state::set_cursor(0, 0);
    raw::write(b"\x1b[H")
}

/// Hide the cursor.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn hide() -> io::Result<()> {
    raw::write(b"\x1b[?25l")
}

/// Show the cursor.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn show() -> io::Result<()> {
    raw::write(b"\x1b[?25h")
}

/// Save the current cursor position.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn save() -> io::Result<()> {
    raw::write(b"\x1b7")
}

/// Restore the cursor to the last saved position.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn restore() -> io::Result<()> {
    raw::write(b"\x1b8")
}

/// The cursor position last set through this module, as zero-based
/// `(column, row)`.
///
/// This is tracked shadow state: it reflects only the moves made through
/// [`move_to`], [`up`], [`down`], [`left`], [`right`], and [`home`], and assumes
/// the cursor started at `(0, 0)`. It does not account for the cursor advancing
/// as text is written. For the real position, use [`position`] (which queries
/// the terminal).
#[must_use]
pub fn last_position() -> (u16, u16) {
    state::cursor()
}

/// Query the terminal for the current cursor position as zero-based
/// `(column, row)`.
///
/// This asks the terminal directly (it is a real query, not shadow state). The
/// terminal must be in raw mode and must support the cursor-position report; if
/// it does not reply, this call blocks waiting for a reply that never arrives.
/// The reply is read from input, so avoid calling it while another reader is
/// consuming keys, or the reply and user input may be mixed up.
///
/// # Errors
///
/// Returns an error if writing the query or reading the reply fails, or if the
/// reply cannot be parsed.
pub fn position() -> io::Result<(u16, u16)> {
    // Device Status Report: the terminal replies with `ESC [ row ; col R`.
    raw::write(b"\x1b[6n")?;

    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = raw::read(&mut byte)?;
        if n == 0 {
            break;
        }
        let Some(b) = byte.first().copied() else {
            break;
        };
        if b == b'R' {
            break;
        }
        reply.push(b);
    }

    let text = String::from_utf8_lossy(&reply);
    let digits = text.trim_start_matches(['\x1b', '[']);
    let mut parts = digits.split(';');
    let row = parts.next().and_then(|p| p.parse::<u16>().ok());
    let col = parts.next().and_then(|p| p.parse::<u16>().ok());
    match (col, row) {
        (Some(col), Some(row)) => Ok((col.saturating_sub(1), row.saturating_sub(1))),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "could not parse cursor position reply",
        )),
    }
}
