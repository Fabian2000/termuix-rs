//! A checkbox, controlled by a [`Signal<bool>`].
//!
//! Renders `▢ label` when off and `▣ label` when on. Focusable; clicking or
//! pressing Enter/Space toggles it (a default action, so a user handler may call
//! `prevent_default`).

use super::event::Event;
use super::focusable::Focusable;
use super::signal::Signal;
use super::ui::{Kind, Ui};

/// Unchecked and checked glyphs (geometric squares, single-width, not emoji).
const UNCHECKED: char = '▢';
const CHECKED: char = '▣';

/// A checkbox bound to `checked`, labelled with `label`.
#[must_use]
pub fn checkbox(checked: &Signal<bool>, label: impl Into<String>) -> Ui {
    let glyph = if checked.get() { CHECKED } else { UNCHECKED };
    let content = format!("{glyph} {}", label.into());
    let toggle = *checked;
    Ui::new(Kind::Text(content))
        .focusable(Focusable::Tab)
        .on_default(Event::Click, move |_| {
            let next = !toggle.get();
            toggle.set(next);
            super::engine::note_change(next.to_string());
        })
}
