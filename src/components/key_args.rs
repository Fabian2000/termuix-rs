//! Data for a [`Key`](super::Event::Key) event.

use super::event_control::EventControl;
use crate::console::KeyPress;

/// Details of a key press: which element fired it and the [`KeyPress`] (base key
/// plus modifiers), so shortcuts read as `args.press.ctrl && args.press.key ==
/// Key::Char('s')`.
#[derive(Debug, Clone)]
pub struct KeyArgs {
    /// The focused element's unique id, if it has one.
    pub id: Option<String>,
    /// The focused element's groups (shared ids), if any.
    pub groups: Vec<String>,
    /// The key press (base key and its modifiers).
    pub press: KeyPress,
    /// The focused element's content size `(width, height)`, so a widget's own key
    /// handling (e.g. a multiline input's Up/Down) can account for wrapping.
    pub size: (u16, u16),
    pub(crate) control: EventControl,
}

impl KeyArgs {
    /// Suppress the widget's default action for this key (e.g. stop it being
    /// inserted into an input, so Enter can mean "submit" instead of a newline).
    pub fn prevent_default(&self) {
        self.control.prevent();
    }

    /// Stop this event bubbling to ancestor handlers.
    pub fn stop_propagation(&self) {
        self.control.stop();
    }
}
