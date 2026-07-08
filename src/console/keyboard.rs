//! Reads and decodes key presses from the terminal.

use std::collections::VecDeque;
use std::io;
use std::str;

use super::input_event::InputEvent;
use super::key::Key;
use super::key_press::KeyPress;
use super::mouse_action::MouseAction;
use super::mouse_button::MouseButton;
use super::mouse_input::MouseInput;
use crate::raw;

/// Reads key presses from the terminal, decoding escape sequences and UTF-8.
///
/// The terminal must be in raw mode (see [`raw::enable_raw_mode`]) while reading.
/// `Keyboard` keeps an internal buffer, so leftover bytes from one read are not
/// lost between calls.
///
/// ```no_run
/// use termuix::raw;
/// use termuix::console::{Keyboard, Key};
///
/// let _raw = raw::enable_raw_mode()?;
/// let mut keyboard = Keyboard::new();
/// loop {
///     match keyboard.read_key()?.key {
///         Key::Char('q') | Key::Esc => break,
///         key => { /* handle key */ }
///     }
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug, Default)]
pub struct Keyboard {
    buf: VecDeque<u8>,
}

impl Keyboard {
    /// Create a new keyboard reader.
    #[must_use]
    pub fn new() -> Self {
        Self { buf: VecDeque::new() }
    }

    /// Read and decode the next key press, blocking until one is available.
    ///
    /// The terminal must be in raw mode (see [`raw::enable_raw_mode`]) for keys
    /// to arrive one at a time without being echoed.
    ///
    /// # Errors
    ///
    /// Returns an error if reading from the terminal fails.
    pub fn read_key(&mut self) -> io::Result<KeyPress> {
        loop {
            match self.read_input()? {
                InputEvent::Key(key) => return Ok(key),
                InputEvent::Mouse(_) => {}
            }
        }
    }

    /// Read and decode the next input event: a key press or (with mouse
    /// reporting enabled, as TUI mode does) a mouse event. Blocks until one is
    /// available.
    ///
    /// # Errors
    ///
    /// Returns an error if reading from the terminal fails.
    pub fn read_input(&mut self) -> io::Result<InputEvent> {
        if self.buf.is_empty() && !self.fill()? {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }
        let Some(byte) = self.buf.pop_front() else {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        };
        let event = match byte {
            // CR or LF is Enter. (Ctrl+Enter is told apart via the kitty keyboard
            // protocol as `CSI 13;5u`, not by treating LF specially, which would
            // clash with Ctrl+J.)
            0x0d | 0x0a => InputEvent::Key(KeyPress::new(Key::Enter)),
            0x09 => InputEvent::Key(KeyPress::new(Key::Tab)),
            0x08 | 0x7f => InputEvent::Key(KeyPress::new(Key::Backspace)),
            0x1b => self.parse_escape(),
            // Ctrl+letter arrives as a C0 control byte (Ctrl+H/I/M alias
            // Backspace/Tab/Enter above and are indistinguishable in a terminal).
            0x01..=0x1a => InputEvent::Key(KeyPress {
                key: Key::Char(char::from(byte - 1 + b'a')),
                ctrl: true,
                alt: false,
                shift: false,
            }),
            0x00 => InputEvent::Key(KeyPress::new(Key::Unknown)),
            _ => InputEvent::Key(KeyPress::new(self.parse_utf8(byte)?)),
        };
        Ok(event)
    }

    /// Pull more bytes from the terminal. Returns `false` on end of input.
    fn fill(&mut self) -> io::Result<bool> {
        let mut tmp = [0u8; 64];
        let n = raw::read(&mut tmp)?;
        if n == 0 {
            return Ok(false);
        }
        self.buf.extend(tmp.iter().take(n).copied());
        Ok(true)
    }

    /// Pop the next buffered byte, refilling once if the buffer is empty.
    fn next_byte(&mut self) -> io::Result<Option<u8>> {
        if self.buf.is_empty() && !self.fill()? {
            return Ok(None);
        }
        Ok(self.buf.pop_front())
    }

