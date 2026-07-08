//! Unbuffered byte I/O on stdin/stdout.

use std::io::{self, Read, Write};

/// Read raw bytes from stdin into `buf`, returning the number read.
///
/// In raw mode this returns as soon as any input is available. Returns `Ok(0)`
/// only on end-of-input.
///
/// # Errors
///
/// Returns an error if reading from stdin fails.
pub fn read(buf: &mut [u8]) -> io::Result<usize> {
    io::stdin().lock().read(buf)
}

/// Discard any pending, unread terminal input.
///
/// Called during teardown after disabling mouse reporting: the terminal may have
/// already queued input we never read (typically a burst of mouse-motion
/// reports). Draining it here keeps those bytes out of the tty buffer, where the
/// shell would otherwise echo them as stray characters after the program exits.
pub fn drain_input() {
    super::sys::drain();
}

/// Write raw bytes to stdout and flush them immediately.
///
/// # Errors
///
/// Returns an error if writing to or flushing stdout fails.
pub fn write(bytes: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)?;
    out.flush()
}
