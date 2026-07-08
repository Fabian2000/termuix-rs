//! Interaction layer: find rendered elements by id or group and act on them.
//!
//! Where [`console`](crate::console) renders, `tui` is the logic side: look up
//! an element by its [`id`](crate::components::Ui::id) or
//! [`group_id`](crate::components::Ui::group_id), then drive it (click, focus,
//! query its position). Rendering and logic stay separate.

use crate::components::{self, Focusable, Rect, ScrollBehavior};

/// A handle to a rendered element, for interaction.
///
/// Obtained from [`find`] or [`find_group`]. It refers to the element as of
/// the last render.
pub struct Element {
    index: usize,
}

impl Element {
    /// Simulate a click: fire the element's [`Event::Click`](crate::components::Event)
    /// handler, if it has one. The re-render happens on the render thread.
    pub fn click(&self) {
        components::click_hit(self.index);
    }

    /// Give this element keyboard focus. The re-render happens on the render
    /// thread.
    pub fn focus(&self) {
        components::focus_hit(self.index);
    }

    /// Scroll this element (a scroll panel) to offset `(x, y)`, clamped to its
    /// scroll bounds, jumping ([`ScrollBehavior::Instant`]) or easing
    /// ([`ScrollBehavior::Smooth`]). Returns `None` if the element no longer exists
    /// or is not a scroll panel. The re-render happens on the render thread.
    #[must_use]
    pub fn scroll_to(&self, x: u16, y: u16, behavior: ScrollBehavior) -> Option<()> {
        components::scroll_element(self.index, x, y, behavior)
    }

    /// The element's screen bounds as of the last render.
    #[must_use]
    pub fn bounds(&self) -> Option<Rect> {
        components::hit_bounds(self.index)
    }

    /// The element's content size `(width, height)` (its interactive area, box
    /// insets removed), as of the last render.
    #[must_use]
    pub fn size(&self) -> Option<(u16, u16)> {
        components::hit_size(self.index)
    }

    /// The element's `id`, if it has one.
    #[must_use]
    pub fn id(&self) -> Option<String> {
        components::hit_id(self.index)
    }

    /// The element's groups (shared ids).
    #[must_use]
    pub fn groups(&self) -> Vec<String> {
        components::hit_groups(self.index)
    }

    /// How this element participates in keyboard focus: [`Focusable::No`] (not
    /// focusable), [`Focusable::Tab`] (focusable and in the Tab order), or
    /// [`Focusable::NoTab`] (focusable by click / [`focus`](Element::focus) but
    /// skipped by Tab). The inverse of [`focusable`](crate::components::Ui::focusable).
    #[must_use]
    pub fn focusable(&self) -> Focusable {
        components::hit_focusable(self.index)
    }

    /// Whether this element currently holds keyboard focus.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        components::is_focused(self.index)
    }

    /// Whether the mouse is currently over this element.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        components::is_hovered(self.index)
    }

    /// Whether the element is actually visible on screen: it has a non-empty
    /// rendered rect (an element scrolled out of its scroll panel is clipped to
    /// nothing).
    #[must_use]
    pub fn is_in_viewport(&self) -> bool {
        self.bounds().is_some_and(|rect| rect.width > 0 && rect.height > 0)
    }

    /// The scroll panel's current offset `(x, y)`, or `None` if this element is not
    /// a scroll panel.
    #[must_use]
    pub fn scroll_offset(&self) -> Option<(u16, u16)> {
        components::scroll_of(self.index)
    }

    /// The scroll panel's maximum offset `(x, y)` - how far it can scroll. The panel
    /// is at the end of an axis when [`scroll_offset`](Self::scroll_offset) equals
    /// this (e.g. scrolled to the bottom when `scroll_offset().1 == scroll_max().1`).
    /// `None` if this element is not a scroll panel.
    #[must_use]
    pub fn scroll_max(&self) -> Option<(u16, u16)> {
        components::scroll_max_of(self.index)
    }

    /// Scroll this element (a scroll panel) by `(dx, dy)` from its current offset,
    /// clamped to its bounds. Returns `None` if it is not a scroll panel.
    #[must_use]
    pub fn scroll_by(&self, dx: i32, dy: i32, behavior: ScrollBehavior) -> Option<()> {
        let (x, y) = self.scroll_offset()?;
        let shift = |value: u16, delta: i32| {
            let moved = i32::from(value).saturating_add(delta).clamp(0, i32::from(u16::MAX));
            u16::try_from(moved).unwrap_or(0)
        };
        self.scroll_to(shift(x, dx), shift(y, dy), behavior)
    }

    /// Scroll this element's enclosing scroll panel so the element is in view.
    pub fn scroll_into_view(&self) {
        components::scroll_into_view(self.index);
    }

    /// This element's parent, if any (`None` at the root).
    #[must_use]
    pub fn parent(&self) -> Option<Element> {
        components::hit_parent(self.index).map(|index| Element { index })
    }

    /// This element's direct children, in tree order.
    #[must_use]
    pub fn children(&self) -> Vec<Element> {
        components::hit_children(self.index).into_iter().map(|index| Element { index }).collect()
    }

    /// The element's opaque [`data`](crate::components::Ui::data) metadata, if any.
    /// Combine with [`find_group`] to read the data of every element in a group.
    #[must_use]
    pub fn data(&self) -> Option<String> {
        components::hit_data(self.index)
    }
}

/// Find the element tagged with `id` (ids are unique).
#[must_use]
pub fn find(id: &str) -> Option<Element> {
    components::find_id(id).map(|index| Element { index })
}

/// Find every element in `group`, in tree order.
#[must_use]
pub fn find_group(group: &str) -> Vec<Element> {
    components::find_group(group).into_iter().map(|index| Element { index }).collect()
}
