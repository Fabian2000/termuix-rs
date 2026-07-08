//! Diff rendering: turn the difference between two buffers into minimal output.

use std::fmt::Write as _;

use unicode_width::UnicodeWidthChar;

use super::buffer::Buffer;
use crate::console::{Color, append_attribute_sgr};

/// Append the escape sequences needed to turn `front` (what is on screen) into
/// `back` (the desired frame) to `out`, and update `front` to match.
///
/// Only changed cells are emitted. Cursor moves are emitted only when the
/// position jumps, and color sequences only when the pen changes, keeping the
/// output small. `out` is cleared first and its capacity is reused.
pub fn render(front: &mut Buffer, back: &Buffer, out: &mut String) {
    out.clear();
    let mut pen: Option<(Color, Color, u8)> = None;
    let mut cursor: Option<(u16, u16)> = None;
    let width = back.width();
    let height = back.height();

    for y in 0..height {
        for x in 0..width {
            let (Some(new), old) = (back.get(x, y), front.get(x, y)) else {
                continue;
            };
            if Some(new) == old {
                continue;
            }
            // Continuation cell of a wide char: covered by the char to its left.
            // Update our copy but emit nothing and leave the cursor alone.
            if new.ch == '\0' {
                front.set(x, y, new);
                continue;
            }

            if cursor != Some((x, y)) {
                let _ = write!(out, "\x1b[{};{}H", y + 1, x + 1);
            }
            if pen != Some((new.foreground, new.background, new.attributes)) {
                // Reset first so previously-set attributes are cleared, then set
                // attributes, foreground, and background in one sequence.
                out.push_str("\x1b[0");
                append_attribute_sgr(new.attributes, out);
                out.push(';');
                new.foreground.append_sgr(false, out);
                out.push(';');
                new.background.append_sgr(true, out);
                out.push('m');
                pen = Some((new.foreground, new.background, new.attributes));
            }
            out.push(new.ch);
            front.set(x, y, new);
            // The terminal advances the cursor by the character's display width.
            let advance = u16::try_from(UnicodeWidthChar::width(new.ch).unwrap_or(1)).unwrap_or(1);
            let next = x.saturating_add(advance.max(1));
            cursor = if next < width { Some((next, y)) } else { None };
        }
    }
}
