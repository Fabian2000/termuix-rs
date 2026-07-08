//! How an element participates in keyboard focus.

/// Whether and how an element takes keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focusable {
    /// Not focusable.
    #[default]
    No,
    /// Focusable and part of the Tab order.
    Tab,
    /// Focusable (via a click or [`Element::focus`](crate::console::Element::focus)) but skipped by Tab.
    NoTab,
}

impl Focusable {
    /// Whether the element can take focus at all (by any means).
    #[must_use]
    pub(crate) fn is_focusable(self) -> bool {
        !matches!(self, Focusable::No)
    }

    /// Whether Tab / Shift+Tab stops on the element.
    #[must_use]
    pub(crate) fn is_tab_stop(self) -> bool {
        matches!(self, Focusable::Tab)
    }
}
