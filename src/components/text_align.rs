//! Horizontal alignment of text within its content area.

/// How wrapped text lines are aligned horizontally within the element's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    /// Align to the left edge (the default).
    #[default]
    Left,
    /// Center each line.
    Center,
    /// Align to the right edge.
    Right,
}
