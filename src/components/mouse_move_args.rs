//! Data for a [`MouseMove`](super::Event::MouseMove) event.

use super::event_control::EventControl;
use super::position::Position;

/// Details of mouse motion: which element and where the mouse now is.
#[derive(Debug, Clone)]
pub struct MouseMoveArgs {
    /// The element's unique id, if it has one.
    pub id: Option<String>,
    /// The element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The mouse cell (absolute screen coordinates).
    pub position: Position,
    /// The mouse cell relative to the element's top-left.
    pub local: Position,
    /// The element's rendered `(width, height)`.
    pub size: (u16, u16),
    pub(crate) control: EventControl,
}

impl MouseMoveArgs {
    /// Suppress the widget's default action for this motion.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
