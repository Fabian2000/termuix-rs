//! The kinds of input an element can subscribe to with
//! [`on`](super::Ui::on). The data delivered to the handler is
//! [`EventArgs`](super::EventArgs).

/// What an element listens for. Pair it with a handler via
/// [`on`](super::Ui::on); the handler receives an [`EventArgs`](super::EventArgs)
/// carrying the details (which element, mouse position, mouse button, key).
///
/// There is no separate right-click event: a [`Click`](Event::Click) carries the
/// [`button`](super::ClickArgs::button) that was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    /// A full click (press and release on the element) or Enter/Space activation
    /// while focused.
    Click,
    /// A mouse button pressed down on the element (start of a drag).
    MouseDown,
    /// A mouse button released over the element (drop target).
    MouseUp,
    /// The mouse moved while over the element.
    MouseMove,
    /// The mouse moved onto the element (enter).
    Hover,
    /// The element received keyboard focus.
    Focus,
    /// A key pressed while the element is focused.
    Key,
    /// A controlled widget's value changed through user interaction: text typed or
    /// deleted in an [`input`](super::input), a [`checkbox`](super::checkbox) or
    /// [`radio`](super::radio) toggled, a [`slider`](super::slider) moved, or a
    /// [`dropdown`](super::dropdown) option picked. The new value is in
    /// [`ChangeArgs::value`](super::ChangeArgs). Does not fire for programmatic
    /// changes to the bound signal (only user interaction).
    Change,
    /// A tab in a [`tab_panel`](super::tab_panel) was selected (its index is in
    /// [`TabArgs::index`](super::TabArgs)).
    TabSelect,
    /// A tab's close control was clicked (index in [`TabArgs::index`](super::TabArgs)).
    TabClose,
    /// The `+` add control of a dynamic tab panel was clicked.
    TabAdd,
    /// A tab was dragged to a new position (from [`index`](super::TabArgs::index) to
    /// [`to`](super::TabArgs::to)).
    TabReorder,
}
