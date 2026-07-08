//! Data for a [`MouseDown`](super::Event::MouseDown) event.

use super::event_control::EventControl;
use super::position::Position;
use crate::console::MouseButton;

/// Details of a mouse-button press: which element, where, and which button.
#[derive(Debug, Clone)]
pub struct MouseDownArgs {
    /// The element's unique id, if it has one.
    pub id: Option<String>,
    /// The element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The cell the button was pressed on (absolute screen coordinates).
    pub position: Position,
    /// The pressed cell relative to the element's top-left.
    pub local: Position,
    /// The element's rendered `(width, height)` (e.g. to map a click to a ratio).
    pub size: (u16, u16),
    /// Which mouse button.
    pub button: MouseButton,
    pub(crate) control: EventControl,
}

impl MouseDownArgs {
    /// Suppress the widget's default action for this press.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
