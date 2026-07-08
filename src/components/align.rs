//! How a stack aligns its children on the cross axis (like CSS `align-items`).

/// Cross-axis placement of a stack's children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// Align to the start of the cross axis (default).
    #[default]
    Start,
    /// Center on the cross axis.
    Center,
    /// Align to the end of the cross axis.
    End,
    /// Stretch to fill the cross axis.
    Stretch,
}
