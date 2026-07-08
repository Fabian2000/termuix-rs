//! Which mouse button an event concerns.

/// A mouse button.
///
/// Keyboard activation (Enter/Space) reports [`Left`](MouseButton::Left), the
/// primary button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// Left / primary button (also keyboard activation).
    Left,
    /// Right / secondary button (e.g. to open a context menu).
    Right,
    /// Middle button.
    Middle,
}
