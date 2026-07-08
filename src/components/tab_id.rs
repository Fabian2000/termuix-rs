//! A stable identifier for a tab in a [`TabSource`](super::TabSource).

/// A stable, opaque handle to one tab. It stays valid as the tab is reordered, so
/// the active tab and per-tab operations survive a drag or a neighbour closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub(crate) u64);
