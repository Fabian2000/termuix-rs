//! Element visibility (like C# / WPF `Visibility`).

/// Whether and how an element is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    /// Shown normally (default).
    #[default]
    Visible,
    /// Not drawn and not interactive, but still occupies its space in the layout.
    Hidden,
    /// Removed entirely: no drawing, no space, no interaction.
    Collapsed,
}