    /// Pop the next byte of an in-progress escape sequence, blocking (refilling
    /// from the terminal) when the buffer has run dry. A CSI / mouse / SS3
    /// sequence can be split across two reads, especially during a burst of
    /// mouse-motion reports; without refilling, the parser would abandon the
    /// sequence and its tail (`Cb;Cx;Cy M`) would then leak out as typed text.
    /// Returns `None` only on EOF or a read error.
    fn seq_byte(&mut self) -> Option<u8> {
        self.next_byte().ok().flatten()
    }

    /// Decode a UTF-8 character whose first byte is `first`.
    fn parse_utf8(&mut self, first: u8) -> io::Result<Key> {
        let len = utf8_len(first);
        let mut bytes = Vec::with_capacity(len);
        bytes.push(first);
        for _ in 1..len {
            match self.next_byte()? {
                Some(b) => bytes.push(b),
                None => return Ok(Key::Unknown),
            }
        }
        match str::from_utf8(&bytes).ok().and_then(|s| s.chars().next()) {
            Some(c) => Ok(Key::Char(c)),
            None => Ok(Key::Unknown),
        }
    }

    /// Parse an escape sequence (the leading `ESC` has been consumed).
    fn parse_escape(&mut self) -> InputEvent {
        // A lone ESC has no further bytes buffered. We do not block waiting for
        // more, so a single Escape key is reported immediately.
        let Some(byte) = self.buf.pop_front() else {
            return InputEvent::Key(KeyPress::new(Key::Esc));
        };
        match byte {
            b'[' => self.parse_csi(),
            b'O' => InputEvent::Key(self.parse_ss3()),
            // `ESC` then a printable byte is Alt + that character.
            0x20..=0x7e => InputEvent::Key(KeyPress {
                key: Key::Char(char::from(byte)),
                ctrl: false,
                alt: true,
                shift: false,
            }),
            _ => InputEvent::Key(KeyPress::new(Key::Unknown)),
        }
    }

    /// Parse a CSI sequence (the leading `ESC[` has been consumed). Handles SGR
    /// mouse reports (`ESC[<...M/m`) as well as ordinary keys.
    fn parse_csi(&mut self) -> InputEvent {
        let Some(first) = self.seq_byte() else {
            return InputEvent::Key(KeyPress::new(Key::Unknown));
        };
        if first == b'<' {
            return self.parse_sgr_mouse();
        }
        let mut params = String::new();
        let mut byte = first;
        loop {
            match byte {
                b'0'..=b'9' | b';' => params.push(char::from(byte)),
                // `ESC[Z` is the terminal's back-tab (Shift+Tab): report it as
                // Tab with the Shift modifier set, so it reverses focus order.
                b'Z' => {
                    return InputEvent::Key(KeyPress {
                        key: Key::Tab,
                        ctrl: false,
                        alt: false,
                        shift: true,
                    });
                }
                _ => return InputEvent::Key(with_modifiers(csi_key(byte, &params), &params)),
            }
            let Some(next) = self.seq_byte() else {
                return InputEvent::Key(KeyPress::new(Key::Unknown));
            };
            byte = next;
        }
    }

    /// Parse an SGR mouse report `Cb ; Cx ; Cy (M|m)` (the `ESC[<` is consumed).
    fn parse_sgr_mouse(&mut self) -> InputEvent {
        let mut params = String::new();
        let final_byte = loop {
            let Some(byte) = self.seq_byte() else {
                return InputEvent::Key(KeyPress::new(Key::Unknown));
            };
            match byte {
                b'0'..=b'9' | b';' => params.push(char::from(byte)),
                b'M' | b'm' => break byte,
                _ => return InputEvent::Key(KeyPress::new(Key::Unknown)),
            }
        };
        let mut fields = params.split(';');
        let code = fields.next().and_then(|s| s.parse::<u16>().ok());
        let column = fields.next().and_then(|s| s.parse::<u16>().ok());
        let row = fields.next().and_then(|s| s.parse::<u16>().ok());
        let (Some(code), Some(column), Some(row)) = (code, column, row) else {
            return InputEvent::Key(KeyPress::new(Key::Unknown));
        };
        // Wheel events set bit 64; the low bit distinguishes up (64) from down
        // (65). Ctrl (bit 16) turns vertical wheel into horizontal scrolling.
        if code & 64 != 0 {
            let down = code & 1 != 0;
            let action = match (code & 16 != 0, down) {
                (true, false) => MouseAction::ScrollLeft,
                (true, true) => MouseAction::ScrollRight,
                (false, false) => MouseAction::ScrollUp,
                (false, true) => MouseAction::ScrollDown,
            };
            return InputEvent::Mouse(MouseInput {
                action,
                button: MouseButton::Left,
                x: column.saturating_sub(1),
                y: row.saturating_sub(1),
            });
        }
        let action = if code & 32 != 0 {
            MouseAction::Move
        } else if final_byte == b'M' {
            MouseAction::Down
        } else {
            MouseAction::Up
        };
        let button = match code & 3 {
            1 => MouseButton::Middle,
            2 => MouseButton::Right,
            _ => MouseButton::Left,
        };
        InputEvent::Mouse(MouseInput {
            action,
            button,
            x: column.saturating_sub(1),
            y: row.saturating_sub(1),
        })
    }

