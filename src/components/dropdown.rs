//! A dropdown (select) control, controlled by a [`Signal<String>`].
//!
//! Composed from primitives (like [`tree`](super::tree)): a collapsed field shows
//! the current value and a caret; clicking it toggles an overlay list of options
//! (positioned below the field, on a high z-index so it paints over siblings).
//! Clicking an option selects it and closes the list. The open/closed state is
//! component-local persistent state (a hook); the SELECTION lives in the caller's
//! signal.

use super::border::Border;
use super::focusable::Focusable;
use super::direction::Direction;
use super::event::Event;
use super::event_args::EventArgs;
use super::offset::Offset;
use super::signal::{Signal, signal};
use super::style::Style;
use super::ui::{Ui, stack_panel, text};
use crate::console::{Color, Key};

/// Caret glyphs for the closed and open states.
const CLOSED: char = '▾';
const OPEN: char = '▴';

/// A dropdown bound to `selected`, choosing from `options`.
///
/// Focusable; click (or Enter/Space) toggles the list, and each option is
/// focusable too (Tab to move, Enter to pick). The overlay has an opaque
/// background so it is readable over whatever it covers.
#[must_use]
pub fn dropdown(options: impl Into<Vec<String>>, selected: &Signal<String>) -> Ui {
    let options = options.into();
    // Component-local persistent open/closed state (a hook).
    let open = signal(false);
    let is_open = open.get();

    let current = selected.get();
    let label = if current.is_empty() { "(select)".to_owned() } else { current };
    let caret = if is_open { OPEN } else { CLOSED };

    let toggle = open;
    let key_open = open;
    let field = text(format!("{label} {caret}"))
        .focusable(Focusable::Tab)
        .on_default(Event::Click, move |_| toggle.update(|value| *value = !*value))
        .on_default(Event::Key, move |args| {
            if let EventArgs::Key(event) = args
                && event.press.key == Key::Down
            {
                // First Down opens; once open, Down moves into the first option.
                if key_open.get() {
                    super::engine::focus(&option_id(0));
                } else {
                    key_open.set(true);
                }
            }
        });

    let mut children = vec![field];
    if is_open {
        children.push(overlay(&options, *selected, open));
    }
    stack_panel(Direction::Vertical, children)
}

/// The element id for the option at `index` (namespaced for programmatic focus).
fn option_id(index: usize) -> String {
    format!("__dropdown_opt_{index}")
}

/// Build the open option list: an opaque, bordered panel placed just below the
/// field and raised above siblings via z-index. Options are arrow-navigable
/// (Up/Down between them, Enter/click to pick, Esc to close).
fn overlay(options: &[String], selected: Signal<String>, open: Signal<bool>) -> Ui {
    let count = options.len();
    let rows: Vec<Ui> = options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let value = option.clone();
            let select = selected;
            let close = open;
            let key_close = open;
            text(option.clone())
                .id(option_id(index))
                .focusable(Focusable::Tab)
                .on_default(Event::Click, move |_| {
                    select.set(value.clone());
                    super::engine::note_change(value.clone());
                    close.set(false);
                })
                .on_default(Event::Key, move |args| {
                    if let EventArgs::Key(event) = args {
                        match event.press.key {
                            Key::Down if index + 1 < count => {
                                super::engine::focus(&option_id(index + 1));
                            }
                            Key::Up if index > 0 => super::engine::focus(&option_id(index - 1)),
                            Key::Esc => key_close.set(false),
                            _ => {}
                        }
                    }
                })
        })
        .collect();

    let panel = Style {
        border: Some(Border::Single),
        // Opaque popup background so options are readable over any content beneath.
        bg: Some(Color::Ansi256(236)),
        // Out of flow, dropped one row below the closed control (like an overlay).
        position: Some((Offset::Ch(0), Offset::Ch(1))),
        // Above the rest of the layout (like an overlay).
        z_index: 100,
        ..Style::default()
    };
    stack_panel(Direction::Vertical, rows).style(&panel)
}
