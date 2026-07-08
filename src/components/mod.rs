//! Layer 4 (`components`): the full-screen TUI built on [`console`](crate::console).
//!
//! A frame holds a [`Buffer`] of [`Cell`]s, drawn to the alternate screen with
//! diff rendering (only changed cells are written, one write per frame). This is
//! the authoritative cell map, since the renderer owns every write.

mod align;
mod animation;
mod border;
mod buffer;
mod cell;
mod change_args;
mod checkbox;
mod clipboard;
mod click_args;
mod direction;
mod dropdown;
mod easing;
mod ellipsis;
mod engine;
mod event;
mod event_args;
mod event_control;
mod focus_args;
mod focusable;
mod highlight;
mod hover_args;
mod image;
mod image_cache;
mod image_fit;
mod image_source;
mod input;
mod justify;
mod key_args;
mod layout;
mod markdown;
mod mouse_down_args;
mod mouse_move_args;
mod mouse_up_args;
mod offset;
mod position;
mod progress;
mod radio;
mod render;
mod char_limit;
mod interval;
mod scroll_axis;
mod scroll_behavior;
mod shape_mask;
mod tab_args;
mod tab_id;
mod tab_source;
mod tab_type;
mod separator;
mod signal;
mod slider;
mod spinner;
mod spinner_style;
mod style;
mod table;
mod text_align;
mod tree;
mod tree_node;
mod tui_mode;
mod ui;
mod unit;
mod visibility;

pub use align::Align;
pub use animation::Animation;
pub use border::Border;
pub use buffer::Buffer;
pub use cell::Cell;
pub use change_args::ChangeArgs;
pub use checkbox::checkbox;
pub use click_args::ClickArgs;
pub use direction::Direction;
pub use easing::Easing;
pub use ellipsis::Ellipsis;
pub use engine::{
    after, animate, copy_selection, dispatch_key, dispatch_mouse, focus_next, focus_prev, interval,
    rerender, selection_text, set_clipboard, set_frame,
};
pub use interval::Interval;
pub use layout::Rect;
pub(crate) use engine::{
    click_hit, find_group, find_id, focus_hit, hit_bounds, hit_children, hit_data,
    hit_focusable, hit_groups, hit_id, hit_parent, hit_size, is_focused, is_hovered, scroll_element,
    scroll_into_view,
    scroll_max_of, scroll_of,
};
pub use event::Event;
pub use event_args::EventArgs;
pub use event_control::EventControl;
pub use focus_args::FocusArgs;
pub use focusable::Focusable;
pub use hover_args::HoverArgs;
pub use input::input;
pub use justify::Justify;
pub use key_args::KeyArgs;
pub use markdown::markdown;
pub use mouse_down_args::MouseDownArgs;
pub use mouse_move_args::MouseMoveArgs;
pub use mouse_up_args::MouseUpArgs;
pub use offset::Offset;
pub use position::Position;
pub use progress::{progress_bar, progress_bar_marquee};
pub use radio::radio;
pub use scroll_axis::ScrollAxis;
pub use scroll_behavior::ScrollBehavior;
pub use shape_mask::ShapeMask;
pub use separator::{separator, separator_vertical};
pub use signal::{Signal, signal};
pub use slider::slider;
pub use spinner::{spinner, spinner_speed};
pub use spinner_style::SpinnerStyle;
pub use style::Style;
pub use dropdown::dropdown;
pub use image::{image, image_bytes};
pub use image_fit::ImageFit;
pub use table::table;
pub use tab_args::TabArgs;
pub use tab_id::TabId;
pub use tab_source::{Tab, TabSource};
pub use tab_type::TabType;
pub use text_align::TextAlign;
pub use tree::tree;
pub use tree_node::{TreeNode, tree_node};
pub use tui_mode::{enable_tui_mode, exit};
pub use ui::{Ui, button, scroll_panel, stack_panel, tab_panel, text};
pub use unit::Unit;
pub use visibility::Visibility;
