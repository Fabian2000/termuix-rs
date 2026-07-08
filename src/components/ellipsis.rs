//! When single-line text/buttons show a trailing `…` instead of wrapping.

/// Whether (and when) an element's text is kept on one line with a trailing `…`
/// instead of wrapping. A static layout choice per element (see
/// [`Ui::ellipsis`](crate::components::Ui::ellipsis)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ellipsis {
    /// Never: the text wraps to the width as usual (default).
    #[default]
    None,
    /// Only when it overflows: keep one line and truncate with `…` if the text is
    /// wider than the element, otherwise show it in full (like CSS `text-overflow`).
    Dynamic,
    /// Always end with `…`, even when the text fits without truncation - but show
    /// nothing for empty text.
    Always,
    /// Like [`Always`](Ellipsis::Always), but also render `…` for empty text.
    EvenEmpty,
    /// Cap the text at `n` characters: show it in full if it is `n` chars or fewer,
    /// otherwise keep the first `n` and append `…`. A fixed character budget rather
    /// than the element's width (the drawn line is still clipped to the width).
    CharCount(u16),
    /// Wrap across up to `n` lines (like CSS `line-clamp`): if the text fits in `n`
    /// wrapped lines show it all, otherwise keep the first `n` and end the last one
    /// with `…`. Unlike the other modes, this is multi-line.
    Lines(u16),
    /// Like [`Lines`](Ellipsis::Lines), but the line budget is the element's OWN
    /// resolved height instead of a fixed count - the text fills however tall the box
    /// currently is and ends the last visible line with `…` if it overflows. For
    /// dynamically sized boxes (a `Fill`/percent height, `max_height`, a resizable
    /// pane) where a static line count would not fit. It does not shrink the box:
    /// give the box its height some other way (this only truncates to it).
    Fit,
}
