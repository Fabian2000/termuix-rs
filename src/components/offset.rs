//! A signed position offset (`ch` or `%`), for out-of-flow positioning.
//!
//! Unlike [`Unit`](super::Unit) (which sizes elements and is never negative), an
//! offset may be negative to shift an element left/up or off-screen.

/// A position offset along one axis: fixed cells or a percentage of the parent's
/// inner size, either of which may be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offset {
    /// A signed number of cells.
    Ch(i32),
    /// A signed percentage of the parent's inner size on this axis.
    Percent(i32),
}

impl Offset {
    /// Resolve to a signed cell offset against a parent `extent`.
    pub(crate) fn resolve(self, extent: u16) -> i32 {
        match self {
            Offset::Ch(cells) => cells,
            Offset::Percent(percent) => i32::from(extent) * percent / 100,
        }
    }
}
