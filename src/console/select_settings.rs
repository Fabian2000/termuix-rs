//! Optional configuration for a selection list.

/// Settings that refine how a selection list behaves.
///
/// Pass `None` to [`select_list`](super::select_list) for the defaults, or
/// `Some(SelectSettings { .. })` to customize. Use struct update syntax to
/// change only some fields:
///
/// ```
/// use termuix::console::SelectSettings;
///
/// let settings = SelectSettings {
///     show_search: true,
///     ..SelectSettings::default()
/// };
/// # let _ = settings;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectSettings {
    /// Whether pressing Esc cancels the selection (returning `None`).
    pub allow_cancel: bool,
    /// Whether typing filters the list with a case-insensitive substring search.
    pub show_search: bool,
}

impl Default for SelectSettings {
    fn default() -> Self {
        Self { allow_cancel: true, show_search: false }
    }
}
