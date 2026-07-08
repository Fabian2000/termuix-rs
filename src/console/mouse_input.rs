//! A decoded mouse event from the terminal.

use super::mouse_action::MouseAction;
use super::mouse_button::MouseButton;

/// A mouse event read from the terminal: what happened, with which button, and
/// at which zero-based cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MouseInput {
    /// Press, release, or move.
    pub action: MouseAction,
    /// The button involved (for a plain move, the reported button, else `Left`).
    pub button: MouseButton,
    /// Zero-based column.
    pub x: u16,
    /// Zero-based row.
    pub y: u16,
}
