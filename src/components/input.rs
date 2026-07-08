//! A single-line text input, controlled by a [`Signal<String>`].
//!
//! State lives in the caller's signal (like a controlled component); the cursor
//! is component-local persistent state (a hook). Supports keyboard editing and
//! mouse: clicking positions the cursor.

use super::char_limit::CharLimit;
use super::focusable::Focusable;
use super::event::Event;
use super::event_args::EventArgs;
use super::signal::{Signal, signal};
use super::ui::{Kind, Ui};
use crate::console::Key;

/// A text input bound to `value`. `multiline` chooses single-line (scrolls
/// horizontally, ignores height) or multiline (wraps to the width, honors height,
/// and accepts newlines).
///
/// The input is focusable and its text is selectable. Type to insert at the
/// cursor; Backspace/Delete edit; Left/Right/Home/End move; clicking positions
/// the cursor. In a multiline input, Enter inserts a newline as a DEFAULT action,
/// so a `.on(Event::Key, ..)` handler that calls `prevent_default()` can redirect
/// Enter (e.g. to submit).
#[must_use]
pub fn input(value: &Signal<String>, multiline: bool) -> Ui {
    let text = value.get();
    let length = text.chars().count();
    // Component-local persistent cursor (a hook), clamped to the text length. It
    // starts at the end of any pre-existing text so mounting a pre-filled input
    // (e.g. a rename field) places the caret after the text rather than before it.
    let cursor = signal(length);
    let caret = cursor.get().min(length);
    // A stable key for the multiline vertical scroll offset, derived from the
    // persistent cursor hook so it survives re-renders without a user-set id.
    let scroll_id = format!("\u{1}input:{}", cursor.ptr_id());

    let key_value = *value;
    let key_cursor = cursor;
    let key_scroll_id = scroll_id.clone();
    let mouse_cursor = cursor;
    let mouse_value = *value;
    let mouse_scroll_id = scroll_id.clone();
    // Shared with the `.max_length` builder (set later this render); the edit
    // handler reads it on each key press.
    let limit = CharLimit::unlimited();
    let edit_limit = limit.clone();

    Ui::new(Kind::Input {
        value: text,
        cursor: caret,
        multiline,
        placeholder: String::new(),
        password: false,
        max_length: limit,
        scroll_id,
    })
        .focusable(Focusable::Tab)
        .selectable()
        // Editing is a DEFAULT action: a user `.on(Event::Key, ..)` that calls
        // `prevent_default()` (e.g. Enter = submit) stops the key being inserted.
        .on_default(Event::Key, move |args| {
            if let EventArgs::Key(event) = args {
                edit(
                    key_value,
                    key_cursor,
                    event.press.key,
                    multiline,
                    edit_limit.get(),
                    event.size,
                    &key_scroll_id,
                );
            }
        })
        .on_default(Event::MouseDown, move |args| {
            if let EventArgs::MouseDown(event) = args {
                if multiline {
                    // Map the click to a cursor position using the same wrapping the
                    // renderer applied (event.size is the content width x height, minus
                    // the scrollbar column on overflow). Add the vertical scroll offset
                    // so a click in a scrolled input lands on the visible line.
                    let text = mouse_value.get();
                    let text_w =
                        super::layout::input_text_width(&text, event.size.0, event.size.1);
                    // Use the input's actual (possibly free-scrolled) vertical offset,
                    // so a click resolves to the line the user sees.
                    let voffset = super::engine::scroll_offset(&mouse_scroll_id).1;
                    let index = super::layout::cursor_from_click(
                        &text,
                        text_w,
                        event.local.y.saturating_add(voffset),
                        event.local.x,
                    );
                    mouse_cursor.set(index);
                } else {
                    // Width-aware click mapping (accounts for horizontal scroll and
                    // wide characters), so the caret lands on the right char.
                    let index = super::layout::single_line_click(
                        &mouse_value.get(),
                        mouse_cursor.get(),
                        event.size.0,
                        event.local.x,
                    );
                    mouse_cursor.set(index);
                }
            }
        })
}

/// Apply a key press to the input's text and cursor. In a multiline input, Enter
/// inserts a newline; in a single-line input it is ignored (left for a submit
/// handler).
fn edit(
    value: Signal<String>,
    cursor: Signal<usize>,
    key: Key,
    multiline: bool,
    max_length: usize,
    size: (u16, u16),
    scroll_id: &str,
) {
    let mut chars: Vec<char> = value.get().chars().collect();
    let mut at = cursor.get().min(chars.len());
    let full = chars.len() >= max_length;
    match key {
        Key::Char(c) => {
            if full {
                return;
            }
            chars.insert(at, c);
            at += 1;
        }
        Key::Enter if multiline => {
            if full {
                return;
            }
            chars.insert(at, '\n');
            at += 1;
        }
        Key::Backspace => {
            if at > 0 {
                at -= 1;
                chars.remove(at);
            }
        }
        Key::Delete => {
            if at < chars.len() {
                chars.remove(at);
            }
        }
        Key::Left => at = at.saturating_sub(1),
        Key::Right => {
            if at < chars.len() {
                at += 1;
            }
        }
        Key::Up | Key::Down if multiline => {
            // Move the caret one visual line up/down, keeping its column, using the
            // same wrapping the renderer applied.
            let text: String = chars.iter().collect();
            let width = super::layout::input_text_width(&text, size.0, size.1);
            let (row, col) = super::layout::caret_row_col(&text, at, width);
            at = if key == Key::Up && row == 0 {
                0 // already on the first line: go to the start
            } else {
                let target = if key == Key::Up { row - 1 } else { row.saturating_add(1) };
                super::layout::cursor_from_click(&text, width, target, col)
            };
        }
        Key::Home => at = 0,
        Key::End => at = chars.len(),
        _ => return,
    }
    let text: String = chars.iter().collect();
    // Keep the caret visible: nudge the (possibly free-scrolled) vertical offset so
    // the caret's row sits within the viewport, without otherwise disturbing it.
    if multiline {
        let width = super::layout::input_text_width(&text, size.0, size.1);
        let (row, _) = super::layout::caret_row_col(&text, at, width);
        let height = size.1.max(1);
        let off = super::engine::scroll_offset(scroll_id).1;
        let visible = off.min(row).max(row.saturating_sub(height.saturating_sub(1)));
        if visible != off {
            super::engine::set_scroll_offset(scroll_id, (0, visible));
        }
    }
    // Fire Change only when the text actually changed (navigation keys move the
    // caret without editing).
    if value.with(|current| current != &text) {
        super::engine::note_change(text.clone());
    }
    value.set(text);
    cursor.set(at);
}
