//! How an image is scaled within its area (like CSS `object-fit`).

/// How an [`image`](super::image::image) is scaled to fill its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageFit {
    /// Scale to fit INSIDE the area, preserving aspect ratio (letterboxed). Default,
    /// and the right choice for logos/icons that must not be cropped.
    #[default]
    Contain,
    /// Scale to COVER the whole area, preserving aspect ratio; the overflow on the
    /// longer axis is cropped. The right choice for full-bleed backgrounds.
    Cover,
    /// Stretch to fill the area exactly, ignoring aspect ratio (distorts the image).
    Stretch,
    /// Scale the [`Contain`](ImageFit::Contain) fit by a percentage (50 = half,
    /// 200 = double), centered. Shrinks/grows the picture without changing its box.
    Scale(u16),
}
