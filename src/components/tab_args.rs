//! Data for the tab events of a [`tab_panel`](super::tab_panel).

use super::event_control::EventControl;

/// Details of a tab event ([`TabSelect`](super::Event::TabSelect),
/// [`TabClose`](super::Event::TabClose), [`TabAdd`](super::Event::TabAdd), or
/// [`TabReorder`](super::Event::TabReorder)). The [`Event`](super::Event) the
/// handler subscribed to says which of these it is.
#[derive(Debug, Clone)]
pub struct TabArgs {
    /// The panel element's id, if it has one.
    pub id: Option<String>,
    /// The panel element's groups, if any.
    pub groups: Vec<String>,
    /// The tab the event concerns (the selected / closed / dragged tab). `0` for
    /// [`TabAdd`](super::Event::TabAdd).
    pub index: usize,
    /// For [`TabReorder`](super::Event::TabReorder): the position the tab moved to.
    /// `None` for the other tab events.
    pub to: Option<usize>,
    pub(crate) control: EventControl,
}

impl TabArgs {
    /// Suppress the widget's default action for this event.
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
