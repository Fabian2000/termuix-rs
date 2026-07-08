//! Border styles for boxed elements.

/// The line style of a border drawn around an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Border {
    /// Single line: `┌─┐`.
    Single,
    /// Double line: `╔═╗`.
    Double,
    /// Single line with rounded corners: `╭─╮`.
    Rounded,
}

impl Border {
    /// The horizontal line character for this border.
    pub(crate) fn horizontal(self) -> char {
        match self {
            Border::Single | Border::Rounded => '─',
            Border::Double => '═',
        }
    }

    /// The vertical line character for this border.
    pub(crate) fn vertical(self) -> char {
        match self {
            Border::Single | Border::Rounded => '│',
            Border::Double => '║',
        }
    }
}
