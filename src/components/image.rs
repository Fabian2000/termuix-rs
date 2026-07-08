//! An image widget that renders with half-block cells.

use super::image_source::ImageSource;
use super::ui::{Kind, Ui};

/// An image loaded from a file `path`, rendered with half-block cells (each terminal
/// cell shows two vertical pixels: the top pixel as the foreground, the bottom as
/// the background). Fills its area; the [`Style`](super::Style) field
/// [`image_fit`](super::Style::image_fit) controls how it is scaled
/// ([`Contain`](super::ImageFit::Contain) by default), e.g.
/// `.inline_style(|s| s.image_fit = ImageFit::Cover)`.
///
/// Reads from disk at render time, so it is the right choice for image viewers or
/// any picture chosen at runtime. To embed an asset in the binary instead, use
/// [`image_bytes`].
///
/// By default it is a static picture. Enable interaction with
/// [`enable_zoom`](Ui::enable_zoom) (wheel zooms) and
/// [`enable_mouse`](Ui::enable_mouse) (drag pans); both need the element to have an
/// [`id`](Ui::id) so the zoom/pan state persists.
///
/// Supported formats: PNG, JPEG, GIF, BMP, WebP.
#[must_use]
pub fn image(path: impl Into<String>) -> Ui {
    Ui::new(Kind::Image {
        source: ImageSource::Path(path.into()),
        enable_zoom: false,
        enable_mouse: false,
    })
}

/// An image decoded from `'static` bytes already in memory, typically
/// `include_bytes!("logo.png")` - the asset is compiled into the binary, so nothing
/// needs to ship alongside it (and there is no runtime file path to get wrong on
/// another machine). Otherwise identical to [`image`](fn@image) (same fit / zoom / pan).
///
/// ```ignore
/// image_bytes(include_bytes!("../assets/logo.png"))
/// ```
#[must_use]
pub fn image_bytes(bytes: &'static [u8]) -> Ui {
    Ui::new(Kind::Image {
        source: ImageSource::Bytes(bytes),
        enable_zoom: false,
        enable_mouse: false,
    })
}

impl Ui {
    /// Enable wheel-zoom on an [`image`](fn@image). Needs an [`id`](Ui::id) (the zoom level is
    /// engine-managed, keyed by id). No-op on non-image elements.
    #[must_use]
    pub fn enable_zoom(mut self, enable: bool) -> Ui {
        if let Kind::Image { enable_zoom, .. } = &mut self.kind {
            *enable_zoom = enable;
        }
        if enable {
            self.focus = super::focusable::Focusable::Tab;
        }
        self
    }

    /// Enable drag-to-pan on an [`image`](fn@image). Needs an [`id`](Ui::id) (the pan offset
    /// is engine-managed, keyed by id). No-op on non-image elements.
    #[must_use]
    pub fn enable_mouse(mut self, enable: bool) -> Ui {
        if let Kind::Image { enable_mouse, .. } = &mut self.kind {
            *enable_mouse = enable;
        }
        self
    }
}
