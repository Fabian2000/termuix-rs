//! Terminal resize detection.
//!
//! The mechanism is platform-specific (`SIGWINCH` on Unix, size-change polling
//! on Windows) but the primitive is identical: ask whether the terminal has
//! been resized since the last check.

use std::io;

use super::sys;

/// Return whether the terminal has been resized since the previous call.
///
/// The first call establishes a baseline and returns `Ok(false)`. After a
/// resize this returns `Ok(true)` once; the caller should then re-query
/// [`size`](super::size) to get the new dimensions.
///
/// # Errors
///
/// Returns an error if the platform resize check fails.
pub fn resize_pending() -> io::Result<bool> {
    // The Unix backend cannot fail (a signal flag); the Windows backend polls
    // the size and may fail. Normalize both to the same fallible API here.
    #[cfg(unix)]
    {
        Ok(sys::resize_pending())
    }
    #[cfg(windows)]
    {
        sys::resize_pending()
    }
}
