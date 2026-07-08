//! Corner masks that soften an element's hard rectangular silhouette.

/// How the four outer corners of an element's box are masked. The masked part of
/// each corner cell shows the background behind it (there is no real transparency
/// in a terminal, so the cut simply keeps whatever was drawn underneath), softening
/// the rectangle. A mask replaces a rounded border at those corners: a corner cell
/// is a single glyph, so it cannot be both a border corner and a mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeMask {
    /// A stepped corner with the outer quadrant cut away (`▟ ▙ ▜ ▛`).
    Step,
}

impl ShapeMask {
    /// The glyph for a corner: `index` is 0 top-left, 1 top-right, 2 bottom-left,
    /// 3 bottom-right.
    pub(crate) fn corner_glyph(self, index: usize) -> char {
        let glyphs = match self {
            ShapeMask::Step => ['▟', '▙', '▜', '▛'],
        };
        glyphs.get(index).copied().unwrap_or('▟')
    }
}
