//! How a programmatic scroll moves to its target.

/// Whether [`Element::scroll_to`](crate::console::Element::scroll_to) jumps to the
/// target immediately or eases toward it (like the CSS `scroll-behavior`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollBehavior {
    /// Jump straight to the target offset (one frame).
    Instant,
    /// Animate from the current offset to the target on the shared render clock.
    Smooth,
}
