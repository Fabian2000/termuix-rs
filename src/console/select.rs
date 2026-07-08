//! A single-choice selection list navigated with the arrow keys.
//!
//! The list is shown in a scrolling window sized to the terminal, so it works
//! even when there are more options than fit on screen. Behavior can be refined
//! with [`SelectSettings`].

use std::io;

use super::attribute::{Attribute, set_attribute};
use super::color::reset;
use super::cursor;
use super::key::Key;
use super::keyboard::Keyboard;
use super::screen;
use super::select_settings::SelectSettings;
use super::text;
use crate::raw;

/// Fallback terminal height when the real size cannot be queried.
const FALLBACK_ROWS: u16 = 24;

/// Indices of the options whose text contains `query` (case-insensitive). When
/// `query` is empty, every option matches.
fn matching(options: &[&str], query: &str) -> Vec<usize> {
    if query.is_empty() {
        return (0..options.len()).collect();
    }
    let needle = query.to_lowercase();
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| option.to_lowercase().contains(needle.as_str()))
        .map(|(index, _)| index)
        .collect()
}

/// Start a new drawn line: a line break before all but the first, then clear it.
fn line_start(first: &mut bool) -> io::Result<()> {
    if *first {
        *first = false;
        // Return to column 0 without moving down: a redraw arrives here after a
        // `cursor::up`, which keeps the previous column.
        raw::write(b"\r")?;
    } else {
        raw::write(b"\r\n")?;
    }
    screen::clear_line()
}

/// Draw the optional search line and the visible window of matches. Leaves the
/// cursor on the last drawn line (no trailing line break).
fn draw(
    options: &[&str],
    matches: &[usize],
    selected: usize,
    offset: usize,
    window: usize,
    show_search: bool,
    query: &str,
) -> io::Result<()> {
    let mut first = true;
    if show_search {
        line_start(&mut first)?;
        text::write(&format!("search: {query}"))?;
    }
    for row in 0..window {
        line_start(&mut first)?;
        let position = offset + row;
        let Some(&index) = matches.get(position) else {
            continue;
        };
        let Some(option) = options.get(index) else {
            continue;
        };
        if position == selected {
            set_attribute(Attribute::Reverse)?;
            text::write(&format!("> {option}"))?;
            reset()?;
        } else {
            text::write(&format!("  {option}"))?;
        }
    }
    Ok(())
}

/// Scroll the window so that `selected` stays visible.
fn keep_visible(selected: usize, offset: usize, window: usize) -> usize {
    if selected < offset {
        selected
    } else if selected >= offset + window {
        selected + 1 - window
    } else {
        offset
    }
}

/// Show a selection list and return the index of the chosen option.
///
/// Navigate with the up and down arrows (wrapping at the ends), confirm with
/// Enter, or cancel with Esc. Returns `Some(index)` (the index into `options`)
/// on confirm, or `None` if cancelled or the list is empty. The list is erased
/// once the choice is made, leaving the cursor where the list began.
///
/// Pass `None` for `settings` to use the defaults, or `Some(SelectSettings)` to
/// refine the behavior (cancel with Esc, type-to-search). If there are more
/// options than fit on screen, the list scrolls to follow the selection. The
/// terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn select_list(options: &[&str], settings: Option<SelectSettings>) -> io::Result<Option<usize>> {
    let settings = settings.unwrap_or_default();
    let len = options.len();
    if len == 0 {
        return Ok(None);
    }

    let rows = raw::size().map_or(FALLBACK_ROWS, |size| size.rows);
    let mut viewport = usize::from(rows).saturating_sub(1).max(1);
    if settings.show_search {
        viewport = viewport.saturating_sub(1).max(1);
    }
    let window = len.min(viewport);
    let total = window + usize::from(settings.show_search);
    let up = u16::try_from(total.saturating_sub(1)).unwrap_or(u16::MAX);

    let mut query = String::new();
    let mut matches: Vec<usize> = (0..len).collect();
    let mut selected = 0;
    let mut offset = 0;

    draw(options, &matches, selected, offset, window, settings.show_search, &query)?;

    let mut keyboard = Keyboard::new();
    let result = loop {
        match keyboard.read_key()?.key {
            Key::Up if !matches.is_empty() => {
                selected = if selected == 0 { matches.len() - 1 } else { selected - 1 };
            }
            Key::Down if !matches.is_empty() => {
                selected = (selected + 1) % matches.len();
            }
            Key::Enter => match matches.get(selected) {
                Some(&index) => break Some(index),
                None => continue,
            },
            Key::Esc if settings.allow_cancel => break None,
            Key::Backspace if settings.show_search => {
                if query.pop().is_some() {
                    matches = matching(options, &query);
                    selected = 0;
                    offset = 0;
                }
            }
            Key::Char(c) if settings.show_search => {
                query.push(c);
                matches = matching(options, &query);
                selected = 0;
                offset = 0;
            }
            _ => continue,
        }
        offset = keep_visible(selected, offset, window);
        cursor::up(up)?;
        draw(options, &matches, selected, offset, window, settings.show_search, &query)?;
    };

    // Erase the drawn block, leaving the cursor where it began. Return to
    // column 0 first so the whole first line is cleared too.
    cursor::up(up)?;
    raw::write(b"\r")?;
    screen::clear_below()?;
    Ok(result)
}

/// Write `prompt`, then show a selection list. After a choice is made the list
/// is erased and the chosen option is written next to the prompt.
///
/// Returns the same value as [`select_list`]. `settings` is passed through. The
/// terminal must be in raw mode (see [`raw::enable_raw_mode`]).
///
/// # Errors
///
/// Returns an error if reading from or writing to the terminal fails.
pub fn write_select_list(
    prompt: &str,
    options: &[&str],
    settings: Option<SelectSettings>,
) -> io::Result<Option<usize>> {
    text::write(prompt)?;
    cursor::save()?;
    raw::write(b"\r\n")?;

    let choice = select_list(options, settings)?;

    // Return to just after the prompt, clear the area below, and show the answer.
    cursor::restore()?;
    screen::clear_below()?;
    if let Some(&option) = choice.and_then(|index| options.get(index)) {
        text::write(option)?;
    }
    Ok(choice)
}
