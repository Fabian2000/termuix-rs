//! A grid of [`Cell`]s: the authoritative picture a frame renders from.

use unicode_width::UnicodeWidthChar;

use super::cell::Cell;
use crate::console::Color;

/// A fixed-size grid of cells, addressed by zero-based `(x, y)`.
///
/// The buffer owns a flat `Vec<Cell>` of `width * height` cells. It never
/// allocates per access, and cells are `Copy`, so reads are cheap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    width: u16,
    height: u16,
    cells: Vec<Cell>,
}

impl Buffer {
    /// Create a buffer of the given size, filled with blank cells.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        let len = usize::from(width) * usize::from(height);
        Self { width, height, cells: vec![Cell::default(); len] }
    }

    /// Width in cells.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Height in cells.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Flat index of `(x, y)`, or `None` if it is out of bounds.
    fn index(&self, x: u16, y: u16) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(usize::from(y) * usize::from(self.width) + usize::from(x))
    }

    /// The cell at `(x, y)`, or `None` if out of bounds.
    #[must_use]
    pub fn get(&self, x: u16, y: u16) -> Option<Cell> {
        let index = self.index(x, y)?;
        self.cells.get(index).copied()
    }

    /// Set the cell at `(x, y)`. Out-of-bounds positions are ignored.
    ///
    /// A `Default` background is treated as TRANSPARENT: the existing cell's
    /// background is kept, so an element with no background of its own inherits its
    /// parent's fill rather than punching a hole to the terminal default. An
    /// explicit background paints over whatever was there.
    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        if let Some(index) = self.index(x, y)
            && let Some(slot) = self.cells.get_mut(index)
        {
            *slot = if cell.background == Color::Default {
                Cell { background: slot.background, ..cell }
            } else {
                cell
            };
        }
    }

    /// Fill the whole buffer with one cell.
    pub fn fill(&mut self, cell: Cell) {
        for slot in &mut self.cells {
            *slot = cell;
        }
    }

    /// Fill a rectangle with one cell, clipping to the buffer bounds.
    pub fn fill_rect(&mut self, x: u16, y: u16, width: u16, height: u16, cell: Cell) {
        let right = x.saturating_add(width);
        let bottom = y.saturating_add(height);
        let mut row = y;
        while row < bottom {
            let mut col = x;
            while col < right {
                self.set(col, row, cell);
                col = col.saturating_add(1);
            }
            row = row.saturating_add(1);
        }
    }

    /// Reset every cell to blank.
    pub fn clear(&mut self) {
        self.fill(Cell::default());
    }

    /// Resize the buffer, filling it with blank cells.
    ///
    /// The contents are not preserved; the caller redraws after a resize.
    pub fn resize(&mut self, width: u16, height: u16) {
        let len = usize::from(width) * usize::from(height);
        self.width = width;
        self.height = height;
        self.cells.clear();
        self.cells.resize(len, Cell::default());
    }

    /// Write `text` starting at `(x, y)` with the given colors and attributes,
    /// clipping at the right edge of the buffer.
    ///
    /// Character display width is respected: wide characters (CJK, many emoji)
    /// occupy two cells, with the second marked as a continuation so rendering
    /// does not corrupt it. Zero-width characters are skipped.
    pub fn write_str(
        &mut self,
        x: u16,
        y: u16,
        text: &str,
        foreground: Color,
        background: Color,
        attributes: u8,
    ) {
        let mut col = x;
        for ch in text.chars() {
            let width = UnicodeWidthChar::width(ch).unwrap_or(0);
            if width == 0 {
                continue;
            }
            let width = u16::try_from(width).unwrap_or(1);
            if col.saturating_add(width) > self.width {
                break;
            }
            self.set(col, y, Cell { ch, foreground, background, attributes });
            if width == 2 {
                // Continuation of the wide char: the renderer skips it.
                self.set(col + 1, y, Cell { ch: '\0', foreground, background, attributes });
            }
            col = col.saturating_add(width);
        }
    }
}
