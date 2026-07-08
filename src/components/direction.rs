//! The direction a stack arranges its children.

/// Whether a [`stack_panel`](super::stack_panel) lays its children out top-to-bottom or
/// left-to-right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Children stacked top to bottom.
    Vertical,
    /// Children placed left to right.
    Horizontal,
}
