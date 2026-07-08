//! Terminal (TTY) detection.

use super::Stream;
use super::sys;

/// Report whether the given standard stream is connected to a terminal.
///
/// The upper layers use this to decide whether emitting escape sequences makes
/// sense (e.g. when output is redirected to a file or pipe, it does not).
#[must_use]
pub fn is_tty(stream: Stream) -> bool {
    sys::is_tty(stream)
}
