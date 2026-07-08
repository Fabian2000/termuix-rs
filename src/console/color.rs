//! Terminal colors and the SGR sequences that select them.

use std::fmt::Write as _;
use std::io;

use super::state;
use crate::raw;

/// A terminal color.
///
/// Covers the terminal's default color, the 16 named ANSI colors, the 256-color
/// palette, and full 24-bit truecolor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// The terminal's configured default color.
    Default,

    /// Standard black.
    Black,
    /// Standard red.
    Red,
    /// Standard green.
    Green,
    /// Standard yellow.
    Yellow,
    /// Standard blue.
    Blue,
    /// Standard magenta.
    Magenta,
    /// Standard cyan.
    Cyan,
    /// Standard white.
    White,

    /// Bright (high-intensity) black, usually rendered as gray.
    BrightBlack,
    /// Bright red.
    BrightRed,
    /// Bright green.
    BrightGreen,
    /// Bright yellow.
    BrightYellow,
    /// Bright blue.
    BrightBlue,
    /// Bright magenta.
    BrightMagenta,
    /// Bright cyan.
    BrightCyan,
    /// Bright white.
    BrightWhite,

    /// A color from the 256-color palette.
    Ansi256(u8),

    /// A 24-bit truecolor value.
    Rgb(u8, u8, u8),

    /// A 24-bit truecolor value given as a hex string, e.g. `Hex("#ff8000")`.
    ///
    /// Accepts `#rrggbb`, `#rgb`, or the same without the leading `#`. Invalid
    /// hex falls back to the terminal default color instead of failing. For
    /// runtime strings that you want validated up front, use [`Color::from_hex`].
    Hex(&'static str),
}

impl Color {
    /// Append this color's SGR parameters (without the surrounding `ESC[` and
    /// `m`) to `buf`, selecting either the foreground or background variant.
    pub(crate) fn append_sgr(self, background: bool, buf: &mut String) {
        match self {
            Color::Default => buf.push_str(if background { "49" } else { "39" }),
            Color::Black => buf.push_str(if background { "40" } else { "30" }),
            Color::Red => buf.push_str(if background { "41" } else { "31" }),
            Color::Green => buf.push_str(if background { "42" } else { "32" }),
            Color::Yellow => buf.push_str(if background { "43" } else { "33" }),
            Color::Blue => buf.push_str(if background { "44" } else { "34" }),
            Color::Magenta => buf.push_str(if background { "45" } else { "35" }),
            Color::Cyan => buf.push_str(if background { "46" } else { "36" }),
            Color::White => buf.push_str(if background { "47" } else { "37" }),
            Color::BrightBlack => buf.push_str(if background { "100" } else { "90" }),
            Color::BrightRed => buf.push_str(if background { "101" } else { "91" }),
            Color::BrightGreen => buf.push_str(if background { "102" } else { "92" }),
            Color::BrightYellow => buf.push_str(if background { "103" } else { "93" }),
            Color::BrightBlue => buf.push_str(if background { "104" } else { "94" }),
            Color::BrightMagenta => buf.push_str(if background { "105" } else { "95" }),
            Color::BrightCyan => buf.push_str(if background { "106" } else { "96" }),
            Color::BrightWhite => buf.push_str(if background { "107" } else { "97" }),
            Color::Ansi256(n) => {
                let lead = if background { 48 } else { 38 };
                let _ = write!(buf, "{lead};5;{n}");
            }
            Color::Rgb(r, g, b) => {
                let lead = if background { 48 } else { 38 };
                let _ = write!(buf, "{lead};2;{r};{g};{b}");
            }
            Color::Hex(hex) => match parse_hex(hex) {
                Some((r, g, b)) => {
                    let lead = if background { 48 } else { 38 };
                    let _ = write!(buf, "{lead};2;{r};{g};{b}");
                }
                None => buf.push_str(if background { "49" } else { "39" }),
            },
        }
    }
}

