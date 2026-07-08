//! Whether a tab panel's tabs are a fixed set or user-editable.

/// How a [`tab_panel`](super::tab_panel) presents its tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabType {
    /// A fixed set of tabs: just the titles, no add or close controls.
    Static,
    /// User-editable tabs: each tab shows a close `x` and a trailing `+` adds one.
    Dynamic,
}
