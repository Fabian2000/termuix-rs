//! A horizontal slider, controlled by a [`Signal<u16>`].
//!
//! Focusable; Left/Right/Home/End adjust the value, and clicking the track sets
//! the value proportionally to where it was clicked (using the mouse's local x
//! and the element's rendered width).

use super::event::Event;
use super::focusable::Focusable;
use super::event_args::EventArgs;
use super::signal::Signal;
use super::ui::{Kind, Ui};
use crate::console::Key;

/// A horizontal slider bound to `value`, ranging `0..=max`. Fills the width.
#[must_use]
pub fn slider(value: &Signal<u16>, max: u16) -> Ui {
    let current = value.get().min(max);
    let on_click = *value;
    let on_key = *value;
    Ui::new(Kind::Slider { value: current, max })
        .focusable(Focusable::Tab)
        .on_default(Event::MouseDown, move |args| {
            if let EventArgs::MouseDown(event) = args {
                let track = event.size.0.saturating_sub(1).max(1);
                let ratio =
                    u32::from(event.local.x.min(track)) * u32::from(max) / u32::from(track);
                let next = u16::try_from(ratio).unwrap_or(max).min(max);
                if next != on_click.get() {
                    on_click.set(next);
                    super::engine::note_change(next.to_string());
                }
            }
        })
        .on_default(Event::Key, move |args| {
            if let EventArgs::Key(event) = args {
                let current = on_key.get();
                let next = match event.press.key {
                    Key::Left => current.saturating_sub(1),
                    Key::Right => current.saturating_add(1).min(max),
                    Key::Home => 0,
                    Key::End => max,
                    _ => current,
                };
                if next != current {
                    on_key.set(next);
                    super::engine::note_change(next.to_string());
                }
            }
        })
}
