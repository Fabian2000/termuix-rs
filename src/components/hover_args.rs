//! Data for a [`Hover`](super::Event::Hover) event.

use super::event_control::EventControl;
use super::position::Position;

/// Details of a hover: which element and where the mouse is.
#[derive(Debug, Clone)]
pub struct HoverArgs {
    /// The hovered element's unique id, if it has one.
    pub id: Option<String>,
    /// The hovered element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The mouse cell (absolute screen coordinates).
    pub position: Position,
    /// The mouse cell relative to the element's top-left.
    pub local: Position,
    /// The element's rendered `(width, height)`.
    pub size: (u16, u16),
    pub(crate) control: EventControl,
}

impl HoverArgs {
    /// Suppress the widget's default action for this hover.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
