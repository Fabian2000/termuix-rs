//! A size unit for an element's width or height in the relative flow layout.

/// How wide or tall an element should be.
///
/// The default is [`Unit::Fill`]. In a stack, `Fill` children split the space
/// left over after the `Ch`/`Percent`/`MatchContent` children; several equal
/// `Fill`s share it evenly, and an odd leftover cell is absorbed cleanly (the
/// first `Fill` takes the extra).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    /// A fixed number of character cells.
    Ch(u16),
    /// A percentage `0..=100` of the parent's inner size.
    Percent(u16),
    /// Take an equal share of the leftover space.
    #[default]
    Fill,
    /// Size to fit the content.
    MatchContent,
}
