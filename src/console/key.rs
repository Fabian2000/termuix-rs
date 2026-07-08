//! A decoded key press.

/// A key read from the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable character (already decoded from UTF-8).
    Char(char),
    /// The Enter / Return key.
    Enter,
    /// The Tab key.
    Tab,
    /// The Backspace key.
    Backspace,
    /// The Escape key.
    Esc,
    /// The Delete (forward delete) key.
    Delete,
    /// The Insert key.
    Insert,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// The Home key.
    Home,
    /// The End key.
    End,
    /// The Page Up key.
    PageUp,
    /// The Page Down key.
    PageDown,
    /// A function key, e.g. `F(1)` for F1.
    F(u8),
    /// An input sequence that was read but not recognized.
    Unknown,
}