impl Color {
    /// Parse a hex color string into a [`Color::Rgb`].
    ///
    /// Accepts `#rrggbb`, `#rgb`, or the same without the leading `#`. Returns
    /// `None` if the string is not valid hex.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Color> {
        let (r, g, b) = parse_hex(hex)?;
        Some(Color::Rgb(r, g, b))
    }

    /// The color's approximate 24-bit RGB value, used for blending (e.g. a
    /// translucent backdrop). `Default` is treated as black (a dark terminal),
    /// and named / 256-palette colors use the standard xterm values.
    #[must_use]
    pub(crate) fn to_rgb(self) -> (u8, u8, u8) {
        match self {
            Color::Rgb(r, g, b) => (r, g, b),
            Color::Hex(hex) => parse_hex(hex).unwrap_or((0, 0, 0)),
            Color::Default | Color::Black => (0, 0, 0),
            Color::Red => (205, 0, 0),
            Color::Green => (0, 205, 0),
            Color::Yellow => (205, 205, 0),
            Color::Blue => (0, 0, 238),
            Color::Magenta => (205, 0, 205),
            Color::Cyan => (0, 205, 205),
            Color::White => (229, 229, 229),
            Color::BrightBlack => (127, 127, 127),
            Color::BrightRed => (255, 0, 0),
            Color::BrightGreen => (0, 255, 0),
            Color::BrightYellow => (255, 255, 0),
            Color::BrightBlue => (92, 92, 255),
            Color::BrightMagenta => (255, 0, 255),
            Color::BrightCyan => (0, 255, 255),
            Color::BrightWhite => (255, 255, 255),
            Color::Ansi256(index) => ansi256_rgb(index),
        }
    }
}

/// The 24-bit RGB value of a 256-color palette index (standard xterm palette).
fn ansi256_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        // 0..=15: the 16 named ANSI colors.
        0 => (0, 0, 0),
        1 => (205, 0, 0),
        2 => (0, 205, 0),
        3 => (205, 205, 0),
        4 => (0, 0, 238),
        5 => (205, 0, 205),
        6 => (0, 205, 205),
        7 => (229, 229, 229),
        8 => (127, 127, 127),
        9 => (255, 0, 0),
        10 => (0, 255, 0),
        11 => (255, 255, 0),
        12 => (92, 92, 255),
        13 => (255, 0, 255),
        14 => (0, 255, 255),
        15 => (255, 255, 255),
        // 16..=231: a 6x6x6 color cube.
        16..=231 => {
            let n = index - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            (level(n / 36), level((n % 36) / 6), level(n % 6))
        }
        // 232..=255: 24 grays from 8 to 238.
        232..=255 => {
            let v = 8 + 10 * (index - 232);
            (v, v, v)
        }
    }
}

/// Parse `#rrggbb` / `#rgb` (with or without `#`) into RGB components.
fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let body = hex.strip_prefix('#').unwrap_or(hex);
    let mut nibbles = Vec::with_capacity(6);
    for c in body.chars() {
        nibbles.push(u8::try_from(c.to_digit(16)?).ok()?);
    }
    match nibbles.as_slice() {
        // #rgb shorthand: each digit is doubled (f -> ff).
        [r, g, b] => Some(((r << 4) | r, (g << 4) | g, (b << 4) | b)),
        [r1, r2, g1, g2, b1, b2] => {
            Some(((r1 << 4) | r2, (g1 << 4) | g2, (b1 << 4) | b2))
        }
        _ => None,
    }
}

/// Set the foreground (text) color for subsequent output.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn set_foreground(color: Color) -> io::Result<()> {
    state::set_foreground(color);
    let mut seq = String::from("\x1b[");
    color.append_sgr(false, &mut seq);
    seq.push('m');
    raw::write(seq.as_bytes())
}

/// The foreground color last set through [`set_foreground`].
///
/// This is the last-set pen, not the color at any particular cell: the terminal
/// cannot report its current color, so this reflects only the most recent change
/// made through this module. It is reset to [`Color::Default`] by [`reset`].
#[must_use]
pub fn last_foreground() -> Color {
    state::foreground()
}

/// Set the background color for subsequent output.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn set_background(color: Color) -> io::Result<()> {
    state::set_background(color);
    let mut seq = String::from("\x1b[");
    color.append_sgr(true, &mut seq);
    seq.push('m');
    raw::write(seq.as_bytes())
}

/// The background color last set through [`set_background`].
///
/// This is the last-set pen, not the color at any particular cell: the terminal
/// cannot report its current color, so this reflects only the most recent change
/// made through this module. It is reset to [`Color::Default`] by [`reset`].
#[must_use]
pub fn last_background() -> Color {
    state::background()
}

/// Reset all colors and text attributes to the terminal default.
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn reset() -> io::Result<()> {
    state::reset();
    raw::write(b"\x1b[0m")
}
