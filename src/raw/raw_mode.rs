//! Raw-mode session guard.

use std::io;
use std::sync::Mutex;

use super::sys;

/// The terminal state captured when raw mode was last enabled, so cooked mode can
/// be restored from any teardown path (guard drop, a panic, or an explicit exit),
/// not only by dropping the [`RawMode`] guard.
static SAVED: Mutex<Option<sys::RawState>> = Mutex::new(None);

/// Restore the terminal to the state saved when raw mode was enabled, if any.
///
/// Idempotent: the saved state is consumed, so a second call (or the guard's own
/// drop afterwards) is a no-op. This lets a clean-exit path return the terminal to
/// cooked mode even when the [`RawMode`] guard will never be dropped (for example
/// before [`std::process::exit`]).
pub fn restore() {
    let taken = SAVED.lock().ok().and_then(|mut saved| saved.take());
    if let Some(state) = taken {
        sys::disable(&state);
    }
}

/// An active raw-mode session.
///
/// While this guard is alive the terminal is in raw mode. When it is dropped,
/// including during unwinding from a panic, the original terminal state is
/// restored. Hold on to it for as long as you need raw control; let it drop to
/// return the terminal to normal.
///
/// ```no_run
/// let _raw = termuix::raw::enable_raw_mode()?;
/// // ... raw input/output here ...
/// // terminal is restored when `_raw` goes out of scope
/// # Ok::<(), std::io::Error>(())
/// ```
#[must_use = "raw mode is disabled the moment the guard is dropped"]
pub struct RawMode(());

impl Drop for RawMode {
    fn drop(&mut self) {
        restore();
    }
}

// Compile-time guarantee that the guard can be moved across threads on every
// platform (so it can be handed to a background thread). Fails to compile if a
// future change makes `RawMode` non-`Send`.
const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<RawMode>();
};

/// Enter raw mode, returning a guard that restores the terminal on drop.
///
/// Raw mode disables line buffering, echo, and special-character processing,
/// giving you a byte-at-a-time stream from the terminal.
///
/// # Errors
///
/// Returns an error if the terminal state cannot be read or switched to raw
/// mode.
pub fn enable_raw_mode() -> io::Result<RawMode> {
    let state = sys::enable()?;
    if let Ok(mut saved) = SAVED.lock() {
        *saved = Some(state);
    }
    Ok(RawMode(()))
}
