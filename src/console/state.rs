//! Shadow state for values the terminal cannot report back.
//!
//! Terminals are write-only for styling: there is no escape sequence to query
//! the current color or attributes. To offer getters we remember what was last
//! set through this module. The state only reflects changes made via the
//! `console` API; writing raw escape sequences directly bypasses it.

use std::sync::{Mutex, MutexGuard};

use super::attribute::Attribute;
use super::color::Color;

struct State {
    foreground: Color,
    background: Color,
    attributes: u8,
    cursor: (u16, u16),
}

static STATE: Mutex<State> = Mutex::new(State {
    foreground: Color::Default,
    background: Color::Default,
    attributes: 0,
    cursor: (0, 0),
});

/// Lock the state, recovering the inner value if a previous holder panicked.
/// This never panics, in line with the project's no-panic policy.
fn lock() -> MutexGuard<'static, State> {
    match STATE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub(crate) fn set_foreground(color: Color) {
    lock().foreground = color;
}

pub(crate) fn foreground() -> Color {
    lock().foreground
}

pub(crate) fn set_background(color: Color) {
    lock().background = color;
}

pub(crate) fn background() -> Color {
    lock().background
}

pub(crate) fn add_attribute(attribute: Attribute) {
    lock().attributes |= attribute.bit();
}

pub(crate) fn has_attribute(attribute: Attribute) -> bool {
    lock().attributes & attribute.bit() != 0
}

pub(crate) fn reset() {
    let mut state = lock();
    state.foreground = Color::Default;
    state.background = Color::Default;
    state.attributes = 0;
}

pub(crate) fn set_cursor(x: u16, y: u16) {
    lock().cursor = (x, y);
}

pub(crate) fn cursor() -> (u16, u16) {
    lock().cursor
}
