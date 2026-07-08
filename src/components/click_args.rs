//! Data for a [`Click`](super::Event::Click) event.

use super::event_control::EventControl;
use super::position::Position;
use crate::console::MouseButton;

/// Details of a click: which element, where, and which button.
#[derive(Debug, Clone)]
pub struct ClickArgs {
    /// The clicked element's unique id, if it has one.
    pub id: Option<String>,
    /// The clicked element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The clicked cell (absolute screen coordinates).
    pub position: Position,
    /// The clicked cell relative to the element's top-left (e.g. to map a click
    /// to a text-cursor index).
    pub local: Position,
    /// The element's rendered `(width, height)` (e.g. to map a click to a ratio).
    pub size: (u16, u16),
    /// Which mouse button (or `Left` for keyboard activation).
    pub button: MouseButton,
    pub(crate) control: EventControl,
}

impl ClickArgs {
    /// Suppress the widget's default action for this click.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
