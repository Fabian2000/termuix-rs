//! A reusable style: colors for the normal state and for focus.
//!
//! A `Style` is a plain value: define it once and attach it to many elements
//! with [`Ui::style`](super::Ui::style). It carries per-state colors (currently
//! normal and focus), so the same value styles an element dynamically as its
//! state changes.

use std::time::Duration;

use super::align::Align;
use super::border::Border;
use super::image_fit::ImageFit;
use super::justify::Justify;
use super::offset::Offset;
use super::shape_mask::ShapeMask;
use super::text_align::TextAlign;
use super::unit::Unit;
use super::visibility::Visibility;
use crate::console::{Attribute, Color};

/// Colors, text attributes, border, and spacing for an element, with optional
/// focus overrides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// Foreground color in the normal state.
    pub fg: Option<Color>,
    /// Background color in the normal state.
    pub bg: Option<Color>,
    /// When set, color changes ANIMATE over this duration instead of snapping (like
    /// CSS `transition`). Applies to every color field (`fg`, `bg`, `border_color`,
    /// `shadow_color`). The duration is taken from the style being switched to, so
    /// base->hover uses the hover style's transition and hover->base uses the base
    /// style's. Only elements with an [`id`](super::Ui::id) animate (the animation
    /// state is keyed by id).
    pub color_transition: Option<Duration>,
    /// Render the text bold.
    pub bold: bool,
    /// Underline the text.
    pub underline: bool,
    /// Draw a border on all sides. If set, it OVERRIDES the per-side fields.
    pub border: Option<Border>,
    /// Top border, used only when [`border`](Style::border) is `None`.
    pub border_top: Option<Border>,
    /// Right border, used only when [`border`](Style::border) is `None`.
    pub border_right: Option<Border>,
    /// Bottom border, used only when [`border`](Style::border) is `None`.
    pub border_bottom: Option<Border>,
    /// Left border, used only when [`border`](Style::border) is `None`.
    pub border_left: Option<Border>,
    /// Border color (falls back to the terminal default).
    pub border_color: Option<Color>,
    /// Round all four border corners (like CSS `border-radius` as a shorthand);
    /// `None` = not rounded. A per-corner field below overrides this for that
    /// corner. Only shows with a border set (e.g. [`Border::Rounded`]).
    pub radius: Option<bool>,
    /// Round the top-left corner (CSS `border-top-left-radius`); falls back to
    /// [`radius`](Style::radius).
    pub radius_top_left: Option<bool>,
    /// Round the top-right corner (CSS `border-top-right-radius`).
    pub radius_top_right: Option<bool>,
    /// Round the bottom-right corner (CSS `border-bottom-right-radius`).
    pub radius_bottom_right: Option<bool>,
    /// Round the bottom-left corner (CSS `border-bottom-left-radius`).
    pub radius_bottom_left: Option<bool>,
    /// If set, the element's four outer corners are masked into this shape (a
    /// bevel or step), softening the hard rectangle. A mask replaces a rounded
    /// border corner (a corner cell is one glyph).
    pub shape: Option<ShapeMask>,
    /// Draw a translucent drop shadow one cell to the bottom-right by dimming the
    /// cells there at this opacity (`None` = no shadow; no reserved layout space,
    /// so it overflows the element).
    pub shadow: Option<u8>,
    /// Color the drop shadow blends toward (`None` = black). Set it for a colored
    /// glow, e.g. an accent glow on focus.
    pub shadow_color: Option<Color>,
    /// Inner spacing between the border and content, in cells (all sides). A
    /// per-side value below overrides this for that side.
    pub padding: u16,
    /// Top padding override (falls back to [`padding`](Style::padding)).
    pub padding_top: Option<u16>,
    /// Right padding override (falls back to [`padding`](Style::padding)).
    pub padding_right: Option<u16>,
    /// Bottom padding override (falls back to [`padding`](Style::padding)).
    pub padding_bottom: Option<u16>,
    /// Left padding override (falls back to [`padding`](Style::padding)).
    pub padding_left: Option<u16>,
    /// Whether the element is visible, hidden (keeps space), or collapsed (no
    /// space). Default [`Visibility::Visible`].
    pub visibility: Visibility,
    /// Requested width; `None` = auto (containers fill, leaves hug, flex children
    /// hug the main axis).
    pub width: Option<Unit>,
    /// Requested height; `None` = auto.
    pub height: Option<Unit>,
    /// Minimum width; the resolved width is never smaller (`None` = no minimum).
    pub min_width: Option<Unit>,
    /// Maximum width; the resolved width is never larger (`None` = no maximum).
    pub max_width: Option<Unit>,
    /// Minimum height; the resolved height is never smaller (`None` = no minimum).
    pub min_height: Option<Unit>,
    /// Maximum height; the resolved height is never larger (`None` = no maximum).
    pub max_height: Option<Unit>,
    /// Horizontal alignment of (wrapped) text within the content width. `None`
    /// inherits the element's default (buttons center their label, plain text
    /// aligns left); `Some(_)` overrides it.
    pub text_align: Option<TextAlign>,
    /// For a container (stack), how its children are distributed along the main
    /// axis when there is spare room, like CSS `justify-content`. Default
    /// [`Justify::Start`].
    pub justify: Justify,
    /// For a container (stack), how its children are placed on the cross axis,
    /// like CSS `align-items`. Default [`Align::Start`].
    pub align: Align,
    /// Translucent backdrop opacity (`0` = invisible, `255` = opaque). When set,
    /// the element does not fill its background opaquely; instead it BLENDS its
    /// [`bg`](Style::bg) over whatever is already drawn underneath (text, borders,
    /// backgrounds) at this opacity, faking transparency. See
    /// [`Ui::backdrop`](crate::components::Ui::backdrop).
    pub backdrop: Option<u8>,
    /// Lift the element onto its own layer, out of normal flow, painted above all
    /// in-flow content and hit-tested first; higher wins among overlapping layers.
    /// `0` (default) means NO layer: the element stays in flow. A layered element
    /// with no [`position`](Style::position) is placed at the parent's content
    /// corner and moved with [`margin`](Style::margin) ("absolute"); with a
    /// `position` it is placed at that offset ("fixed"). An element never leaves the
    /// flow without a layer, so `position` alone (with `z_index == 0`) does nothing.
    pub z_index: u16,
    /// If set (and the element has a layer via [`z_index`](Style::z_index)), the
    /// `(x, y)` offset from the parent's content top-left where the element is
    /// placed. Ignored when `z_index == 0` (the element stays in flow).
    pub position: Option<(Offset, Offset)>,
    /// How an [`image`](super::image) is scaled within its area, like CSS
    /// `object-fit` (only affects image elements). Default
    /// [`Contain`](ImageFit::Contain).
    pub image_fit: ImageFit,
    /// Outer spacing around the element, in cells (all sides). A per-side value
    /// below overrides this for that side. May be NEGATIVE to pull the element
    /// toward / over its neighbor (in flow) or up/left of its corner (when layered).
    pub margin: i16,
    /// Top margin override (falls back to [`margin`](Style::margin)).
    pub margin_top: Option<i16>,
    /// Right margin override (falls back to [`margin`](Style::margin)).
    pub margin_right: Option<i16>,
    /// Bottom margin override (falls back to [`margin`](Style::margin)).
    pub margin_bottom: Option<i16>,
    /// Left margin override (falls back to [`margin`](Style::margin)).
    pub margin_left: Option<i16>,
}

