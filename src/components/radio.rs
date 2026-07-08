//! A radio button, one option of a group backed by a shared [`Signal`].
//!
//! Renders `◯ label` when unselected and `◉ label` when selected. Clicking or
//! pressing Enter/Space selects it (sets the group signal to this button's value).

use super::event::Event;
use super::focusable::Focusable;
use super::signal::Signal;
use super::ui::{Kind, Ui};

/// Unselected and selected glyphs (geometric circles, single-width, not emoji).
const UNSELECTED: char = '◯';
const SELECTED: char = '◉';

/// A radio button for `value` within the group backed by `group`. Selected when
/// the group's value equals `value`.
#[must_use]
pub fn radio<T>(group: &Signal<T>, value: T, label: impl Into<String>) -> Ui
where
    T: Clone + PartialEq + std::fmt::Display + Send + Sync + 'static,
{
    let glyph = if group.get() == value { SELECTED } else { UNSELECTED };
    let content = format!("{glyph} {}", label.into());
    let group = *group;
    Ui::new(Kind::Text(content))
        .focusable(Focusable::Tab)
        .on_default(Event::Click, move |_| {
            group.set(value.clone());
            super::engine::note_change(value.to_string());
        })
}
