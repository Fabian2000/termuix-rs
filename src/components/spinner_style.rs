//! Frame sets for the animated [`spinner`](super::spinner) widget.

/// The visual style of a spinner (its animation frames).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpinnerStyle {
    /// Braille dots rotating (default).
    #[default]
    Dots,
    /// A rotating line: `| / - \`.
    Line,
    /// Quarter-circle rotation.
    Circle,
    /// A dot bouncing left to right and back.
    Bounce,
}

impl SpinnerStyle {
    /// The animation frames for this style.
    pub(crate) fn frames(self) -> &'static [char] {
        match self {
            SpinnerStyle::Dots => &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'],
            SpinnerStyle::Line => &['|', '/', '-', '\\'],
            SpinnerStyle::Circle => &['◐', '◓', '◑', '◒'],
            SpinnerStyle::Bounce => &['⠈', '⠐', '⠠', '⠐'],
        }
    }
}