    /// Parse an SS3 sequence (the leading `ESC O` has been consumed).
    fn parse_ss3(&mut self) -> KeyPress {
        let key = match self.seq_byte() {
            Some(b'P') => Key::F(1),
            Some(b'Q') => Key::F(2),
            Some(b'R') => Key::F(3),
            Some(b'S') => Key::F(4),
            _ => Key::Unknown,
        };
        KeyPress::new(key)
    }
}

/// Combine a decoded key with the modifier parameter of a CSI sequence.
///
/// The modifier is the second numeric parameter (e.g. `CSI 1 ; 5 A` = Ctrl+Up);
/// its value minus one is a bitmask (1 = Shift, 2 = Alt, 4 = Ctrl).
fn with_modifiers(key: Key, params: &str) -> KeyPress {
    let mask = params
        .split(';')
        .nth(1)
        .and_then(|value| value.parse::<u8>().ok())
        .map_or(0, |value| value.saturating_sub(1));
    KeyPress { key, ctrl: mask & 4 != 0, alt: mask & 2 != 0, shift: mask & 1 != 0 }
}

/// Number of bytes in a UTF-8 sequence given its first byte.
fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else if first >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

/// Map a finished CSI sequence (final byte + numeric parameters) to a key.
fn csi_key(final_byte: u8, params: &str) -> Key {
    match final_byte {
        b'A' => Key::Up,
        b'B' => Key::Down,
        b'C' => Key::Right,
        b'D' => Key::Left,
        b'H' => Key::Home,
        b'F' => Key::End,
        b'~' => csi_tilde(params),
        // Kitty keyboard protocol: `CSI <codepoint> ; <mods> u`. Lets modern
        // terminals disambiguate keys legacy encoding cannot, e.g. Ctrl+Enter
        // (`CSI 13;5u`) versus a plain Enter. `with_modifiers` reads the mods.
        b'u' => csi_u(params),
        _ => Key::Unknown,
    }
}

/// Map a `CSI <codepoint> ; <mods> u` (kitty keyboard) sequence to a key using
/// its first numeric parameter (the key's Unicode codepoint).
fn csi_u(params: &str) -> Key {
    let Some(code) = params.split(';').next().and_then(|s| s.parse::<u32>().ok()) else {
        return Key::Unknown;
    };
    match code {
        13 | 10 => Key::Enter,
        9 => Key::Tab,
        27 => Key::Esc,
        8 | 127 => Key::Backspace,
        _ => char::from_u32(code).map_or(Key::Unknown, Key::Char),
    }
}

/// Map a `CSI <n> ~` sequence to a key using its first numeric parameter.
fn csi_tilde(params: &str) -> Key {
    let number = params.split(';').next().unwrap_or("");
    match number {
        "1" | "7" => Key::Home,
        "2" => Key::Insert,
        "3" => Key::Delete,
        "4" | "8" => Key::End,
        "5" => Key::PageUp,
        "6" => Key::PageDown,
        "11" => Key::F(1),
        "12" => Key::F(2),
        "13" => Key::F(3),
        "14" => Key::F(4),
        "15" => Key::F(5),
        "17" => Key::F(6),
        "18" => Key::F(7),
        "19" => Key::F(8),
        "20" => Key::F(9),
        "21" => Key::F(10),
        "23" => Key::F(11),
        "24" => Key::F(12),
        _ => Key::Unknown,
    }
}