impl Style {
    /// Default drop-shadow strength (how far the dimmed cells move toward black).
    pub(crate) const SHADOW_OPACITY: u8 = 128;

    /// Resolve foreground, background, and attribute mask for the given focus and
    /// enabled state, using the terminal default where no color is set. Disabled
    /// wins over focused (a disabled element does not take focus anyway).
    pub(crate) fn resolve(&self) -> (Color, Color, u8) {
        let mut attributes = 0;
        if self.bold {
            attributes |= Attribute::Bold.bit();
        }
        if self.underline {
            attributes |= Attribute::Underline.bit();
        }
        (self.fg.unwrap_or(Color::Default), self.bg.unwrap_or(Color::Default), attributes)
    }

    /// Overlay `over` onto `self`: every field of `over` that differs from the
    /// default replaces `self`'s. Used to apply a hover / focus / disabled state
    /// [`Style`] on top of the base style, so a state only overrides what it sets.
    pub(crate) fn overlay(&mut self, over: &Style) {
        macro_rules! opt {
            ($($field:ident),* $(,)?) => {
                $( if over.$field.is_some() { self.$field = over.$field; } )*
            };
        }
        opt!(
            fg, bg, color_transition,
            border, border_top, border_right, border_bottom, border_left, border_color,
            padding_top, padding_right, padding_bottom, padding_left,
            width, height, min_width, max_width, min_height, max_height,
            text_align, position, margin_top, margin_right, margin_bottom, margin_left,
            backdrop, shape, shadow, shadow_color,
            radius, radius_top_left, radius_top_right, radius_bottom_right, radius_bottom_left,
        );
        if over.bold {
            self.bold = true;
        }
        if over.underline {
            self.underline = true;
        }
        if over.padding != 0 {
            self.padding = over.padding;
        }
        if over.margin != 0 {
            self.margin = over.margin;
        }
        if over.z_index != 0 {
            self.z_index = over.z_index;
        }
        if over.image_fit != ImageFit::default() {
            self.image_fit = over.image_fit;
        }
        if over.justify != Justify::default() {
            self.justify = over.justify;
        }
        if over.align != Align::default() {
            self.align = over.align;
        }
        if over.visibility != Visibility::default() {
            self.visibility = over.visibility;
        }
    }

