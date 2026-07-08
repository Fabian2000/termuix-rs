//! Terminal size.

use std::io;

use super::sys;

/// Terminal size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Number of columns (width).
    pub cols: u16,
    /// Number of rows (height).
    pub rows: u16,
}

/// Query the current terminal size.
///
/// # Errors
///
/// Returns an error if the underlying platform call fails, for example when
/// stdout is not connected to a terminal.
pub fn size() -> io::Result<Size> {
    let (cols, rows) = sys::size()?;
    Ok(Size { cols, rows })
}
