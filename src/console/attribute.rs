//! Text attributes (bold, underline, ...) and the SGR codes that enable them.

use std::io;

use super::state;
use crate::raw;

/// A text attribute that changes how following output is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    /// Bold or increased intensity.
    Bold,
    /// Faint or decreased intensity.
    Dim,
    /// Italic.
    Italic,
    /// Underline.
    Underline,
    /// Slow blink.
    Blink,
    /// Swap foreground and background colors.
    Reverse,
    /// Hidden (not displayed).
    Hidden,
    /// Crossed-out text.
    Strikethrough,
}

impl Attribute {
    /// The SGR parameter that enables this attribute.
    fn sgr_code(self) -> u8 {
        match self {
            Attribute::Bold => 1,
            Attribute::Dim => 2,
            Attribute::Italic => 3,
            Attribute::Underline => 4,
            Attribute::Blink => 5,
            Attribute::Reverse => 7,
            Attribute::Hidden => 8,
            Attribute::Strikethrough => 9,
        }
    }

    /// A unique single-bit mask used to track this attribute in shadow state.
    pub(crate) fn bit(self) -> u8 {
        match self {
            Attribute::Bold => 1 << 0,
            Attribute::Dim => 1 << 1,
            Attribute::Italic => 1 << 2,
            Attribute::Underline => 1 << 3,
            Attribute::Blink => 1 << 4,
            Attribute::Reverse => 1 << 5,
            Attribute::Hidden => 1 << 6,
            Attribute::Strikethrough => 1 << 7,
        }
    }
}

/// Enable a text attribute for subsequent output.
///
/// Attributes stay active until cleared with [`reset`](super::reset).
///
/// # Errors
///
/// Returns an error if writing the escape sequence fails.
pub fn set_attribute(attribute: Attribute) -> io::Result<()> {
    state::add_attribute(attribute);
    // sgr_code is always a single decimal digit (1-9).
    let digit = b'0' + attribute.sgr_code();
    let seq = [b'\x1b', b'[', digit, b'm'];
    raw::write(&seq)
}

/// Append the SGR parameters for every attribute set in `mask` to `out`, each
/// prefixed with `;` (so it can follow a leading `\x1b[0`).
pub(crate) fn append_attribute_sgr(mask: u8, out: &mut String) {
    for attribute in [
        Attribute::Bold,
        Attribute::Dim,
        Attribute::Italic,
        Attribute::Underline,
        Attribute::Blink,
        Attribute::Reverse,
        Attribute::Hidden,
        Attribute::Strikethrough,
    ] {
        if mask & attribute.bit() != 0 {
            out.push(';');
            out.push(char::from(b'0' + attribute.sgr_code()));
        }
    }
}

/// Report whether an attribute is currently enabled.
///
/// This reflects attributes set through [`set_attribute`]; it is cleared by
/// [`reset`](super::reset). Attributes set by writing raw escape sequences are
/// not tracked.
#[must_use]
pub fn is_attribute_set(attribute: Attribute) -> bool {
    state::has_attribute(attribute)
}
