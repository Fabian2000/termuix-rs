//! How a stack distributes free space along its main axis (like CSS
//! `justify-content`).

/// Placement of a stack's children along its main axis when there is spare room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    /// Pack children at the start (default).
    #[default]
    Start,
    /// Pack children at the end.
    End,
    /// Center the children as a group.
    Center,
    /// First child at the start, last at the end, equal gaps between.
    SpaceBetween,
    /// Equal gaps around every child (half-gap at the ends).
    SpaceAround,
    /// Equal gaps between and around every child.
    SpaceEvenly,
}
