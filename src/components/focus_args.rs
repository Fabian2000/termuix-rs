//! Data for a [`Focus`](super::Event::Focus) event.

use super::event_control::EventControl;

/// Details of a focus change: which element received focus.
#[derive(Debug, Clone)]
pub struct FocusArgs {
    /// The focused element's unique id, if it has one.
    pub id: Option<String>,
    /// The focused element's groups (shared ids), if any.
    pub groups: Vec<String>,
    pub(crate) control: EventControl,
}

impl FocusArgs {
    /// Suppress the widget's default action for this focus change.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
