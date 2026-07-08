//! A single character cell in a render buffer.

use crate::console::Color;

/// One terminal cell: a character with a foreground and background color.
///
/// Cells are small and `Copy`, so reading one back is cheap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// The character shown in this cell.
    pub ch: char,
    /// Foreground (text) color.
    pub foreground: Color,
    /// Background color.
    pub background: Color,
    /// Text attribute bitmask (see `console::Attribute`).
    pub attributes: u8,
}

impl Cell {
    /// Create a cell with the given character and default colors.
    #[must_use]
    pub fn new(ch: char) -> Self {
        Self { ch, foreground: Color::Default, background: Color::Default, attributes: 0 }
    }
}

impl Default for Cell {
    /// A blank cell: a space with default colors.
    fn default() -> Self {
        Self::new(' ')
    }
}
