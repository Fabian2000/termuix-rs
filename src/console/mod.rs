//! Layer 2 (`console`): a convenient console API built on [`raw`](crate::raw).
//!
//! Platform-free terminal output and input expressed as plain ANSI logic:
//! colors, text styles, cursor movement, screen clearing, and text I/O. Use
//! this when you want convenient terminal control without a full TUI.

mod attribute;
mod bell;
mod boolean;
mod color;
mod input_event;
mod key;
mod key_press;
mod keyboard;
mod mouse_action;
mod mouse_button;
mod mouse_input;
mod license;
mod line;
mod password_mask;
mod prompt;
mod select;
mod select_settings;
mod state;
mod text;
mod title;

pub mod cursor;
pub mod screen;

pub use attribute::{Attribute, is_attribute_set, set_attribute};
pub(crate) use attribute::append_attribute_sgr;
pub use bell::bell;
pub use boolean::{read_bool, write_read_bool};
pub use color::{Color, last_background, last_foreground, reset, set_background, set_foreground};
pub use input_event::InputEvent;
pub use key::Key;
pub use key_press::KeyPress;
pub use keyboard::Keyboard;
pub use mouse_action::MouseAction;
pub use mouse_button::MouseButton;
pub use mouse_input::MouseInput;
pub use license::{
    read_license, read_license_line, write_read_license, write_read_license_line,
};
pub use line::{read, read_line};
pub use password_mask::{
    PasswordMask, read_password, read_password_line, write_read_password,
    write_read_password_line,
};
pub use prompt::{write_read, write_read_line};
pub use select::{select_list, write_select_list};
pub use select_settings::SelectSettings;
pub use text::{write, write_line};
pub use title::set_title;

// The full-screen TUI layer lives in `components`; these are the entry points,
// re-exported so the transition from console to TUI reads as one library.
pub use crate::components::{
    Align, Animation, Border, Buffer, Cell, ChangeArgs, ClickArgs, Direction, Easing, Ellipsis,
    Event, EventArgs,
    FocusArgs, Focusable, HoverArgs, ImageFit, Justify, KeyArgs,
    MouseDownArgs, MouseMoveArgs, MouseUpArgs, Offset, Position, ScrollAxis, Signal, SpinnerStyle,
    ScrollBehavior, ShapeMask, Style, Tab, TabArgs, TabId, TabSource, TabType, TextAlign, TreeNode,
    Ui, Visibility,
    Interval,
    Unit, after, animate, button, checkbox, copy_selection, dispatch_key, dispatch_mouse, dropdown,
    enable_tui_mode, exit, focus_next, focus_prev, image, image_bytes, input, interval,
    markdown, progress_bar, progress_bar_marquee, radio, rerender, scroll_panel, separator,
    set_clipboard,
    separator_vertical, set_frame, signal, slider, spinner, spinner_speed, stack_panel, tab_panel,
    table, text,
    tree, tree_node,
};
// Element interaction: `console` exposes only the lookups (`find` / `find_group`,
// like `getElementById`); the returned `Element` carries the actions (`focus`,
// `click`, ...). This keeps `console` a small, familiar surface instead of a
// sprawl of by-id action functions.
pub use crate::components::selection_text as selection;
pub use crate::tui::{Element, find, find_group};

/// The terminal size as `(cols, rows)`, or `None` if it cannot be queried.
#[must_use]
pub fn size() -> Option<(u16, u16)> {
    crate::raw::size().ok().map(|size| (size.cols, size.rows))
}
