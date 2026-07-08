//! A key press: a base [`Key`] plus the modifiers held with it.

use super::key::Key;

/// A decoded key press: the base [`Key`] and which modifiers were held.
///
/// Modifiers are separate from the key, so combinations like `Ctrl+Enter` or
/// `Ctrl+Up` are expressible (unlike baking Ctrl into the key). Match on
/// [`key`](KeyPress::key) and check the flags for shortcuts:
///
/// ```no_run
/// # use termuix::console::{Keyboard, Key};
/// # let mut keyboard = Keyboard::new();
/// match keyboard.read_key()? {
///     press if press.ctrl && press.key == Key::Char('s') => { /* save */ }
///     press => match press.key {
///         Key::Char('q') => { /* quit */ }
///         _ => {}
///     },
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyPress {
    /// The base key, without modifiers.
    pub key: Key,
    /// Whether Ctrl was held.
    pub ctrl: bool,
    /// Whether Alt was held.
    pub alt: bool,
    /// Whether Shift was held.
    pub shift: bool,
}

impl KeyPress {
    /// A key press with no modifiers.
    #[must_use]
    pub const fn new(key: Key) -> KeyPress {
        KeyPress { key, ctrl: false, alt: false, shift: false }
    }
}
