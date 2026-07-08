//! A cell coordinate on the screen.

/// A zero-based `(x, y)` cell position, from the top-left of the screen.
///
/// Delivered with mouse events so a handler knows where the mouse was (e.g.
/// to spawn a context menu at that cell).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Horizontal cell, zero-based from the left.
    pub x: u16,
    /// Vertical cell, zero-based from the top.
    pub y: u16,
}
