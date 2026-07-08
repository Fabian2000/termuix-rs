//! Which directions a [`scroll_panel`](super::scroll_panel) may scroll.

/// The scroll direction(s) a scroll panel allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollAxis {
    /// Horizontal scrolling only.
    X,
    /// Vertical scrolling only.
    Y,
    /// Both directions.
    Both,
}

impl ScrollAxis {
    /// Whether horizontal scrolling is allowed.
    #[must_use]
    pub const fn scrolls_x(self) -> bool {
        matches!(self, ScrollAxis::X | ScrollAxis::Both)
    }

    /// Whether vertical scrolling is allowed.
    #[must_use]
    pub const fn scrolls_y(self) -> bool {
        matches!(self, ScrollAxis::Y | ScrollAxis::Both)
    }
}
