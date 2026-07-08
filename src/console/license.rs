//! Format-masked input, such as a license key.
//!
//! The caller supplies a format where `_` marks an input slot and every other
//! character is a fixed separator, for example `"____-____-____-____"`. The user
//! sees the template and types into the slots; separators are skipped
//! automatically, both while typing and when deleting with Backspace.

use std::io;

use super::cursor;
use super::key::Key;
use super::keyboard::Keyboard;
use super::screen;
use super::text;
use crate::raw;

/// Build the visible template for `entered`, returning the display string and
/// the zero-based column of the next empty slot (where the cursor belongs).
fn build_display(format: &str, entered: &str) -> (String, usize) {
    let mut display = String::new();
    let mut typed = entered.chars();
    let mut cursor_col = None;
    for slot in format.chars() {
        if slot == '_' {
            if let Some(c) = typed.next() {
                display.push(c);
            } else {
                if cursor_col.is_none() {
                    cursor_col = Some(display.chars().count());
                }
                display.push('_');
            }
        } else {
            display.push(slot);
        }
    }
    let cursor_col = cursor_col.unwrap_or_else(|| display.chars().count());
    (display, cursor_col)
}

/// Redraw the template in place and place the cursor at the next empty slot.
fn render(format: &str, entered: &str) -> io::Result<()> {
    let (display, cursor_col) = build_display(format, entered);
    cursor::restore()?;
    screen::clear_line_right()?;
    text::write(&display)?;
    cursor::restore()?;
    cursor::right(u16::try_from(cursor_col).unwrap_or(u16::MAX))?;
    Ok(())
}

/// Read format-masked input, optionally advancing to the next line afterwards.
fn read_masked(format: &str, emit_newline: bool) -> io::Result<String> {
    let slots = format.chars().filter(|&c| c == '_').count();
    let width = u16::try_from(format.chars().count()).unwrap_or(u16::MAX);

    cursor::save()?;
    let mut entered = String::new();
    render(format, &entered)?;

    let mut keyboard = Keyboard::new();
    loop {
        match keyboard.read_key()?.key {
            Key::Enter => break,
            Key::Backspace => {
                entered.pop();
            }
            Key::Char(c) if entered.chars().count() < slots => {
                entered.push(c);
            }
            _ => continue,
        }
        render(format, &entered)?;
    }

    // Leave the cursor at the end of the template.
    cursor::restore()?;
    cursor::right(width)?;
    if emit_newline {
        raw::write(b"\r\n")?;
    }
    Ok(build_display(format, &entered).0)
}

/// Read format-masked input (for example a license key), leaving the cursor at
/// the end of the field.
///
/// `format` uses `_` for each input slot and any other character as a fixed
/// separator, e.g. `"____-____-____-____"`. Separators are skipped automatically
/// while typing and when deleting. Returns the filled template; unfilled slots
/// remain as `_`. Confirm with Enter. The terminal must be in raw mode
/// (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_license(format: &str) -> io::Result<String> {
    read_masked(format, false)
}

/// Read format-masked input and advance to the next line afterwards
/// (see [`read_license`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn read_license_line(format: &str) -> io::Result<String> {
    read_masked(format, true)
}

/// Write `prompt`, then read format-masked input (see [`read_license`]).
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_read_license(prompt: &str, format: &str) -> io::Result<String> {
    text::write(prompt)?;
    read_license(format)
}

/// Write `prompt`, then read format-masked input and advance to the next line
/// (see [`read_license_line`]).
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_read_license_line(prompt: &str, format: &str) -> io::Result<String> {
    text::write(prompt)?;
    read_license_line(format)
}
