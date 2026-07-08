//! Full-screen TUI mode: alternate screen, raw mode, engine lifecycle, and the
//! input loop.
//!
//! The library OWNS input. A caller registers a view with
//! [`set_frame`](super::set_frame) and then calls [`enable_tui_mode`], which
//! drives both input and rendering and blocks until the `active` signal is set
//! to `false`. There is no separate run loop for the caller to write.

use std::io;

use super::engine;
use super::signal::Signal;
use crate::console::{InputEvent, Keyboard};
use crate::raw::{self, RawMode};

/// Fallback size when the terminal size cannot be queried.
const FALLBACK_SIZE: (u16, u16) = (80, 24);

/// RAII guard for an active session: raw mode + alternate screen + a running
/// engine. Dropping it stops the engine and restores the terminal, even on a
/// panic or an I/O error in the input loop.
struct Session {
    _raw: RawMode,
}

impl Session {
    fn enter() -> io::Result<Session> {
        let raw_guard = raw::enable_raw_mode()?;
        // Alt screen, hide cursor, clear, home; then enable SGR mouse reporting
        // (button press/release + any-motion tracking, extended coordinates).
        raw::write(b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H\x1b[?1000h\x1b[?1003h\x1b[?1006h")?;
        // Push the kitty keyboard protocol (flag 1 = disambiguate escape codes) so
        // combinations legacy encoding cannot express arrive as `CSI codepoint;mods u`
        // (e.g. Ctrl+Enter = `CSI 13;5u`, distinct from a plain Enter). Terminals
        // that do not support it silently ignore this; plain keys are unchanged.
        raw::write(b"\x1b[>1u")?;
        let (cols, rows) = raw::size().map_or(FALLBACK_SIZE, |size| (size.cols, size.rows));
        engine::start(cols, rows);
        Ok(Session { _raw: raw_guard })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Tear the full-screen TUI down and return the terminal to a normal state: stop
/// the render engine, pop the kitty keyboard protocol, disable mouse reporting,
/// show the cursor, leave the alternate screen, drain any input the terminal
/// already queued, and restore cooked mode.
///
/// This is what the [`Session`] guard runs on drop (so a normal return or a panic
/// unwinds cleanly), and what [`exit`] runs before terminating. It is idempotent
/// and safe to call even when no session is active, so a teardown path can call it
/// unconditionally.
pub(crate) fn restore_terminal() {
    engine::stop();
    // Best effort during teardown; a failed write here cannot be usefully handled.
    let _ = raw::write(b"\x1b[<u\x1b[?1006l\x1b[?1003l\x1b[?1000l\x1b[?25h\x1b[?1049l");
    // Reporting is off now, so discard any mouse reports the terminal already
    // queued, or the shell would echo them as stray bytes (e.g. `35;84;14M`).
    raw::drain_input();
    // Return the terminal to cooked mode even if the `RawMode` guard is never
    // dropped (the case that matters for `exit`, which never returns).
    raw::restore();
}

/// Cleanly shut the TUI down, then exit the process with `code`.
///
/// Call this instead of [`std::process::exit`] from inside a running TUI: it runs
/// the same teardown as leaving [`enable_tui_mode`] normally (restoring the terminal)
/// so the terminal is left in a sane state, with no leftover mouse-reporting bytes,
/// hidden cursor, or alternate screen. Safe to call from any thread or handler.
pub fn exit(code: i32) -> ! {
    restore_terminal();
    std::process::exit(code)
}

/// Run full-screen TUI mode until `active` is set to `false`.
///
/// Enables raw mode and the alternate screen, starts the render engine (which
/// continuously renders whatever [`set_frame`](super::set_frame) registered, or
/// a blank screen if nothing is set), and OWNS the input loop: it reads keys and
/// mouse events and dispatches them to the component tree's handlers. It blocks
/// while `*active` is `true`; when a handler sets it to `false`, the terminal is
/// restored and this returns.
///
/// Global keys (quit, copy, ...) are handled declaratively with
/// `.on(Event::Key, ..)` on the root element, since key events bubble there.
/// Typically the caller keeps an `active` signal and a root handler flips it,
/// e.g. Ctrl+Q -> `active.set(false)`.
///
/// # Errors
///
/// Returns an error if raw mode cannot be enabled or terminal I/O fails.
pub fn enable_tui_mode(active: &Signal<bool>) -> io::Result<()> {
    let _session = Session::enter()?;
    let mut keyboard = Keyboard::new();
    while active.get() {
        match keyboard.read_input()? {
            InputEvent::Key(press) => engine::dispatch_key(press),
            InputEvent::Mouse(mouse) => engine::dispatch_mouse(mouse),
        }
    }
    Ok(())
}
