//! The data delivered to an element's event handler.

use super::change_args::ChangeArgs;
use super::click_args::ClickArgs;
use super::focus_args::FocusArgs;
use super::hover_args::HoverArgs;
use super::key_args::KeyArgs;
use super::mouse_down_args::MouseDownArgs;
use super::mouse_move_args::MouseMoveArgs;
use super::mouse_up_args::MouseUpArgs;
use super::tab_args::TabArgs;

/// The data an element's handler receives, one variant per [`Event`](super::Event).
///
/// Each variant carries its own args struct with everything that event has,
/// including which element fired it (`id` / `groups`). Match on it in the handler:
///
/// ```ignore
/// button("menu").on(Event::Click, |args| {
///     if let EventArgs::Click(click) = args {
///         if click.button == MouseButton::Right {
///             open_context_menu(click.position.x, click.position.y);
///         }
///     }
/// })
/// ```
#[derive(Debug, Clone)]
pub enum EventArgs {
    /// A mouse click or Enter/Space activation.
    Click(ClickArgs),
    /// A mouse button pressed down (start of a drag).
    MouseDown(MouseDownArgs),
    /// A mouse button released (drop target).
    MouseUp(MouseUpArgs),
    /// The mouse moved while over the element.
    MouseMove(MouseMoveArgs),
    /// The mouse moved onto the element.
    Hover(HoverArgs),
    /// The element received keyboard focus.
    Focus(FocusArgs),
    /// A key pressed while the element is focused.
    Key(KeyArgs),
    /// A controlled widget's value changed through user interaction.
    Change(ChangeArgs),
    /// A tab event ([`TabSelect`](super::Event::TabSelect) / `TabClose` / `TabAdd` /
    /// `TabReorder`) from a [`tab_panel`](super::tab_panel).
    Tab(TabArgs),
}
