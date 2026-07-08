//! What a mouse event does: press, release, or move.

/// The action of a [`MouseInput`](super::MouseInput).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseAction {
    /// A button was pressed (start of a click or drag).
    Down,
    /// A button was released (end of a click, or a drop).
    Up,
    /// The mouse moved (possibly while a button is held, i.e. dragging).
    Move,
    /// The scroll wheel moved up.
    ScrollUp,
    /// The scroll wheel moved down.
    ScrollDown,
    /// Horizontal scroll left (Ctrl + wheel up).
    ScrollLeft,
    /// Horizontal scroll right (Ctrl + wheel down).
    ScrollRight,
}
