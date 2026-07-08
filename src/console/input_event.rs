//! A single decoded terminal input event: a key press or a mouse event.

use super::key_press::KeyPress;
use super::mouse_input::MouseInput;

/// One input event from the terminal, as returned by
/// [`Keyboard::read_input`](super::Keyboard::read_input).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputEvent {
    /// A key was pressed.
    Key(KeyPress),
    /// A mouse event (needs mouse reporting enabled, as TUI mode does).
    Mouse(MouseInput),
}
