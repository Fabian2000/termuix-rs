//! Data for a [`MouseUp`](super::Event::MouseUp) event.

use super::event_control::EventControl;
use super::position::Position;
use crate::console::MouseButton;

/// Details of a mouse-button release: which element, where, and which button
/// (the drop target of a drag).
#[derive(Debug, Clone)]
pub struct MouseUpArgs {
    /// The element's unique id, if it has one.
    pub id: Option<String>,
    /// The element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The cell the button was released on (absolute screen coordinates).
    pub position: Position,
    /// The released cell relative to the element's top-left.
    pub local: Position,
    /// The element's rendered `(width, height)`.
    pub size: (u16, u16),
    /// Which mouse button.
    pub button: MouseButton,
    pub(crate) control: EventControl,
}

impl MouseUpArgs {
    /// Suppress the widget's default action for this release.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