    /// The effective border per side as `[top, right, bottom, left]`: the global
    /// [`border`](Style::border) if set, else the per-side fields.
    pub(crate) fn side_borders(&self) -> [Option<Border>; 4] {
        if self.border.is_some() {
            [self.border; 4]
        } else {
            [self.border_top, self.border_right, self.border_bottom, self.border_left]
        }
    }

    /// The effective corner rounding as `[top_left, top_right, bottom_left,
    /// bottom_right]`: each per-corner override, else the all-corners
    /// [`radius`](Style::radius).
    pub(crate) fn corner_radius(&self) -> [bool; 4] {
        [
            self.radius_top_left.or(self.radius).unwrap_or(false),
            self.radius_top_right.or(self.radius).unwrap_or(false),
            self.radius_bottom_left.or(self.radius).unwrap_or(false),
            self.radius_bottom_right.or(self.radius).unwrap_or(false),
        ]
    }

    /// Padding per side as `[top, right, bottom, left]` (per-side value overrides
    /// the all-sides [`padding`](Style::padding)).
    pub(crate) fn padding_edges(&self) -> [u16; 4] {
        [
            self.padding_top.unwrap_or(self.padding),
            self.padding_right.unwrap_or(self.padding),
            self.padding_bottom.unwrap_or(self.padding),
            self.padding_left.unwrap_or(self.padding),
        ]
    }

    /// Margin per side as `[top, right, bottom, left]` (per-side value overrides
    /// the all-sides [`margin`](Style::margin)).
    pub(crate) fn margin_edges(&self) -> [i16; 4] {
        [
            self.margin_top.unwrap_or(self.margin),
            self.margin_right.unwrap_or(self.margin),
            self.margin_bottom.unwrap_or(self.margin),
            self.margin_left.unwrap_or(self.margin),
        ]
    }

    /// The total box-model inset each side adds as `[top, right, bottom, left]`:
    /// margin + border (1 where present) + padding, all per side. Signed, since a
    /// negative margin can make the inset negative (content spills past the box).
    pub(crate) fn edge_insets(&self) -> [i16; 4] {
        let [border_top, border_right, border_bottom, border_left] = self.side_borders();
        let [margin_top, margin_right, margin_bottom, margin_left] = self.margin_edges();
        let [pad_top, pad_right, pad_bottom, pad_left] = self.padding_edges();
        let combine = |border: Option<Border>, margin: i16, padding: u16| {
            margin
                .saturating_add(i16::from(border.is_some()))
                .saturating_add(i16::try_from(padding).unwrap_or(i16::MAX))
        };
        [
            combine(border_top, margin_top, pad_top),
            combine(border_right, margin_right, pad_right),
            combine(border_bottom, margin_bottom, pad_bottom),
            combine(border_left, margin_left, pad_left),
        ]
    }
}
