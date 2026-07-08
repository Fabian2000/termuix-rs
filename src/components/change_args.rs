//! Data for a [`Change`](super::Event::Change) event.

use super::event_control::EventControl;

/// Details of a controlled widget's value change: which element changed and its new
/// value, rendered as a string (an [`input`](super::input)'s text, `"true"`/`"false"`
/// for a [`checkbox`](super::checkbox), the selected option for a
/// [`radio`](super::radio) / [`dropdown`](super::dropdown), or the number for a
/// [`slider`](super::slider)). The bound signal already holds the typed value; this
/// is for reacting to the change (live search, validation, autosave).
#[derive(Debug, Clone)]
pub struct ChangeArgs {
    /// The element's unique id, if it has one.
    pub id: Option<String>,
    /// The element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The new value, as a string.
    pub value: String,
    pub(crate) control: EventControl,
}

impl ChangeArgs {
    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
