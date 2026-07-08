//! Turning a [`Ui`] tree into positioned cells in a [`Buffer`].
//!
//! Each element applies its style's box model (margin, border, padding,
//! background) and text attributes, lays out its [`Kind`] content, and records
//! interactive elements (id, bounds, handlers) for hit-testing and focus.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::border::Border;
use super::buffer::Buffer;
use super::cell::Cell;
use super::direction::Direction;
use super::ellipsis::Ellipsis;
use super::event::Event;
use super::image_fit::ImageFit;
use super::image_source::ImageSource;
use super::align::Align;
use super::justify::Justify;
use super::scroll_axis::ScrollAxis;
use super::shape_mask::ShapeMask;
use super::style::Style;
use super::tab_type::TabType;
use super::text_align::TextAlign;
use super::ui::{Handler, Kind, Ui};
use super::unit::Unit;
use super::visibility::Visibility;
use crate::console::Color;

/// The screen rectangle a node occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// An element collected during layout, for dispatch, focus, and `tui` lookups.
pub struct Hit {
    pub id: Option<String>,
    pub groups: Vec<String>,
    /// The element's opaque [`data`](crate::components::Ui::data) metadata.
    pub data: Option<String>,
    /// Tooltip text ([`title`](crate::components::Ui::title)), shown on a rested hover.
    pub title: Option<String>,
    pub bounds: Rect,
    /// Offset `(left, top)` from `bounds` to the content area (margin + border +
    /// padding), so mouse events can report a content-relative position.
    pub content_inset: (u16, u16),
    /// The content area size `(width, height)` (bounds minus all box insets), so
    /// mouse handlers know the interactive area (e.g. to map a click to a
    /// wrapped-text position).
    pub content_size: (u16, u16),
    pub handlers: Vec<(Event, Handler)>,
    /// Widget-intrinsic default actions (run unless a handler prevents default).
    pub default_handlers: Vec<(Event, Handler)>,
    /// Position in the focusable order, if this element can take focus.
    pub focus_index: Option<usize>,
    /// Whether Tab / Shift+Tab stops here (false for `.no_tab()` elements, which
    /// are still focusable by click / `focus(id)`).
    pub tab_stop: bool,
    /// Whether this hit is a translucent backdrop (`.backdrop(..)`). A backdrop
    /// lies OVER the content in its area, so it blocks focus (and clicks/hover/
    /// selection) to anything painted beneath it, not just visually dims it.
    pub backdrop: bool,
    /// Whether this element requested [`autofocus`](crate::components::Ui::autofocus):
    /// the engine focuses it once when it first appears.
    pub autofocus: bool,
    /// The nearest ancestor hit, for event bubbling (`None` at the root).
    pub parent: Option<usize>,
    /// For a scroll panel: `(max_x, max_y)` scroll bounds and its id key.
    pub scroll: Option<ScrollTarget>,
    /// If this element's text may be selected, its content rect (text area only,
    /// excluding margin/border/padding); `None` if not selectable.
    pub selectable: Option<Rect>,
    /// If this element lives inside a scroll panel, the panel's id and this
    /// element's rect in the panel's CONTENT space (before viewport clipping), so
    /// focus changes can scroll it into view. Set for the nearest enclosing panel.
    pub in_scroll: Option<(String, Rect)>,
    /// For an interactive image: its id and whether wheel-zoom / drag-pan are on.
    pub image: Option<ImageHit>,
    /// For a clickable region of a tab strip (a tab, its close `✕`, or the `+`):
    /// which region and which tab, so the engine fires the matching tab event.
    pub tab: Option<TabHit>,
}

/// Which clickable part of a tab strip a hit covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRegion {
    /// The tab body (selects the tab).
    Tab,
    /// The tab's close `✕` control.
    Close,
    /// The `+` add control.
    Add,
}

/// A tab-strip hit region: which part, which tab, and whether it can be dragged
/// to reorder (dynamic tabs only).
#[derive(Debug, Clone, Copy)]
pub struct TabHit {
    /// Which clickable part of the strip.
    pub region: TabRegion,
    /// The tab index (0 for [`TabRegion::Add`]).
    pub index: usize,
    /// Whether dragging this tab reorders it.
    pub draggable: bool,
}

/// Interaction flags for an image hit (wheel zoom, drag pan), plus its id key.
pub struct ImageHit {
    /// The image element's id (key into the engine's image-view store).
    pub id: String,
    /// Whether the wheel zooms this image.
    pub zoom: bool,
    /// Whether dragging pans this image.
    pub mouse: bool,
}

/// Scroll bounds for a scroll-panel hit, used to clamp wheel scrolling and to
/// map scrollbar drags back to an offset.
pub struct ScrollTarget {
    /// Key (the panel's id) into the engine's scroll-offset store.
    pub id: String,
    /// Maximum horizontal / vertical offsets.
    pub max: (u16, u16),
    /// Viewport size `(width, height)` (content area minus any scrollbars).
    pub view: (u16, u16),
    /// Full child size `(width, height)`.
    pub content: (u16, u16),
    /// Whether a `(horizontal, vertical)` scrollbar is present.
    pub bars: (bool, bool),
    /// Whether arrow / Page / Home / End keys scroll this target when it is focused.
    /// A scroll panel says yes; a multiline input says no (those keys move its caret).
    pub keys: bool,
}

/// Mutable state threaded through the layout pass.
pub struct Layout {
    /// Interactive elements found, in tree order (later entries are on top).
    pub hits: Vec<Hit>,
    /// Index (into the focusable subset) of the element that has focus.
    pub focused_index: Option<usize>,
    /// Whether the focus should be shown visually (keyboard focus only).
    pub focus_visible: bool,
    /// Running count of focusable elements seen so far.
    pub next_focusable: usize,
    /// Hit-list index of the element the mouse is hovering (from the last frame's
    /// hits; stable while the tree is unchanged), used to apply hover styling.
    pub hovered_index: Option<usize>,
    /// Out-of-flow (positioned) elements deferred to the top layer, painted after
    /// the whole tree (globally z-sorted) so overlays sit above ALL normal flow,
    /// not just their own parent's siblings.
    pub deferred: Vec<Deferred>,
    /// The full screen rect (`0, 0, cols, rows`). A layered element with an explicit
    /// `position` ("fixed") resolves against this, not its parent's area.
    pub screen: Rect,
}

/// A positioned element deferred to the top layer, with its resolved absolute
/// area and the context needed to render it there.
pub struct Deferred {
    ui: Ui,
    area: Rect,
    parent: Option<usize>,
    enabled: bool,
    z: u16,
}

/// Whether an element can take keyboard focus (form controls like `button`, or
/// any element opted in with `.focusable()`).
fn is_focusable(ui: &Ui) -> bool {
    // A disabled element never takes focus.
    ui.focus.is_focusable() && ui.enabled
}

/// Resolve colors and attributes for an optional style, focus, and enabled state.
/// A focused element with NO explicit focus colors gets a default reverse-video
/// indicator, so keyboard focus is always visible even on unstyled controls.
fn colors(style: Option<&Style>, reverse: bool) -> (Color, Color, u8) {
    let (fg, bg, mut attrs) =
        style.map_or((Color::Default, Color::Default, 0), Style::resolve);
    if reverse {
        attrs |= crate::console::Attribute::Reverse.bit();
    }
    (fg, bg, attrs)
}

/// Whether the element defines any focus-state styling (a color shorthand or a
/// full [`Ui::focus_style`]); if not, a focused element gets the reverse-video
/// default so keyboard focus stays visible on unstyled controls.
fn focus_styled(ui: &Ui) -> bool {
    ui.focus_style.is_some()
}

/// The element's effective style for its current interaction state: the base
/// style with the active state's overlay [`Style`] applied on top. Hover / focus /
/// disabled styling lives ENTIRELY in the separate overlay styles
/// ([`Ui::hover_style`] / [`Ui::focus_style`] / [`Ui::disabled_style`]) - a full
/// `Style` each, not a handful of base fields. Precedence: base < hover < focus;
/// `disabled` replaces.
fn effective_style(ui: &Ui, focused: bool, hovered: bool, enabled: bool) -> Option<Style> {
    let overlay_active = (enabled && hovered && ui.hover_style.is_some())
        || (enabled && focused && ui.focus_style.is_some())
        || (!enabled && ui.disabled_style.is_some());
    if ui.style.is_none() && !overlay_active {
        return None;
    }
    let mut eff = ui.style.unwrap_or_default();
    if enabled {
        if hovered && let Some(over) = &ui.hover_style {
            eff.overlay(over);
        }
        if focused && let Some(over) = &ui.focus_style {
            eff.overlay(over);
        }
    } else if let Some(over) = &ui.disabled_style {
        eff.overlay(over);
    }
    Some(eff)
}

/// Display width of a single character in cells (0 for control chars).
fn char_width(ch: char) -> u16 {
    u16::try_from(UnicodeWidthChar::width(ch).unwrap_or(0)).unwrap_or(0)
}

/// Word-wrap `text` to `width` cells: break on spaces, and hard-split any single
/// word wider than `width`. Always returns at least one (possibly empty) line.
/// Wrap `text` to `width`, honoring embedded newlines as hard line breaks: each
/// `\n`-separated segment is width-wrapped on its own (an empty segment is a blank
/// line).
fn wrap_text(text: &str, width: u16) -> Vec<String> {
    if !text.contains('\n') {
        return wrap_line(text, width);
    }
    text.split('\n').flat_map(|line| wrap_line(line, width)).collect()
}

/// Wrap one newline-free line to `width` (word wrap, hard-splitting an over-long
/// word).
fn wrap_line(text: &str, width: u16) -> Vec<String> {
    // A line that already fits is left EXACTLY as-is, preserving any intentional
    // leading/embedded spacing (indentation, alignment); only overflow reflows.
    if text_width(text) <= width {
        return vec![text.to_string()];
    }
    let limit = usize::from(width.max(1));
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut line_w = 0usize;
    // Hard-split a single word that is wider than the whole line.
    let hard_split = |lines: &mut Vec<String>, line: &mut String, line_w: &mut usize, word: &str| {
        for ch in word.chars() {
            let cw = usize::from(char_width(ch));
            if *line_w + cw > limit && *line_w > 0 {
                lines.push(std::mem::take(line));
                *line_w = 0;
            }
            line.push(ch);
            *line_w += cw;
        }
    };
    for word in text.split(' ') {
        let ww = usize::from(text_width(word));
        if line_w > 0 && line_w + 1 + ww <= limit {
            // The word (with its leading space) fits on the current line.
            line.push(' ');
            line.push_str(word);
            line_w += 1 + ww;
        } else {
            // Move the whole word to a fresh line; only split it if it alone is
            // wider than the line.
            if line_w > 0 {
                lines.push(std::mem::take(&mut line));
                line_w = 0;
            }
            if ww <= limit {
                line.push_str(word);
                line_w = ww;
            } else {
                hard_split(&mut lines, &mut line, &mut line_w, word);
            }
        }
    }
    lines.push(line);
    lines
}

/// A multiline input's visual lines: hard newlines split first, then each is
/// word-wrapped to `width`.
fn input_lines(value: &str, width: u16) -> Vec<String> {
    value.split('\n').flat_map(|line| wrap_text(line, width)).collect()
}

/// The `(start_char_index, char_len)` of each visual line a single hard line (no
/// `\n`) wraps into at `width`. Mirrors `wrap_text`'s word-wrap exactly, but keeps
/// character indices instead of building strings, so a click can be mapped back to
/// a cursor position.
fn visual_line_spans(line: &str, width: u16) -> Vec<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    if text_width(line) <= width {
        return vec![(0, chars.len())];
    }
    let limit = usize::from(width.max(1));
    // Words as (start_index, char_len) from splitting on ' ' (matches wrap_text).
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    let mut count = 0usize;
    for (index, &ch) in chars.iter().enumerate() {
        if ch == ' ' {
            words.push((start, count));
            start = index.saturating_add(1);
            count = 0;
        } else {
            count = count.saturating_add(1);
        }
    }
    words.push((start, count));

    let word_width = |begin: usize, len: usize| {
        chars.iter().skip(begin).take(len).map(|&c| usize::from(char_width(c))).sum::<usize>()
    };

    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut line_start = 0usize;
    let mut line_len = 0usize;
    let mut line_w = 0usize;
    for (wstart, wlen) in words {
        let ww = word_width(wstart, wlen);
        if line_w > 0 && line_w + 1 + ww <= limit {
            line_len += 1 + wlen; // the space stays on this line
            line_w += 1 + ww;
        } else if ww <= limit {
            if line_w > 0 {
                spans.push((line_start, line_len));
            }
            line_start = wstart;
            line_len = wlen;
            line_w = ww;
        } else {
            // Hard-split a word wider than the line, char by char.
            if line_w > 0 {
                spans.push((line_start, line_len));
                line_len = 0;
                line_w = 0;
            }
            line_start = wstart;
            for offset in 0..wlen {
                let cw = usize::from(char_width(chars.get(wstart + offset).copied().unwrap_or(' ')));
                if line_w + cw > limit && line_w > 0 {
                    spans.push((line_start, line_len));
                    line_start = wstart + offset;
                    line_len = 0;
                    line_w = 0;
                }
                line_len += 1;
                line_w += cw;
            }
        }
    }
    spans.push((line_start, line_len));
    spans
}

/// The display width (in cells) of `chars`.
fn slice_width(chars: &[char]) -> u16 {
    chars.iter().map(|&c| char_width(c)).fold(0u16, u16::saturating_add)
}

/// The horizontal scroll offset (a char index) a single-line input uses so its
/// caret stays visible: the smallest offset for which the caret's DISPLAY column
/// fits within the width (leaving one column for the caret). Width-aware, so wide
/// (CJK) characters scroll correctly.
fn single_line_offset(chars: &[char], cursor: usize, width: u16) -> usize {
    let limit = usize::from(width.max(1)).saturating_sub(1);
    let caret = cursor.min(chars.len());
    let mut offset = 0;
    while offset < caret
        && usize::from(slice_width(chars.get(offset..caret).unwrap_or(&[]))) > limit
    {
        offset += 1;
    }
    offset
}

/// Map a click at display column `col` in a single-line input (scrolled for
/// `cursor` in a `width` window) to a cursor char index, width-aware.
pub(crate) fn single_line_click(value: &str, cursor: usize, width: u16, col: u16) -> usize {
    let chars: Vec<char> = value.chars().collect();
    let offset = single_line_offset(&chars, cursor, width);
    let target = usize::from(col);
    let mut used = 0usize;
    let mut index = offset;
    for &ch in chars.iter().skip(offset) {
        let cw = usize::from(char_width(ch));
        if used + cw > target {
            break;
        }
        used += cw;
        index += 1;
    }
    index.min(chars.len())
}

/// Map a click at visual (`row`, `col`) in a wrapped value to a cursor char index,
/// using the same wrapping the renderer applied. `\n` splits hard lines; each is
/// word-wrapped to `width`.
pub(crate) fn cursor_from_click(value: &str, width: u16, row: u16, col: u16) -> usize {
    let target_row = usize::from(row);
    let target_col = usize::from(col);
    let mut base = 0usize; // char index in `value` at the start of the hard line
    let mut visual = 0usize;
    for (hard_index, hard) in value.split('\n').enumerate() {
        if hard_index > 0 {
            base = base.saturating_add(1); // the '\n'
        }
        for (span_start, span_len) in visual_line_spans(hard, width) {
            if visual == target_row {
                return base + span_start + target_col.min(span_len);
            }
            visual = visual.saturating_add(1);
        }
        base = base.saturating_add(hard.chars().count());
    }
    value.chars().count()
}

/// Display width of a string in cells.
fn text_width(text: &str) -> u16 {
    u16::try_from(UnicodeWidthStr::width(text)).unwrap_or(u16::MAX)
}

/// Truncate `text` to a single line fitting `width` cells, appending `…` when it
/// overflows (width-aware, so wide glyphs count double). The first line only.
fn ellipsize(text: &str, width: u16) -> String {
    let line = text.lines().next().unwrap_or("");
    if text_width(line) <= width {
        return line.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let limit = width.saturating_sub(1);
    let mut out = String::new();
    let mut used = 0u16;
    for ch in line.chars() {
        let cw = char_width(ch);
        if used.saturating_add(cw) > limit {
            break;
        }
        out.push(ch);
        used = used.saturating_add(cw);
    }
    out.push('…');
    out
}

/// Clip `line` to fit `width` and force a trailing `…` (used for the always-on
/// modes and the last clamped line).
fn with_trailing_ellipsis(line: &str, width: u16) -> String {
    if width == 0 {
        return String::new();
    }
    let limit = width.saturating_sub(1);
    let mut out = String::new();
    let mut used = 0u16;
    for ch in line.chars() {
        let cw = char_width(ch);
        if used.saturating_add(cw) > limit {
            break;
        }
        out.push(ch);
        used = used.saturating_add(cw);
    }
    out.push('…');
    out
}

/// Wrap `text` to `width` and clamp to at most `max` lines, ending the last with
/// `…` when it overflows; `None` if it already fits (draw it wrapped as-is).
fn clamp_lines(text: &str, width: u16, max: u16) -> Option<String> {
    let max = usize::from(max).max(1);
    let mut lines = wrap_text(text, width);
    if lines.len() <= max {
        return None;
    }
    lines.truncate(max);
    if let Some(last) = lines.last_mut() {
        *last = with_trailing_ellipsis(last, width);
    }
    Some(lines.join("\n"))
}

/// The text to draw for an [`Ellipsis`] mode (may be multiple `\n`-joined lines for
/// [`Lines`](Ellipsis::Lines) / [`Fit`](Ellipsis::Fit)), or `None` to just wrap the
/// original normally. `height` is the element's resolved content height, used by
/// `Fit`.
fn ellipsis_line(text: &str, width: u16, height: u16, mode: Ellipsis) -> Option<String> {
    let line = text.lines().next().unwrap_or("");
    match mode {
        Ellipsis::None => None,
        Ellipsis::Dynamic => Some(ellipsize(text, width)),
        Ellipsis::Always if line.is_empty() => Some(String::new()),
        Ellipsis::Always | Ellipsis::EvenEmpty => Some(with_trailing_ellipsis(line, width)),
        Ellipsis::CharCount(n) => {
            let n = usize::from(n);
            if line.chars().count() <= n {
                Some(line.to_owned())
            } else {
                let kept: String = line.chars().take(n).collect();
                Some(format!("{kept}…"))
            }
        }
        Ellipsis::Lines(n) => clamp_lines(text, width, n),
        Ellipsis::Fit => clamp_lines(text, width, height),
    }
}

/// Total box-model overhead a style adds as `(horizontal, vertical)`, summing the
/// per-side insets (which can differ, e.g. a border only on the bottom).
fn overhead(style: Option<&Style>) -> (u16, u16) {
    style.map_or((0, 0), |s| {
        let [top, right, bottom, left] = s.edge_insets();
        // Negative margins can make a side negative; the reserved footprint never
        // goes below zero (a negative margin shifts the box, it does not add space).
        let sum = |a: i16, b: i16| u16::try_from((i32::from(a) + i32::from(b)).max(0)).unwrap_or(0);
        (sum(left, right), sum(top, bottom))
    })
}

/// Shrink a rectangle by a per-side amount `[top, right, bottom, left]`.
fn inset_edges(rect: Rect, edges: [i16; 4]) -> Rect {
    let [top, right, bottom, left] = edges;
    // A negative edge OUTSETS: the origin moves back and the size grows (a negative
    // margin lets the box spill past its area).
    let clamp = |v: i32| u16::try_from(v.clamp(0, i32::from(u16::MAX))).unwrap_or(0);
    Rect {
        x: clamp(i32::from(rect.x) + i32::from(left)),
        y: clamp(i32::from(rect.y) + i32::from(top)),
        width: clamp(i32::from(rect.width) - i32::from(left) - i32::from(right)),
        height: clamp(i32::from(rect.height) - i32::from(top) - i32::from(bottom)),
    }
}

/// The natural `(width, height)` of a node in cells, including its box model.
/// The style used for an element's box model during layout. A [`Kind::Table`]
/// draws its own grid border, so its Style border is stripped here (padding and
/// margin still apply) to avoid a double border; every other element keeps its
/// style as-is.
fn box_style_for(ui: &Ui, eff: Option<&Style>) -> Option<Style> {
    if matches!(ui.kind, Kind::Table { .. }) {
        eff.map(|s| Style {
            border: None,
            border_top: None,
            border_right: None,
            border_bottom: None,
            border_left: None,
            ..*s
        })
    } else {
        eff.copied()
    }
}

/// Measure an element's intrinsic (content-based) OUTER size. `Percent`/`Fill`
/// widths cannot be resolved here (they need the parent's area, decided in the
/// arrange pass via `resolve_unit`/`fixed_size`); they fall back to content size.
fn measure(ui: &Ui) -> (u16, u16) {
    // Collapsed elements take no space; hidden ones are measured normally.
    if ui.visibility() == Visibility::Collapsed {
        return (0, 0);
    }
    let (content_width, content_height) = match &ui.kind {
        Kind::Text(content) | Kind::Button(content) => (text_width(content), 1),
        // Reserve one extra cell for the caret at the end of the text.
        Kind::Input { value, multiline, .. } => {
            if *multiline {
                let width = value
                    .split('\n')
                    .map(text_width)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1);
                let height = u16::try_from(value.split('\n').count()).unwrap_or(u16::MAX);
                (width, height)
            } else {
                // Reserve one extra cell for the caret at the end of the text.
                (text_width(value).saturating_add(1), 1)
            }
        }
        Kind::Stack { direction: Direction::Vertical, children } => {
            let width = children.iter().map(|c| measure(c).0).max().unwrap_or(0);
            let height = children.iter().map(|c| measure(c).1).fold(0u16, u16::saturating_add);
            (width, height)
        }
        Kind::Stack { direction: Direction::Horizontal, children } => {
            let width = children.iter().map(|c| measure(c).0).fold(0u16, u16::saturating_add);
            let height = children.iter().map(|c| measure(c).1).max().unwrap_or(0);
            (width, height)
        }
        // A scroll panel's natural size is its child's (it only clips when smaller).
        Kind::Scroll { child, .. } => measure(child),
        // A tab panel: the active child plus the strip (2 rows) and frame (2 rows /
        // 2 cols) around it.
        Kind::Tabs { children, active, .. } => {
            let (w, h) = children.get(*active).map_or((0, 0), measure);
            (w.saturating_add(2), h.saturating_add(4))
        }
        // An image fills its area (scaled to fit); no intrinsic cell size.
        Kind::Image { .. } => (0, 0),
        // Progress bars, lines and sliders fill their axis; natural cross is 1.
        Kind::Progress { .. } | Kind::Slider { .. } => (0, 1),
        // A spinner is a single glyph.
        Kind::Spinner { .. } => (1, 1),
        Kind::Line { horizontal } => {
            if *horizontal { (0, 1) } else { (1, 0) }
        }
        Kind::Table { headers, rows } => {
            let widths = table_columns(headers, rows);
            let cols = widths.len();
            if cols == 0 {
                (0, 0)
            } else {
                // Each column occupies content width + 2 (one space padding each side);
                // plus (cols + 1) vertical bars.
                let cells = widths.iter().fold(0u16, |acc, &w| acc.saturating_add(w.saturating_add(2)));
                let verticals = u16::try_from(cols.saturating_add(1)).unwrap_or(u16::MAX);
                let total_width = cells.saturating_add(verticals);
                // Fixed rows: top border, header, header-separator, bottom border (4).
                // Data: n row lines plus (n - 1) in-between separators.
                let n = u16::try_from(rows.len()).unwrap_or(u16::MAX);
                let height = 4u16
                    .saturating_add(n)
                    .saturating_add(n.saturating_sub(1));
                (total_width, height)
            }
        }
        Kind::Markdown { source, .. } => md_measure(source),
    };
    // A Table draws its own grid border, so its Style border is stripped before
    // layout (see `box_style_for`); measure must use the SAME stripped overhead or
    // it reserves phantom rows/columns the render never fills.
    // Layout uses the base style (state overlays only affect painting).
    let (h_overhead, v_overhead) = overhead(box_style_for(ui, ui.style.as_ref()).as_ref());
    // An explicit `Ch` size is the element's fixed OUTER (border-box) size, so it
    // wins over the content-based measure (a parent must reserve exactly that,
    // otherwise a smaller styled child leaves phantom space). `Percent`/`Fill`
    // depend on the parent area and cannot be resolved intrinsically, so those
    // fall back to the content size.
    let fixed = |unit: Option<Unit>| match unit {
        Some(Unit::Ch(n)) => Some(n),
        _ => None,
    };
    let width = fixed(width_of(ui)).unwrap_or_else(|| content_width.saturating_add(h_overhead));
    let height = fixed(height_unit_of(ui)).unwrap_or_else(|| content_height.saturating_add(v_overhead));
    (width, height)
}

/// The inclusive `[start, end]` a border line spans, excluding a corner cell at
/// either end when that corner is present.
fn corner_span(lo: u16, hi: u16, start_corner: bool, end_corner: bool) -> (u16, u16) {
    let start = if start_corner { lo.saturating_add(1) } else { lo };
    let end = if end_corner { hi.saturating_sub(1) } else { hi };
    (start, end)
}

/// Fill row `y` with `cell` across the inclusive column span.
fn fill_h(buffer: &mut Buffer, y: u16, span: (u16, u16), cell: Cell) {
    let (start, end) = span;
    let mut col = start;
    while col <= end {
        buffer.set(col, y, cell);
        if col == end {
            break;
        }
        col = col.saturating_add(1);
    }
}

/// Fill column `x` with `cell` across the inclusive row span.
fn fill_v(buffer: &mut Buffer, x: u16, span: (u16, u16), cell: Cell) {
    let (start, end) = span;
    let mut row = start;
    while row <= end {
        buffer.set(x, row, cell);
        if row == end {
            break;
        }
        row = row.saturating_add(1);
    }
}

/// Pick a corner glyph from the two adjacent sides and whether it is rounded.
/// `corner` is 0=top-left, 1=top-right, 2=bottom-left, 3=bottom-right.
fn corner_char(corner: usize, side_a: Border, side_b: Border, radius: bool) -> char {
    let rounded = radius || side_a == Border::Rounded || side_b == Border::Rounded;
    let double = side_a == Border::Double && side_b == Border::Double;
    match (corner, rounded, double) {
        (0, true, _) => '╭',
        (1, true, _) => '╮',
        (2, true, _) => '╰',
        (3, true, _) => '╯',
        (0, false, true) => '╔',
        (1, false, true) => '╗',
        (2, false, true) => '╚',
        (3, false, true) => '╝',
        (1, false, false) => '┐',
        (2, false, false) => '└',
        (3, false, false) => '┘',
        _ => '┌',
    }
}

/// Draw the present sides of a border on the perimeter of `rect`. `sides` is
/// `[top, right, bottom, left]`; `radius` is `[tl, tr, bl, br]`. A corner is drawn
/// only where both its sides are present.
fn draw_border(
    buffer: &mut Buffer,
    rect: Rect,
    sides: [Option<Border>; 4],
    radius: [bool; 4],
    color: Color,
    bg: Color,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let [top, right, bottom, left] = sides;
    let x0 = rect.x;
    let x1 = rect.x.saturating_add(rect.width).saturating_sub(1);
    let y0 = rect.y;
    let y1 = rect.y.saturating_add(rect.height).saturating_sub(1);
    let pen = |ch| Cell { ch, foreground: color, background: bg, attributes: 0 };

    let tl = top.is_some() && left.is_some();
    let tr = top.is_some() && right.is_some();
    let bl = bottom.is_some() && left.is_some();
    let br = bottom.is_some() && right.is_some();

    if let Some(border) = top {
        fill_h(buffer, y0, corner_span(x0, x1, tl, tr), pen(border.horizontal()));
    }
    if let Some(border) = bottom {
        fill_h(buffer, y1, corner_span(x0, x1, bl, br), pen(border.horizontal()));
    }
    if let Some(border) = left {
        fill_v(buffer, x0, corner_span(y0, y1, tl, bl), pen(border.vertical()));
    }
    if let Some(border) = right {
        fill_v(buffer, x1, corner_span(y0, y1, tr, br), pen(border.vertical()));
    }
    if let (true, Some(a), Some(b)) = (tl, top, left) {
        buffer.set(x0, y0, pen(corner_char(0, a, b, radius[0])));
    }
    if let (true, Some(a), Some(b)) = (tr, top, right) {
        buffer.set(x1, y0, pen(corner_char(1, a, b, radius[1])));
    }
    if let (true, Some(a), Some(b)) = (bl, bottom, left) {
        buffer.set(x0, y1, pen(corner_char(2, a, b, radius[2])));
    }
    if let (true, Some(a), Some(b)) = (br, bottom, right) {
        buffer.set(x1, y1, pen(corner_char(3, a, b, radius[3])));
    }
}

/// Draw text word-wrapped to `area.width`, one line per row, clipped to
/// `area.height` (extra lines are dropped; the vertical `Ch`/`Percent`/`Fill`
/// case reserves a fixed height, only `MatchContent` grows to fit).
fn draw_wrapped(
    buffer: &mut Buffer,
    area: Rect,
    text: &str,
    fg: Color,
    bg: Color,
    attrs: u8,
    align: TextAlign,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    for (index, line) in wrap_text(text, area.width).iter().enumerate() {
        let Ok(row) = u16::try_from(index) else {
            break;
        };
        if row >= area.height {
            break;
        }
        let free = area.width.saturating_sub(text_width(line));
        let x = area.x.saturating_add(match align {
            TextAlign::Left => 0,
            TextAlign::Center => free / 2,
            TextAlign::Right => free,
        });
        buffer.write_str(x, area.y.saturating_add(row), line, fg, bg, attrs);
    }
}

/// Draw a progress bar across `area`: `█` for the filled portion, `░` for the rest.
fn draw_progress(buffer: &mut Buffer, area: Rect, value: u16, max: u16, fg: Color, bg: Color) {
    let fill = mul_div(area.width, value.min(max), max);
    let mut col = 0;
    while col < area.width {
        let ch = if col < fill { '█' } else { '░' };
        buffer.set(area.x.saturating_add(col), area.y, Cell {
            ch,
            foreground: fg,
            background: bg,
            attributes: 0,
        });
        col = col.saturating_add(1);
    }
}

/// Keep animated widgets (spinner, marquee) ticking inside a HIDDEN subtree
/// without drawing them. Collapsed subtrees are skipped entirely.
fn mark_animations(ui: &Ui) {
    if ui.visibility() == Visibility::Collapsed {
        return;
    }
    match &ui.kind {
        Kind::Spinner { .. } | Kind::Progress { marquee: true, .. } => {
            super::engine::mark_animating();
        }
        Kind::Stack { children, .. } => {
            for child in children {
                mark_animations(child);
            }
        }
        Kind::Scroll { child, .. } => mark_animations(child),
        Kind::Tabs { children, active, .. } => {
            if let Some(child) = children.get(*active) {
                mark_animations(child);
            }
        }
        _ => {}
    }
}

/// Draw a horizontal slider: a `─` track with a `●` handle at `value`/`max`.
fn draw_slider(buffer: &mut Buffer, area: Rect, value: u16, max: u16, fg: Color, bg: Color) {
    if area.width == 0 {
        return;
    }
    let handle = mul_div(area.width.saturating_sub(1), value.min(max), max);
    let mut col = 0;
    while col < area.width {
        let ch = if col == handle { '●' } else { '─' };
        buffer.set(area.x.saturating_add(col), area.y, Cell {
            ch,
            foreground: fg,
            background: bg,
            attributes: 0,
        });
        col = col.saturating_add(1);
    }
}

/// Draw an indeterminate marquee: a block looping across `area`, advanced by the
/// engine clock. Marks the frame as animating so the render loop keeps ticking.
fn draw_marquee(buffer: &mut Buffer, area: Rect, fg: Color, bg: Color) {
    super::engine::mark_animating();
    if area.width == 0 {
        return;
    }
    let block = (area.width / 4).max(1);
    let span = u32::from(area.width) + u32::from(block);
    let phase = i32::try_from(u32::try_from(super::engine::clock_ms() / 60).unwrap_or(0) % span)
        .unwrap_or(0);
    let start = phase - i32::from(block);
    let mut col = 0;
    while col < area.width {
        let on = i32::from(col) >= start && i32::from(col) < start + i32::from(block);
        let ch = if on { '█' } else { '░' };
        buffer.set(area.x.saturating_add(col), area.y, Cell {
            ch,
            foreground: fg,
            background: bg,
            attributes: 0,
        });
        col = col.saturating_add(1);
    }
}

/// Draw a separator line filling `area` on its axis.
fn draw_line(buffer: &mut Buffer, area: Rect, horizontal: bool, fg: Color, bg: Color) {
    let pen = |ch| Cell { ch, foreground: fg, background: bg, attributes: 0 };
    if horizontal {
        let mut col = 0;
        while col < area.width {
            buffer.set(area.x.saturating_add(col), area.y, pen('─'));
            col = col.saturating_add(1);
        }
    } else {
        let mut row = 0;
        while row < area.height {
            buffer.set(area.x, area.y.saturating_add(row), pen('│'));
            row = row.saturating_add(1);
        }
    }
}

/// A markdown segment: text, attribute mask, and optional fg/bg color overrides
/// (used for code so it does not just invert the terminal colors).
type Segment = (String, u8, Option<Color>, Option<Color>);

/// Colors for inline `` `code` `` (block code is themed by syntect instead).
const CODE_BG: Color = Color::Ansi256(236);
const CODE_FG: Color = Color::Ansi256(252);

/// Push `current` (if non-empty) as a segment, taking its contents.
fn md_flush(current: &mut String, bold: bool, code: bool, bold_bit: u8, out: &mut Vec<Segment>) {
    if current.is_empty() {
        return;
    }
    let attrs = if bold { bold_bit } else { 0 };
    let (fg, bg) = if code { (Some(CODE_FG), Some(CODE_BG)) } else { (None, None) };
    out.push((std::mem::take(current), attrs, fg, bg));
}

/// Parse one markdown line: headings render bold, `**bold**` bold, `` `code` ``
/// on the code background.
fn md_line_segments(line: &str) -> Vec<Segment> {
    let bold_bit = crate::console::Attribute::Bold.bit();
    for prefix in ["### ", "## ", "# "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return vec![(rest.to_owned(), bold_bit, None, None)];
        }
    }

    let mut segments = Vec::new();
    let mut current = String::new();
    let mut bold = false;
    let mut code = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '*' && chars.peek() == Some(&'*') {
            md_flush(&mut current, bold, code, bold_bit, &mut segments);
            chars.next();
            bold = !bold;
        } else if c == '`' {
            md_flush(&mut current, bold, code, bold_bit, &mut segments);
            code = !code;
        } else {
            current.push(c);
        }
    }
    md_flush(&mut current, bold, code, bold_bit, &mut segments);
    if segments.is_empty() {
        segments.push((String::new(), 0, None, None));
    }
    segments
}

/// Parse the whole markdown source into lines of segments. Stateful: a fence
/// line (three backticks, optionally with a language) toggles a code block;
/// inner lines are syntax-highlighted on the code background; fences emit nothing.
/// A rendered markdown line: an optional full-width background (for code blocks)
/// and its segments.
type MdLine = (Option<Color>, Vec<Segment>);

/// Parse the whole source into rendered lines. Normal lines have no line
/// background; fenced code blocks are syntax-highlighted (dark/light palette) and
/// carry `code_bg` as their full-width background (if the dev set one).
fn md_render_lines(source: &str, dark: bool, code_bg: Option<Color>) -> Vec<MdLine> {
    let mut out = Vec::new();
    let mut in_code = false;
    let mut lang = String::new();
    let mut block = String::new();
    for line in source.split('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_code {
                out.extend(highlight_block(&block, &lang, dark, code_bg));
                block.clear();
                in_code = false;
            } else {
                in_code = true;
                lang = trimmed.trim_start_matches('`').trim().to_lowercase();
            }
            continue;
        }
        if in_code {
            block.push_str(line);
            block.push('\n');
        } else {
            out.push((None, md_line_segments(line)));
        }
    }
    if in_code {
        out.extend(highlight_block(&block, &lang, dark, code_bg));
    }
    out
}

/// Syntax-highlight a code block into rendered lines (fg from the grammar, on the
/// dev-provided `code_bg` if any).
fn highlight_block(code: &str, lang: &str, dark: bool, code_bg: Option<Color>) -> Vec<MdLine> {
    let mut out = Vec::new();
    for spans in super::highlight::highlight(code, lang, dark) {
        let segments: Vec<Segment> =
            spans.into_iter().map(|(text, attrs, fg)| (text, attrs, Some(fg), code_bg)).collect();
        let segments = if segments.is_empty() {
            vec![(String::new(), 0, None, code_bg)]
        } else {
            segments
        };
        out.push((code_bg, segments));
    }
    out
}

/// Natural `(width, height)` of markdown, without highlighting (widths are the
/// raw text widths; a fence line adds no row).
fn md_measure(source: &str) -> (u16, u16) {
    let mut width: u16 = 0;
    let mut height: u16 = 0;
    let mut in_code = false;
    for line in source.split('\n') {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let line_width = if in_code {
            text_width(line)
        } else {
            md_line_segments(line).iter().map(|(t, ..)| text_width(t)).fold(0u16, u16::saturating_add)
        };
        width = width.max(line_width);
        height = height.saturating_add(1);
    }
    (width, height)
}

/// Wrap a styled markdown line (a list of segments) to `width`, preserving each
/// span's attributes/colors. Breaks at the width (a line that fits is returned
/// unchanged); at least one line is always produced.
fn wrap_segments(segments: &[Segment], width: u16) -> Vec<Vec<Segment>> {
    let total: u16 = segments.iter().map(|(t, ..)| text_width(t)).fold(0u16, u16::saturating_add);
    if total <= width {
        return vec![segments.to_vec()];
    }
    let limit = usize::from(width.max(1));
    // Flatten to styled characters, then split into words on spaces (word-wrap,
    // like `wrap_text`, but carrying each character's attributes/colors).
    let mut flat: Vec<StyledChar> = Vec::new();
    for (text, attrs, fg, bg) in segments {
        for ch in text.chars() {
            flat.push((ch, *attrs, *fg, *bg));
        }
    }
    let words: Vec<&[StyledChar]> = flat.split(|c| c.0 == ' ').filter(|w| !w.is_empty()).collect();

    let mut lines: Vec<Vec<StyledChar>> = Vec::new();
    let mut line: Vec<StyledChar> = Vec::new();
    let mut line_w = 0usize;
    for word in words {
        let ww = word.iter().map(|c| usize::from(char_width(c.0))).sum::<usize>();
        if line_w > 0 && line_w + 1 + ww <= limit {
            line.push((' ', 0, None, None));
            line.extend_from_slice(word);
            line_w += 1 + ww;
        } else {
            if line_w > 0 {
                lines.push(std::mem::take(&mut line));
                line_w = 0;
            }
            if ww <= limit {
                line.extend_from_slice(word);
                line_w = ww;
            } else {
                place_split_word(word, limit, &mut lines, &mut line, &mut line_w);
            }
        }
    }
    lines.push(line);
    lines.into_iter().map(regroup_segments).collect()
}

/// A single character with its markdown styling (attributes, fg, bg overrides).
type StyledChar = (char, u8, Option<Color>, Option<Color>);

/// Hard-split a word wider than `limit` across lines, flushing full lines.
fn place_split_word(
    word: &[StyledChar],
    limit: usize,
    lines: &mut Vec<Vec<StyledChar>>,
    line: &mut Vec<StyledChar>,
    line_w: &mut usize,
) {
    for &sc in word {
        let cw = usize::from(char_width(sc.0));
        if *line_w + cw > limit && *line_w > 0 {
            lines.push(std::mem::take(line));
            *line_w = 0;
        }
        line.push(sc);
        *line_w += cw;
    }
}

/// Merge a line of styled characters back into segments (runs of equal style).
fn regroup_segments(chars: Vec<StyledChar>) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for (ch, attrs, fg, bg) in chars {
        match segments.last_mut() {
            Some((text, a, f, b)) if *a == attrs && *f == fg && *b == bg => text.push(ch),
            _ => segments.push((ch.to_string(), attrs, fg, bg)),
        }
    }
    segments
}

/// Height of markdown at outer content width `width`: code lines stay one row
/// each; prose lines wrap. Mirrors `draw_markdown` so reserved and drawn heights
/// agree.
fn md_height_for_width(source: &str, width: u16) -> u16 {
    let mut height: u16 = 0;
    let mut in_code = false;
    for line in source.split('\n') {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            height = height.saturating_add(1);
        } else {
            let wrapped = wrap_segments(&md_line_segments(line), width);
            height = height.saturating_add(u16::try_from(wrapped.len()).unwrap_or(u16::MAX));
        }
    }
    height
}

/// Compute per-column widths for a table by finding the max display width of each column.
fn table_columns(headers: &[String], rows: &[Vec<String>]) -> Vec<u16> {
    let num_cols = headers.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
    let mut widths = vec![0u16; num_cols];
    for (col, header) in headers.iter().enumerate() {
        if let Some(w) = widths.get_mut(col) {
            *w = text_width(header);
        }
    }
    for row in rows {
        for (col, cell) in row.iter().enumerate() {
            if let Some(w) = widths.get_mut(col) {
                *w = (*w).max(text_width(cell));
            }
        }
    }
    widths
}

/// The 11 grid glyphs for a table border kind, ordered: top corners and junction
/// (left, mid, right), middle junctions (left, cross, right), bottom corners and
/// junction (left, mid, right), then the horizontal and vertical line chars.
/// Rounded rounds only the 4 outer corners; its inner junctions stay single-weight.
fn table_glyphs(border: Border) -> [char; 11] {
    match border {
        Border::Single => ['┌', '┬', '┐', '├', '┼', '┤', '└', '┴', '┘', '─', '│'],
        Border::Double => ['╔', '╦', '╗', '╠', '╬', '╣', '╚', '╩', '╝', '═', '║'],
        Border::Rounded => ['╭', '┬', '╮', '├', '┼', '┤', '╰', '┴', '╯', '─', '│'],
    }
}

/// Build a horizontal border line for a table (top, header-separator, or bottom).
/// `left`/`right` are the end corners, `mid` the junction between columns, and each
/// column is `horizontal` repeated across its content width plus 2 padding cells.
fn table_border_line(widths: &[u16], left: char, mid: char, right: char, horizontal: char) -> String {
    let mut line = String::new();
    line.push(left);
    for (col, &width) in widths.iter().enumerate() {
        if col > 0 {
            line.push(mid);
        }
        let mut n = width.saturating_add(2);
        while n > 0 {
            line.push(horizontal);
            n = n.saturating_sub(1);
        }
    }
    line.push(right);
    line
}

/// Build a cell row line: `vertical` at both ends and between columns, each cell
/// padded to its column width with a single space on each side.
fn table_cell_line(cells: &[&str], widths: &[u16], vertical: char) -> String {
    let mut line = String::new();
    line.push(vertical);
    for (col, &width) in widths.iter().enumerate() {
        let cell = cells.get(col).copied().unwrap_or("");
        // Truncate with `…` to the column width (a no-op when the cell fits, so
        // ordinary tables are unchanged; only shrunk columns actually truncate).
        let shown = ellipsize(cell, width);
        line.push(' ');
        line.push_str(&shown);
        let mut pad = width.saturating_sub(text_width(&shown));
        while pad > 0 {
            line.push(' ');
            pad = pad.saturating_sub(1);
        }
        line.push(' ');
        line.push(vertical);
    }
    line
}

/// Shrink `widths` in place (widest column first) until their total is at most
/// `available`, never below `min` per column. A no-op if they already fit.
fn fit_columns(widths: &mut [u16], available: u16, min: u16) {
    loop {
        let total: u32 = widths.iter().map(|&w| u32::from(w)).sum();
        if total <= u32::from(available) {
            break;
        }
        let Some(widest) = widths.iter().copied().max() else {
            break;
        };
        if widest <= min {
            break;
        }
        if let Some(slot) = widths.iter_mut().find(|w| **w == widest) {
            *slot = slot.saturating_sub(1);
        } else {
            break;
        }
    }
}

/// Draw markdown text with inline bold and code formatting.
fn draw_markdown(
    buffer: &mut Buffer,
    area: Rect,
    source: &str,
    dark: bool,
    code_bg: Option<Color>,
    pen: (Color, Color, u8),
) {
    let (fg, bg, attrs) = pen;
    let bottom = area.y.saturating_add(area.height);
    let mut y = area.y;
    for (fill, segments) in &md_render_lines(source, dark, code_bg) {
        // Code lines keep their row (clipped); prose lines wrap to the width.
        let visual: Vec<Vec<Segment>> = if fill.is_some() {
            vec![segments.clone()]
        } else {
            wrap_segments(segments, area.width)
        };
        for line in &visual {
            if y >= bottom {
                return;
            }
            // Code blocks fill their whole row with the dev-provided background.
            if let Some(fill_bg) = fill {
                let cell = Cell { ch: ' ', foreground: fg, background: *fill_bg, attributes: 0 };
                let mut col = 0;
                while col < area.width {
                    buffer.set(area.x.saturating_add(col), y, cell);
                    col = col.saturating_add(1);
                }
            }
            let mut x = area.x;
            for (text, mask, fg_override, bg_override) in line {
                let foreground = fg_override.unwrap_or(fg);
                let background = bg_override.unwrap_or(bg);
                buffer.write_str(x, y, text, foreground, background, attrs | mask);
                x = x.saturating_add(text_width(text));
            }
            y = y.saturating_add(1);
        }
    }
}

/// Draw a table with real box-drawing borders: a top border, a header row, a
/// header separator, the data rows, and a bottom border.
fn draw_table(
    buffer: &mut Buffer,
    area: Rect,
    headers: &[String],
    rows: &[Vec<String>],
    border: Border,
    pen: (Color, Color, u8),
    ellipsis: bool,
) {
    let (fg, bg, attrs) = pen;
    let mut widths = table_columns(headers, rows);
    if widths.is_empty() || area.height == 0 {
        return;
    }
    // With ellipsis on, shrink columns (widest first) so the whole table fits the
    // available width; `table_cell_line` then truncates each cell with `…`. The
    // per-row overhead is the left border plus, per column, two padding spaces and
    // a separator (`1 + 3 * cols`).
    if ellipsis {
        let overhead = 1u16.saturating_add(3u16.saturating_mul(widths.len().try_into().unwrap_or(u16::MAX)));
        let available = area.width.saturating_sub(overhead);
        fit_columns(&mut widths, available, 1);
    }
    let [tl, tmid, tr, ml, cross, mr, bl, bmid, br, h, v] = table_glyphs(border);
    let bottom = area.y.saturating_add(area.height);
    let mut y = area.y;
    let draw = |line: &str, buffer: &mut Buffer, y: &mut u16| {
        if *y < bottom {
            buffer.write_str(area.x, *y, line, fg, bg, attrs);
        }
        *y = y.saturating_add(1);
    };

    let top = table_border_line(&widths, tl, tmid, tr, h);
    draw(&top, buffer, &mut y);

    let header_cells: Vec<&str> = headers.iter().map(String::as_str).collect();
    let header = table_cell_line(&header_cells, &widths, v);
    draw(&header, buffer, &mut y);

    let sep = table_border_line(&widths, ml, cross, mr, h);
    draw(&sep, buffer, &mut y);

    let last = rows.len().saturating_sub(1);
    for (idx, row) in rows.iter().enumerate() {
        if y >= bottom {
            break;
        }
        let cells: Vec<&str> = row.iter().map(String::as_str).collect();
        let line = table_cell_line(&cells, &widths, v);
        draw(&line, buffer, &mut y);
        if idx != last {
            draw(&sep, buffer, &mut y);
        }
    }

    let footer = table_border_line(&widths, bl, bmid, br, h);
    draw(&footer, buffer, &mut y);
}

/// How to draw an input: its cursor position, whether it is multiline / focused, the
/// pen colors, and (multiline) the current vertical scroll offset.
struct InputDraw {
    cursor: usize,
    multiline: bool,
    focused: bool,
    pen: (Color, Color, u8),
    voffset: u16,
}

/// Render an input widget: its placeholder or text plus caret, registering a
/// multiline input as a vertical scroll target first.
fn render_input(ui: &Ui, content_area: Rect, buffer: &mut Buffer, layout: &mut Layout, paint: &Paint) {
    let Kind::Input { value, cursor, multiline, placeholder, password, scroll_id, .. } = &ui.kind
    else {
        return;
    };
    let Paint { eff, focused, reverse, child_parent, .. } = *paint;
    // An input shows focus via its caret, not the default reverse-video, so strip the
    // reverse bit `colors` may have added for a focused element.
    let (fg, bg, attrs) = colors(eff.as_ref(), reverse);
    let attrs = attrs & !crate::console::Attribute::Reverse.bit();
    // A multiline input scrolls vertically: register it as a scroll target (so the
    // wheel and scrollbar drag work) and read its current offset.
    let voffset = if *multiline {
        register_input_scroll(value, *cursor, content_area, scroll_id, child_parent, layout)
    } else {
        0
    };
    if value.is_empty() && !placeholder.is_empty() {
        // Faint placeholder hint (dim), plus the caret when focused.
        let dim = crate::console::Attribute::Dim.bit();
        draw_wrapped(buffer, content_area, placeholder, fg, bg, attrs | dim, TextAlign::Left);
        if focused {
            draw_caret_at(buffer, content_area.x, content_area.y, (fg, bg, attrs));
        }
    } else {
        // A password field masks every character with `•` (same length, so the caret
        // and click mapping stay correct).
        let shown = if *password { "•".repeat(value.chars().count()) } else { value.clone() };
        draw_input(buffer, content_area, &shown, &InputDraw {
            cursor: *cursor,
            multiline: *multiline,
            focused,
            pen: (fg, bg, attrs),
            voffset,
        });
    }
}

/// Draw the text cursor of a focused input by reverse-video-ing the cell at the
/// cursor position (the glyph under it, or a space when the cursor is at the end).
fn draw_input(buffer: &mut Buffer, area: Rect, value: &str, draw: &InputDraw) {
    let InputDraw { cursor, multiline, focused, pen, voffset } = *draw;
    let (fg, bg, attrs) = pen;
    if area.width == 0 || area.height == 0 {
        return;
    }
    if multiline {
        // Reserve the last column for a scrollbar when the text overflows the height,
        // so text and caret never sit under the bar. `voffset` is the current vertical
        // scroll (set by the render arm from the engine store); clamp it for safety.
        let text_w = input_text_width(value, area.width, area.height);
        let lines = input_lines(value, text_w);
        let (caret_row, caret_col) = caret_row_col(value, cursor, text_w);
        let total = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let voffset = voffset.min(total.saturating_sub(area.height));
        for (index, line) in lines.iter().enumerate().skip(voffset.into()) {
            let Ok(row) = u16::try_from(index) else {
                break;
            };
            let row = row - voffset;
            if row >= area.height {
                break;
            }
            buffer.write_str(area.x, area.y.saturating_add(row), line, fg, bg, attrs);
        }
        // Draw the caret only when its row is within the scrolled viewport. It can be
        // above it (scrolled down past the caret) or below it, so guard both ends and
        // never subtract past zero.
        if focused && caret_row >= voffset {
            let row = caret_row - voffset;
            if row < area.height && caret_col < text_w {
                draw_caret_at(buffer, area.x.saturating_add(caret_col), area.y.saturating_add(row), pen);
            }
        }
        if text_w < area.width {
            draw_vscrollbar(
                buffer,
                area.x.saturating_add(area.width.saturating_sub(1)),
                area.y,
                area.height,
                voffset,
                total.saturating_sub(area.height),
                total,
            );
        }
        return;
    }
    // Single line: scroll horizontally so the caret stays in view (width-aware, so
    // wide characters align correctly). `write_str` clips at the width.
    let chars: Vec<char> = value.chars().collect();
    let caret = cursor.min(chars.len());
    let offset = single_line_offset(&chars, caret, area.width);
    let visible: String = chars.iter().skip(offset).collect();
    buffer.write_str(area.x, area.y, &visible, fg, bg, attrs);
    if focused {
        let col = slice_width(chars.get(offset..caret).unwrap_or(&[]));
        if col < area.width {
            draw_caret_at(buffer, area.x.saturating_add(col), area.y, pen);
        }
    }
}

/// Draw an image with half-block cells: each cell is two vertical pixels, the top
/// as the foreground of `▀` and the bottom as the background (or `▄` when only the
/// bottom is opaque). `fit` chooses how the image is scaled into `area`; then it is
/// scaled by `zoom` percent and shifted by `pan` (pixels). All-integer to avoid
/// lossy float casts.
fn draw_image(buffer: &mut Buffer, area: Rect, source: &ImageSource, fit: ImageFit, zoom: u16, pan: (i32, i32)) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(img) = super::image_cache::get(source) else {
        return;
    };
    let (iw, ih) = (img.width.max(1), img.height.max(1));
    let grid_w = u32::from(area.width);
    let grid_h = u32::from(area.height).saturating_mul(2); // two pixels per cell row

    // The aspect-preserving fit-inside (Contain) size, in grid pixels.
    let width_limited = u64::from(iw) * u64::from(grid_h) >= u64::from(ih) * u64::from(grid_w);
    let contain_w = grid_w;
    let contain_h = grid_h;
    let contain = if width_limited {
        (grid_w, u32::try_from(u64::from(grid_w) * u64::from(ih) / u64::from(iw)).unwrap_or(grid_h))
    } else {
        (u32::try_from(u64::from(grid_h) * u64::from(iw) / u64::from(ih)).unwrap_or(grid_w), grid_h)
    };
    // Cover is the aspect-preserving fill: the axis Contain letterboxed is the one
    // that now overflows (and gets cropped by the grid).
    let cover = if width_limited {
        (u32::try_from(u64::from(grid_h) * u64::from(iw) / u64::from(ih)).unwrap_or(grid_w), grid_h)
    } else {
        (grid_w, u32::try_from(u64::from(grid_w) * u64::from(ih) / u64::from(iw)).unwrap_or(grid_h))
    };
    let (mut dw, mut dh) = match fit {
        ImageFit::Contain => contain,
        ImageFit::Cover => cover,
        ImageFit::Stretch => (contain_w, contain_h),
        ImageFit::Scale(pct) => {
            let p = u64::from(pct);
            (
                u32::try_from(u64::from(contain.0) * p / 100).unwrap_or(contain.0).max(1),
                u32::try_from(u64::from(contain.1) * p / 100).unwrap_or(contain.1).max(1),
            )
        }
    };
    let zoom = u64::from(zoom.max(1));
    dw = u32::try_from(u64::from(dw) * zoom / 100).unwrap_or(dw).max(1);
    dh = u32::try_from(u64::from(dh) * zoom / 100).unwrap_or(dh).max(1);

    // Top-left of the scaled image within the pixel grid: centered, then panned.
    let origin_x = (i64::from(grid_w) - i64::from(dw)) / 2 + i64::from(pan.0);
    let origin_y = (i64::from(grid_h) - i64::from(dh)) / 2 + i64::from(pan.1);

    // Sample the image color at grid pixel `(gx, gy)`, or `None` if outside/clear.
    let sample = |gx: u32, gy: u32| -> Option<(u8, u8, u8)> {
        let dx = i64::from(gx) - origin_x;
        let dy = i64::from(gy) - origin_y;
        if dx < 0 || dy < 0 || dx >= i64::from(dw) || dy >= i64::from(dh) {
            return None;
        }
        let sx = u32::try_from(u64::try_from(dx).ok()? * u64::from(iw) / u64::from(dw)).ok()?;
        let sy = u32::try_from(u64::try_from(dy).ok()? * u64::from(ih) / u64::from(dh)).ok()?;
        let (red, green, blue, alpha) = img.pixel(sx.min(iw - 1), sy.min(ih - 1));
        if alpha < 128 { None } else { Some((red, green, blue)) }
    };

    let mut cy = 0;
    while cy < area.height {
        let mut cx = 0;
        while cx < area.width {
            let gx = u32::from(cx);
            let top = sample(gx, u32::from(cy).saturating_mul(2));
            let bottom = sample(gx, u32::from(cy).saturating_mul(2).saturating_add(1));
            let cell = match (top, bottom) {
                (None, None) => None,
                (Some((tr, tg, tb)), Some((br, bg, bb))) => Some(Cell {
                    ch: '▀',
                    foreground: Color::Rgb(tr, tg, tb),
                    background: Color::Rgb(br, bg, bb),
                    attributes: 0,
                }),
                (Some((tr, tg, tb)), None) => Some(Cell {
                    ch: '▀',
                    foreground: Color::Rgb(tr, tg, tb),
                    background: Color::Default,
                    attributes: 0,
                }),
                (None, Some((br, bg, bb))) => Some(Cell {
                    ch: '▄',
                    foreground: Color::Rgb(br, bg, bb),
                    background: Color::Default,
                    attributes: 0,
                }),
            };
            if let Some(cell) = cell {
                buffer.set(area.x.saturating_add(cx), area.y.saturating_add(cy), cell);
            }
            cx = cx.saturating_add(1);
        }
        cy = cy.saturating_add(1);
    }
}

/// The width available for a multiline input's text: one column is reserved on the
/// right for the scrollbar when the wrapped text overflows the height, otherwise the
/// full width. Reducing the width can only keep or grow the line count, so a value
/// that overflows at full width still overflows at `width - 1` (the choice is stable).
pub(crate) fn input_text_width(value: &str, width: u16, height: u16) -> u16 {
    if input_lines(value, width).len() > usize::from(height) {
        width.saturating_sub(1).max(1)
    } else {
        width
    }
}

/// The caret's `(row, col)` in a multiline input wrapped to `width` (the position
/// just before char index `cursor`).
pub(crate) fn caret_row_col(value: &str, cursor: usize, width: u16) -> (u16, u16) {
    let before: String = value.chars().take(cursor).collect();
    let lines = input_lines(&before, width);
    let row = u16::try_from(lines.len().saturating_sub(1)).unwrap_or(u16::MAX);
    let col = lines.last().map_or(0, |line| text_width(line));
    (row, col)
}


/// Register a multiline input as a vertical scroll target and return its current
/// (clamped) vertical scroll offset. Setting `hit.scroll` makes the mouse wheel and
/// scrollbar drag reach it through the normal scroll machinery; `keys: false` leaves
/// the arrow keys to the input (they move its caret, not the viewport).
fn register_input_scroll(
    value: &str,
    cursor: usize,
    area: Rect,
    scroll_id: &str,
    hit_index: Option<usize>,
    layout: &mut Layout,
) -> u16 {
    let text_w = input_text_width(value, area.width, area.height);
    let total = u16::try_from(input_lines(value, text_w).len()).unwrap_or(u16::MAX);
    let max_y = total.saturating_sub(area.height);
    // On the first render (no stored offset yet) scroll so the caret is visible - a
    // pre-filled input mounts with the caret at the end. Afterwards keep whatever the
    // user (or caret-follow) set, so free wheel/drag scrolling is respected.
    let stored = if super::engine::has_scroll_offset(scroll_id) {
        super::engine::scroll_offset(scroll_id).1
    } else {
        let caret_row = caret_row_col(value, cursor, text_w).0;
        caret_row.saturating_sub(area.height.saturating_sub(1))
    };
    let off_y = stored.min(max_y);
    super::engine::set_scroll_offset(scroll_id, (0, off_y));
    if let Some(index) = hit_index
        && let Some(hit) = layout.hits.get_mut(index)
    {
        hit.scroll = Some(ScrollTarget {
            id: scroll_id.to_owned(),
            max: (0, max_y),
            view: (text_w, area.height),
            content: (text_w, total),
            bars: (false, text_w < area.width),
            keys: false,
        });
    }
    off_y
}

/// Reverse-video the cell at `(x, y)` to show the text caret.
fn draw_caret_at(buffer: &mut Buffer, x: u16, y: u16, pen: (Color, Color, u8)) {
    let (fg, bg, attrs) = pen;
    let mut cell =
        buffer.get(x, y).unwrap_or(Cell { ch: ' ', foreground: fg, background: bg, attributes: attrs });
    if cell.ch == '\0' {
        cell.ch = ' ';
    }
    cell.attributes |= crate::console::Attribute::Reverse.bit();
    buffer.set(x, y, cell);
}

/// Apply margin, background fill, border, and padding, returning the content
/// rectangle.
fn apply_box(buffer: &mut Buffer, area: Rect, style: Option<&Style>, reverse: bool) -> Rect {
    let margin = style.map_or([0; 4], Style::margin_edges);
    let inner = inset_edges(area, margin);
    if inner.width == 0 || inner.height == 0 {
        return inner;
    }

    let (_, bg, _) = colors(style, reverse);
    // A drop shadow dims the cells one step to the bottom-right. Drawn FIRST, so
    // the element's own box paints opaquely over the near edge and only the
    // overflow (an L to the bottom-right) stays dimmed.
    let shadow = style.and_then(|s| s.shadow);
    let shadow_color = style.and_then(|s| s.shadow_color);
    // Setting either the opacity OR just a color casts the shadow (a bare color uses
    // the default opacity), so `shadow_color` alone is enough for a colored glow.
    if shadow.is_some() || shadow_color.is_some() {
        let opacity = shadow.unwrap_or(Style::SHADOW_OPACITY);
        let color = shadow_color.unwrap_or(Color::Hex("#000000"));
        blend_shadow(buffer, inner, color.to_rgb(), opacity);
    }
    let shape = style.and_then(|s| s.shape);
    // Capture the four corner backgrounds BEFORE filling, so a masked corner can
    // show what is behind it through the cut (fake transparency).
    let corner_bg = shape.map(|_| corner_backgrounds(buffer, inner));

    if let Some(opacity) = style.and_then(|s| s.backdrop) {
        // Translucent backdrop: blend `bg` over whatever is already drawn beneath
        // (text, borders, backgrounds) instead of an opaque fill, faking
        // transparency so a popup's backdrop still shows the dimmed content.
        blend_rect(buffer, inner, bg.to_rgb(), opacity);
    } else if bg != Color::Default {
        let fill = Cell { ch: ' ', foreground: Color::Default, background: bg, attributes: 0 };
        buffer.fill_rect(inner.x, inner.y, inner.width, inner.height, fill);
    }

    let mut content = inner;
    let mut sides = [None; 4];
    if let Some(style) = style {
        sides = style.side_borders();
        if sides.iter().any(Option::is_some) {
            let color = style.border_color.unwrap_or(Color::Default);
            draw_border(buffer, inner, sides, style.corner_radius(), color, bg);
            content = inset_edges(content, sides.map(|side| i16::from(side.is_some())));
        }
        content = inset_edges(content, style.padding_edges().map(|p| i16::try_from(p).unwrap_or(i16::MAX)));
    }

    // Mask the corners LAST, over the fill and border (a corner cell is one glyph,
    // so the mask replaces any rounded border corner there).
    if let (Some(shape), Some(corner_bg)) = (shape, corner_bg) {
        let color = style.and_then(|s| s.border_color).unwrap_or(Color::Default);
        draw_shape_mask(buffer, inner, shape, sides, color, bg, corner_bg);
    }
    content
}

/// The background colors of a rect's four corner cells (top-left, top-right,
/// bottom-left, bottom-right), used to let a shape mask show what is behind it.
fn corner_backgrounds(buffer: &Buffer, r: Rect) -> [Color; 4] {
    let x1 = r.x.saturating_add(r.width).saturating_sub(1);
    let y1 = r.y.saturating_add(r.height).saturating_sub(1);
    let bg_at = |x, y| buffer.get(x, y).map_or(Color::Default, |cell| cell.background);
    [bg_at(r.x, r.y), bg_at(x1, r.y), bg_at(r.x, y1), bg_at(x1, y1)]
}

/// Overwrite a box's four corner cells with a [`ShapeMask`] glyph: the filled part
/// is the border color where a border meets that corner, else the element's `bg`;
/// the cut part keeps `corner_bg` (what was behind), softening the rectangle.
fn draw_shape_mask(
    buffer: &mut Buffer,
    inner: Rect,
    shape: ShapeMask,
    sides: [Option<Border>; 4],
    border_color: Color,
    bg: Color,
    corner_bg: [Color; 4],
) {
    if inner.width < 2 || inner.height < 2 {
        return;
    }
    let x1 = inner.x.saturating_add(inner.width).saturating_sub(1);
    let y1 = inner.y.saturating_add(inner.height).saturating_sub(1);
    let [top, right, bottom, left] = sides;
    let bordered = |a: Option<Border>, b: Option<Border>| a.is_some() && b.is_some();
    let corners = [
        (inner.x, inner.y, bordered(top, left)),
        (x1, inner.y, bordered(top, right)),
        (inner.x, y1, bordered(bottom, left)),
        (x1, y1, bordered(bottom, right)),
    ];
    for (index, &(x, y, has_border)) in corners.iter().enumerate() {
        let foreground = if has_border { border_color } else { bg };
        let background = corner_bg.get(index).copied().unwrap_or(Color::Default);
        buffer.set(x, y, Cell {
            ch: shape.corner_glyph(index),
            foreground,
            background,
            attributes: 0,
        });
    }
}

/// Alpha-blend the color `over` (opacity `0..=255`) into every cell of `rect`,
/// mixing it into both the foreground and background so glyphs, borders, and
/// backgrounds underneath all show through, dimmed. Fakes a translucent overlay.
fn blend_rect(buffer: &mut Buffer, rect: Rect, over: (u8, u8, u8), opacity: u8) {
    let mut y = rect.y;
    let y_end = rect.y.saturating_add(rect.height);
    while y < y_end {
        let mut x = rect.x;
        let x_end = rect.x.saturating_add(rect.width);
        while x < x_end {
            if let Some(mut cell) = buffer.get(x, y) {
                cell.foreground = blend_color(cell.foreground, over, opacity);
                cell.background = blend_color(cell.background, over, opacity);
                buffer.set(x, y, cell);
            }
            x = x.saturating_add(1);
        }
        y = y.saturating_add(1);
    }
}

/// Dim the cells one step to the bottom-right of `inner` (an L: the row below and
/// the column to the right, each shifted 1 toward the box), faking a drop shadow
/// over whatever content is there.
fn blend_shadow(buffer: &mut Buffer, inner: Rect, color: (u8, u8, u8), opacity: u8) {
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    // The bottom strip stops one short of the far-right column, and the right
    // strip owns that corner cell, so the shared corner is dimmed exactly once
    // (otherwise it double-blends and looks too dark).
    let bottom = Rect {
        x: inner.x.saturating_add(1),
        y: inner.y.saturating_add(inner.height),
        width: inner.width.saturating_sub(1),
        height: 1,
    };
    let right = Rect {
        x: inner.x.saturating_add(inner.width),
        y: inner.y.saturating_add(1),
        width: 1,
        height: inner.height,
    };
    blend_rect(buffer, bottom, color, opacity);
    blend_rect(buffer, right, color, opacity);
}

/// Mix `over` into `under` by `opacity` (`0` keeps `under`, `255` becomes `over`).
fn blend_color(under: Color, over: (u8, u8, u8), opacity: u8) -> Color {
    let (ur, ug, ub) = under.to_rgb();
    let a = u16::from(opacity);
    let inv = 255 - a;
    let mix = |u: u8, o: u8| -> u8 {
        u8::try_from((u16::from(u) * inv + u16::from(o) * a) / 255).unwrap_or(u)
    };
    Color::Rgb(mix(ur, over.0), mix(ug, over.1), mix(ub, over.2))
}

/// Draw `ui` into `buffer` within `area`. `parent` is the nearest ancestor hit
/// (for event bubbling); pass `None` at the root.
pub fn render(
    ui: &Ui,
    area: Rect,
    buffer: &mut Buffer,
    layout: &mut Layout,
    parent: Option<usize>,
    enabled: bool,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    // A disabled ancestor disables its whole subtree.
    let enabled = enabled && ui.enabled;
    match ui.visibility() {
        Visibility::Visible => {}
        // Hidden: no drawing/hit, but KEEP its animations ticking (it may still
        // matter). Space is reserved by the parent's measure.
        Visibility::Hidden => {
            mark_animations(ui);
            return;
        }
        // Collapsed: removed entirely (no space via measure/flow filter, no tick).
        Visibility::Collapsed => return,
    }

    // Determine this element's focus index (focus is not inherited).
    let focus_index = if is_focusable(ui) && enabled {
        let index = layout.next_focusable;
        layout.next_focusable = layout.next_focusable.saturating_add(1);
        Some(index)
    } else {
        None
    };
    let focused = focus_index.is_some() && focus_index == layout.focused_index;

    // Record elements that are interactive or addressable (by id/group/focus).
    // Children bubble to this hit if it is recorded, else to our own parent.
    let mut child_parent = parent;
    let record = ui.id.is_some()
        || !ui.groups.is_empty()
        || !ui.handlers.is_empty()
        || !ui.default_handlers.is_empty()
        || focus_index.is_some()
        || ui.selectable
        // A title needs a hit so the hover that shows its tooltip can be detected.
        || ui.title.is_some()
        || matches!(ui.kind, Kind::Scroll { .. })
        // A backdrop records a hit so it becomes the topmost target over its area,
        // absorbing clicks/focus/hover/selection to the (dimmed) content beneath.
        || ui.style.is_some_and(|s| s.backdrop.is_some());
    // This element's own hit index (used to match the hovered element next frame).
    let this_hit_index = record.then_some(layout.hits.len());
    if record {
        // Clamp to >= 0 for hit/content geometry: a negative-margin outset shifts the
        // painted box, but the content never starts before its own bounds here.
        let [inset_top, inset_right, inset_bottom, inset_left] = ui
            .style
            .as_ref()
            .map_or([0; 4], Style::edge_insets)
            .map(|v| u16::try_from(v.max(0)).unwrap_or(0));
        // Text-only selection area: the content rect (box insets removed), never
        // border/padding/margin.
        let selectable = ui.selectable.then(|| Rect {
            x: area.x.saturating_add(inset_left),
            y: area.y.saturating_add(inset_top),
            width: area.width.saturating_sub(inset_left).saturating_sub(inset_right),
            height: area.height.saturating_sub(inset_top).saturating_sub(inset_bottom),
        });
        child_parent = Some(layout.hits.len());
        layout.hits.push(Hit {
            id: ui.id.clone(),
            groups: ui.groups.clone(),
            data: ui.data.clone(),
            title: ui.title.clone(),
            tab_stop: ui.focus.is_tab_stop(),
            backdrop: ui.style.is_some_and(|s| s.backdrop.is_some()),
            autofocus: ui.autofocus,
            // The element occupies the box it was allotted (already resolved by
            // the parent's sizing), so hit-testing uses the full area.
            bounds: area,
            content_inset: (inset_left, inset_top),
            content_size: (
                area.width.saturating_sub(inset_left).saturating_sub(inset_right),
                area.height.saturating_sub(inset_top).saturating_sub(inset_bottom),
            ),
            // A disabled element (or a child of one) fires no handlers.
            handlers: if enabled { ui.handlers.clone() } else { Vec::new() },
            default_handlers: if enabled { ui.default_handlers.clone() } else { Vec::new() },
            focus_index,
            parent,
            scroll: None,
            selectable,
            in_scroll: None,
            image: match &ui.kind {
                Kind::Image { enable_zoom, enable_mouse, .. } => {
                    ui.id.clone().map(|id| ImageHit { id, zoom: *enable_zoom, mouse: *enable_mouse })
                }
                _ => None,
            },
            tab: None,
        });
    }

    // Effective style for this frame's interaction state (hover/focus/disabled).
    // Focus styling / the focus ring only show for KEYBOARD focus (focus-visible);
    // mouse and programmatic focus still focus (caret/typing) but draw nothing.
    let hovered = this_hit_index.is_some() && this_hit_index == layout.hovered_index;
    let show_focus = focused && layout.focus_visible;
    let mut eff = effective_style(ui, show_focus, hovered, enabled);
    // Color transition: when a `color_transition` is set on an element with an id,
    // every color field animates toward the current state's color instead of
    // snapping (channel order matches `engine::COLOR_CHANNELS`).
    if let Some(style) = eff.as_mut()
        && let Some(duration) = style.color_transition
        && let Some(id) = ui.id.as_deref()
    {
        let targets = [style.fg, style.bg, style.border_color, style.shadow_color];
        let [fg, bg, border_color, shadow_color] =
            super::engine::animate_color(id, targets, duration);
        style.fg = fg;
        style.bg = bg;
        style.border_color = border_color;
        style.shadow_color = shadow_color;
    }
    // Focused-visible with no focus colors/style of its own gets the default
    // indicator: a dotted focus outline drawn on the element's perimeter.
    let show_outline = show_focus && enabled && !focus_styled(ui);
    let content_area = apply_box(buffer, area, box_style_for(ui, eff.as_ref()).as_ref(), false);
    let paint = Paint { eff, focused, enabled, reverse: false, child_parent };
    render_widget(ui, content_area, buffer, layout, &paint);
    if show_outline {
        draw_focus_outline(buffer, area);
    }
}

/// The dotted focus-ring color (a theme-neutral blue).
const FOCUS_OUTLINE: Color = Color::Hex("#7aa2f7");

/// Draw a dotted focus ring on the perimeter of `area` (the default keyboard-
/// focus indicator). Elements with some padding/margin have room for it; a very
/// tight element has its edge cells overwritten, so give focusables a little
/// padding.
fn draw_focus_outline(buffer: &mut Buffer, area: Rect) {
    if area.width < 2 || area.height < 2 {
        return;
    }
    let right = area.x.saturating_add(area.width).saturating_sub(1);
    let bottom = area.y.saturating_add(area.height).saturating_sub(1);
    let pen = |buffer: &mut Buffer, x: u16, y: u16, ch: char| {
        if let Some(mut cell) = buffer.get(x, y) {
            cell.ch = ch;
            cell.foreground = FOCUS_OUTLINE;
            buffer.set(x, y, cell);
        }
    };
    let mut x = area.x;
    while x <= right {
        let top = if x == area.x { '┌' } else if x == right { '┐' } else { '┄' };
        let bot = if x == area.x { '└' } else if x == right { '┘' } else { '┄' };
        pen(buffer, x, area.y, top);
        pen(buffer, x, bottom, bot);
        x = x.saturating_add(1);
    }
    let mut y = area.y.saturating_add(1);
    while y < bottom {
        pen(buffer, area.x, y, '┆');
        pen(buffer, right, y, '┆');
        y = y.saturating_add(1);
    }
}

/// A widget's painting context: its resolved (state-applied) style, interaction
/// flags, and the hit index children bubble to.
#[derive(Clone, Copy)]
struct Paint {
    eff: Option<Style>,
    focused: bool,
    enabled: bool,
    reverse: bool,
    child_parent: Option<usize>,
}

/// Render a widget's content into its content area.
fn render_widget(ui: &Ui, content_area: Rect, buffer: &mut Buffer, layout: &mut Layout, paint: &Paint) {
    let Paint { eff, enabled, reverse, child_parent, .. } = *paint;
    match &ui.kind {
        Kind::Text(content) | Kind::Button(content) => {
            let (fg, bg, attrs) = colors(eff.as_ref(), reverse);
            // Unset alignment (`None`) resolves per element: buttons center their
            // label, plain text aligns left.
            let default_align = if matches!(ui.kind, Kind::Button(_)) {
                TextAlign::Center
            } else {
                TextAlign::Left
            };
            let align = eff.and_then(|s| s.text_align).unwrap_or(default_align);
            if let Some(line) =
                ellipsis_line(content, content_area.width, content_area.height, ui.ellipsis)
            {
                // One or more lines, ending with `…` per the element's ellipsis mode.
                draw_wrapped(buffer, content_area, &line, fg, bg, attrs, align);
            } else {
                draw_wrapped(buffer, content_area, content, fg, bg, attrs, align);
            }
        }
        Kind::Input { .. } => render_input(ui, content_area, buffer, layout, paint),
        Kind::Image { source, .. } => {
            let (zoom, pan) = ui
                .id
                .as_deref()
                .map_or((100u16, (0, 0)), super::engine::image_view);
            let fit = eff.as_ref().map_or(ImageFit::default(), |s| s.image_fit);
            draw_image(buffer, content_area, source, fit, zoom, pan);
        }
        Kind::Stack { direction, children } => {
            let justify = eff.as_ref().map_or_else(Justify::default, |s| s.justify);
            let align = eff.as_ref().map_or_else(Align::default, |s| s.align);
            let stack = StackLayout { direction: *direction, justify, align };
            render_children(children, content_area, buffer, layout, child_parent, stack, enabled);
        }
        Kind::Scroll { axis, child } => {
            render_scroll(*axis, child, content_area, buffer, layout, ScrollCtx {
                hit_index: child_parent,
                id: ui.id.clone().unwrap_or_default(),
                enabled,
            });
        }
        Kind::Progress { value, max, marquee } => {
            let (fg, bg, _) = colors(eff.as_ref(), reverse);
            if *marquee {
                draw_marquee(buffer, content_area, fg, bg);
            } else {
                draw_progress(buffer, content_area, *value, *max, fg, bg);
            }
        }
        Kind::Line { horizontal } => {
            let (fg, bg, _) = colors(eff.as_ref(), reverse);
            draw_line(buffer, content_area, *horizontal, fg, bg);
        }
        Kind::Slider { value, max } => {
            let (fg, bg, _) = colors(eff.as_ref(), reverse);
            draw_slider(buffer, content_area, *value, *max, fg, bg);
        }
        Kind::Spinner { style, interval_ms } => {
            let (fg, bg, attrs) = colors(eff.as_ref(), reverse);
            super::engine::mark_animating();
            let frames = style.frames();
            let index = usize::try_from(super::engine::clock_ms() / (*interval_ms).max(1))
                .unwrap_or(0);
            let glyph = frames.get(index % frames.len().max(1)).copied().unwrap_or(' ');
            buffer.write_str(content_area.x, content_area.y, &glyph.to_string(), fg, bg, attrs);
        }
        Kind::Table { headers, rows } => {
            let pen = colors(eff.as_ref(), reverse);
            let border = ui.style.and_then(|s| s.border).unwrap_or(Border::Single);
            // Tables only care whether cells truncate (any mode) or not.
            let ellipsis = ui.ellipsis != Ellipsis::None;
            draw_table(buffer, content_area, headers, rows, border, pen, ellipsis);
        }
        Kind::Markdown { source, dark, code_bg } => {
            let pen = colors(eff.as_ref(), reverse);
            draw_markdown(buffer, content_area, source, *dark, *code_bg, pen);
        }
        Kind::Tabs { .. } => render_tabs(ui, content_area, buffer, layout, paint),
    }
}

/// Render a tab panel: the strip + connected frame, then the active tab's child in
/// the content area. Reads / writes the strip's scroll position and records its
/// hits (see [`draw_tabs`]).
fn render_tabs(ui: &Ui, content_area: Rect, buffer: &mut Buffer, layout: &mut Layout, paint: &Paint) {
    let Kind::Tabs { titles, active, tab_type, scroll_key, children } = &ui.kind else {
        return;
    };
    let Paint { eff, reverse, enabled, child_parent, .. } = *paint;
    let (fg, bg, attrs) = colors(eff.as_ref(), reverse);
    let line = eff.and_then(|s| s.border_color).unwrap_or(fg);
    let strip = TabStripArgs {
        titles,
        active: *active,
        tab_type: *tab_type,
        skip: usize::from(super::engine::scroll_offset(scroll_key).0),
        active_changed: super::engine::tab_active_changed(scroll_key, *active),
    };
    let out = draw_tabs(buffer, content_area, &strip, (fg, bg, attrs, line));
    // Persist the scroll position (it may have moved to keep the active tab in view).
    super::engine::set_scroll_offset(scroll_key, (u16::try_from(out.skip).unwrap_or(u16::MAX), 0));
    if enabled {
        let max_skip = u16::try_from(titles.len().saturating_sub(1)).unwrap_or(u16::MAX);
        record_tab_hits(layout, child_parent, out.regions, content_area, scroll_key, max_skip);
    }
    if let Some(child) = children.get(*active) {
        render(child, out.content, buffer, layout, child_parent, enabled);
    }
}

/// What [`draw_tabs`] produced: the content rect (where the active child renders),
/// the clickable regions, whether more tabs are hidden past the window (scrollable),
/// and the effective scroll `skip` after keeping the active tab in view.
struct TabRender {
    content: Rect,
    regions: Vec<(TabRegion, usize, Rect, bool)>,
    skip: usize,
}

/// The tab-strip inputs [`draw_tabs`] needs (bundled to keep its arg count down).
#[derive(Clone, Copy)]
struct TabStripArgs<'a> {
    titles: &'a [String],
    active: usize,
    tab_type: TabType,
    /// The stored scroll position (leading tabs to hide).
    skip: usize,
    /// Whether the active tab changed since the last render: only then is it
    /// scrolled into view, so manual wheel scrolling is not fought every frame.
    active_changed: bool,
}

/// Draw a browser-style tab strip and connected content frame into `area`. The
/// strip is two rows (tab tops, then titles); its baseline is the content frame's
/// top border, with a gap punched under the active tab so it merges into the
/// content. Only tabs from `skip` on are shown (the strip scrolls when they
/// overflow); the active tab is always kept in view.
fn draw_tabs(
    buffer: &mut Buffer,
    area: Rect,
    args: &TabStripArgs,
    pen: (Color, Color, u8, Color),
) -> TabRender {
    let TabStripArgs { titles, active, tab_type, skip, active_changed } = *args;
    let (fg, bg, attrs, line) = pen;
    let mut regions: Vec<(TabRegion, usize, Rect, bool)> = Vec::new();
    // Need the two strip rows plus a framed content area (top border + >=1 row + bottom).
    if area.width < 4 || area.height < 5 {
        return TabRender { content: area, regions, skip };
    }
    let right = area.x.saturating_add(area.width).saturating_sub(1);
    let bottom = area.y.saturating_add(area.height).saturating_sub(1);
    let (top, title_row, base) = (area.y, area.y.saturating_add(1), area.y.saturating_add(2));
    let put = |buffer: &mut Buffer, x: u16, y: u16, ch: char, color: Color| {
        buffer.set(x, y, Cell { ch, foreground: color, background: bg, attributes: 0 });
    };

    // Scroll position (whole tabs), clamped to a valid start. The wheel moves it
    // freely; only when the active tab falls off the RIGHT of the window do we
    // scroll it into view (scrolling it off the LEFT by hand stays allowed).
    let (skip, xs, items) =
        resolve_window(titles, tab_type, area.x, right, (active, skip, active_changed));
    // Whether tabs are hidden past the left / right of the window (for `‹ ›` hints).
    let more_left = skip > 0;
    let last_shown = items.iter().rev().find(|it| !it.is_add).map(|it| it.index);
    let more_right = last_shown.is_some_and(|idx| idx.saturating_add(1) < titles.len());
    let last = xs.last().copied().unwrap_or(area.x);
    let dynamic = tab_type == TabType::Dynamic;
    // The active tab's divider columns, if it is within the visible window.
    let mut la_ra = None;
    // Mouse cell, to highlight the hovered tab.
    let (px, py) = super::engine::last_mouse();

    // Tab tops (`╭` then `╮` at every divider) and the title row.
    for (i, item) in items.iter().enumerate() {
        let l = xs.get(i).copied().unwrap_or(area.x);
        let r = xs.get(i + 1).copied().unwrap_or(last);
        for x in l..=r {
            put(buffer, x, top, '─', line);
        }
        put(buffer, l, top, if i == 0 { '╭' } else { '╮' }, line);
        put(buffer, r, top, '╮', line);
        put(buffer, l, title_row, '│', line);
        put(buffer, r, title_row, '│', line);
        let active_here = !item.is_add && item.index == active;
        if active_here {
            la_ra = Some((l, r));
        }
        // Highlight the tab under the mouse (brighter than the dim inactive grey).
        let hovered = px >= l && px <= r && (py == top || py == title_row);
        let text_color = if active_here {
            fg
        } else if hovered {
            Color::Hex("#c0caf5")
        } else {
            Color::Hex("#808080")
        };
        let text_attrs = if active_here { attrs } else { 0 };
        buffer.write_str(l.saturating_add(1), title_row, &item.label, text_color, bg, text_attrs);

        // Clickable regions: the whole tab (rows top..title_row), plus a close cell
        // and (for the `+`) an add region.
        let strip = Rect { x: l, y: top, width: r.saturating_sub(l).saturating_add(1), height: 2 };
        if item.is_add {
            regions.push((TabRegion::Add, 0, strip, false));
        } else {
            regions.push((TabRegion::Tab, item.index, strip, dynamic));
            if dynamic {
                // The `✕` sits near the right end (" … ✕ "); make its click target the
                // last few interior cells so it is easy to hit.
                let cw = r.saturating_sub(l).min(3);
                regions.push((
                    TabRegion::Close,
                    item.index,
                    Rect { x: r.saturating_sub(cw), y: title_row, width: cw, height: 1 },
                    false,
                ));
            }
        }
    }

    // Scroll hints: `‹` / `›` at the strip edges when tabs are hidden either side.
    if more_left {
        put(buffer, area.x, title_row, '‹', line);
    }
    if more_right {
        put(buffer, right, title_row, '›', line);
    }

    // Baseline = content frame top border, with a gap under the active tab.
    for c in area.x..=right {
        put(buffer, c, base, baseline_glyph(c, area.x, right, la_ra, &xs), line);
    }

    // Frame sides and bottom.
    for y in base.saturating_add(1)..bottom {
        put(buffer, area.x, y, '│', line);
        put(buffer, right, y, '│', line);
    }
    for x in area.x..=right {
        put(buffer, x, bottom, '─', line);
    }
    put(buffer, area.x, bottom, '╰', line);
    put(buffer, right, bottom, '╯', line);

    let content = Rect {
        x: area.x.saturating_add(1),
        y: base.saturating_add(1),
        width: area.width.saturating_sub(2),
        height: bottom.saturating_sub(base).saturating_sub(1),
    };
    TabRender { content, regions, skip }
}

/// The glyph for column `c` of the tab strip's baseline (the content frame's top
/// border): a gap under the active tab (`la_ra` = its divider columns), arcs where
/// the active tab merges, `┴` at inactive dividers, and `╭`/`╮` frame corners.
fn baseline_glyph(c: u16, area_x: u16, right: u16, la_ra: Option<(u16, u16)>, xs: &[u16]) -> char {
    let is_divider = xs.contains(&c) && c != area_x && c != right;
    if let Some((l, r)) = la_ra {
        if c > l && c < r {
            ' '
        } else if c == l {
            if c == area_x { '│' } else { '╯' }
        } else if c == r {
            if c == right { '│' } else { '╰' }
        } else if c == area_x {
            '╭'
        } else if c == right {
            '╮'
        } else if is_divider {
            '┴'
        } else {
            '─'
        }
    } else if c == area_x {
        '╭'
    } else if c == right {
        '╮'
    } else if is_divider {
        '┴'
    } else {
        '─'
    }
}

/// Resolve the tab strip's scroll window: clamp the stored `skip` and, only when
/// the active tab just changed (`state = (active, skip, active_changed)`), scroll it
/// into view. Returns the effective skip and the laid-out visible tabs.
fn resolve_window(
    titles: &[String],
    tab_type: TabType,
    area_x: u16,
    right: u16,
    state: (usize, usize, bool),
) -> (usize, Vec<u16>, Vec<StripItem>) {
    let (active, skip, active_changed) = state;
    let mut skip = skip.min(titles.len().saturating_sub(1));
    let (mut xs, mut items, _) = lay_out_tabs(titles, tab_type, area_x, right, skip);
    let visible = |items: &[StripItem]| items.iter().any(|it| !it.is_add && it.index == active);
    if active_changed && active < titles.len() {
        if active < skip {
            // Off the left: bring it to the front of the window.
            skip = active;
            let relaid = lay_out_tabs(titles, tab_type, area_x, right, skip);
            (xs, items) = (relaid.0, relaid.1);
        } else {
            // Off the right: scroll RIGHT the minimum needed so it is the last
            // visible tab (keeping as many preceding tabs on screen as fit), rather
            // than jumping it to the front.
            while skip < active && !visible(&items) {
                skip = skip.saturating_add(1);
                let relaid = lay_out_tabs(titles, tab_type, area_x, right, skip);
                (xs, items) = (relaid.0, relaid.1);
            }
        }
    }
    (skip, xs, items)
}

/// One visible item in the tab strip: its padded label, its real tab index, and
/// whether it is the `+` add control.
struct StripItem {
    label: String,
    index: usize,
    is_add: bool,
}

/// Lay out the visible tabs starting at `skip`: the divider columns
/// (`xs[i]..xs[i+1]` is item i) and the items (real indices), plus a `+` item when
/// dynamic. Returns `more = true` when tabs past the window were dropped (so the
/// strip is scrollable). Tabs that would overflow `right` are not laid out.
fn lay_out_tabs(
    titles: &[String],
    tab_type: TabType,
    x: u16,
    right: u16,
    skip: usize,
) -> (Vec<u16>, Vec<StripItem>, bool) {
    let mut xs: Vec<u16> = vec![x];
    let mut items: Vec<StripItem> = Vec::new();
    let mut cx = x;
    let mut more = false;
    for (index, title) in titles.iter().enumerate().skip(skip) {
        let label = if tab_type == TabType::Dynamic {
            format!(" {title} ✕ ")
        } else {
            format!(" {title} ")
        };
        let next = cx.saturating_add(text_width(&label)).saturating_add(1);
        if next >= right {
            more = true;
            break;
        }
        items.push(StripItem { label, index, is_add: false });
        xs.push(next);
        cx = next;
    }
    if tab_type == TabType::Dynamic && !more {
        let next = cx.saturating_add(4);
        if next < right {
            items.push(StripItem { label: " + ".to_owned(), index: 0, is_add: true });
            xs.push(next);
        }
    }
    (xs, items, more)
}

/// Record all of a tab strip's hits: a scroll hit under the whole strip (so the
/// wheel scrolls it), then one hit per clickable region hung under it (so their tab
/// events bubble up through it to the panel).
fn record_tab_hits(
    layout: &mut Layout,
    child_parent: Option<usize>,
    regions: Vec<(TabRegion, usize, Rect, bool)>,
    content_area: Rect,
    scroll_key: &str,
    max_skip: u16,
) {
    let strip =
        Rect { x: content_area.x, y: content_area.y, width: content_area.width, height: 2 };
    let parent = Some(push_strip_hit(layout, child_parent, strip, scroll_key.to_owned(), max_skip));
    for (region, index, bounds, draggable) in regions {
        push_tab_hit(layout, parent, bounds, TabHit { region, index, draggable });
    }
}

/// Record the tab strip's scroll hit (so the mouse wheel scrolls the strip by whole
/// tabs). Returns its index, which the per-region hits use as their parent so tab
/// events still bubble up through it to the panel.
fn push_strip_hit(
    layout: &mut Layout,
    parent: Option<usize>,
    bounds: Rect,
    id: String,
    max_skip: u16,
) -> usize {
    let index = layout.hits.len();
    layout.hits.push(Hit {
        id: None,
        groups: Vec::new(),
        data: None,
        title: None,
        tab_stop: false,
        backdrop: false,
        autofocus: false,
        bounds,
        content_inset: (0, 0),
        content_size: (bounds.width, bounds.height),
        handlers: Vec::new(),
        default_handlers: Vec::new(),
        focus_index: None,
        parent,
        scroll: Some(ScrollTarget {
            id,
            max: (max_skip, 0),
            view: (bounds.width, bounds.height),
            content: (bounds.width.saturating_add(max_skip), bounds.height),
            bars: (false, false),
            keys: false,
        }),
        selectable: None,
        in_scroll: None,
        image: None,
        tab: None,
    });
    index
}

/// Record a bare hit for a tab-strip region (no handlers of its own; the tab event
/// bubbles to `parent`, the tab panel, where the developer's handler lives).
fn push_tab_hit(layout: &mut Layout, parent: Option<usize>, bounds: Rect, tab: TabHit) {
    layout.hits.push(Hit {
        id: None,
        groups: Vec::new(),
        data: None,
        title: None,
        tab_stop: false,
        backdrop: false,
        autofocus: false,
        bounds,
        content_inset: (0, 0),
        content_size: (bounds.width, bounds.height),
        handlers: Vec::new(),
        default_handlers: Vec::new(),
        focus_index: None,
        parent,
        scroll: None,
        selectable: None,
        in_scroll: None,
        image: None,
        tab: Some(tab),
    });
}

/// `a * b / c` in u32, clamped to u16 (`0` if `c == 0`).
fn mul_div(a: u16, b: u16, c: u16) -> u16 {
    if c == 0 {
        return 0;
    }
    u16::try_from(u32::from(a) * u32::from(b) / u32::from(c)).unwrap_or(u16::MAX)
}

/// Clamp a signed coordinate into `u16`.
fn clamp_u16(value: i32) -> u16 {
    u16::try_from(value.clamp(0, i32::from(u16::MAX))).unwrap_or(0)
}

/// Render a scroll panel: clip its single child to a viewport, offset by the
/// stored scroll position, and draw scrollbars only for axes that overflow (each
/// bar steals one cell from the content, computed in two passes).
/// The scroll-panel context threaded into `render_scroll` (bundled to keep the
/// argument count down): the panel's hit index, its id key, and whether it is
/// enabled.
struct ScrollCtx {
    hit_index: Option<usize>,
    id: String,
    enabled: bool,
}

fn render_scroll(
    axis: ScrollAxis,
    child: &Ui,
    area: Rect,
    buffer: &mut Buffer,
    layout: &mut Layout,
    ctx: ScrollCtx,
) {
    let ScrollCtx { hit_index, id, enabled } = ctx;
    if area.width == 0 || area.height == 0 {
        return;
    }
    let (content_w, mut content_h) = measure(child);
    // When the child can't scroll horizontally it is laid out at the viewport
    // width, so its height reflows to that width (text/markdown wrap). Measure at
    // the full width first, then, if that overflows and a vertical bar is needed,
    // remeasure at the slightly narrower width the bar leaves.
    if !axis.scrolls_x() {
        content_h = height_for_width(child, area.width);
        if axis.scrolls_y() && content_h > area.height {
            content_h = height_for_width(child, area.width.saturating_sub(1));
        }
    }

    let mut vbar = axis.scrolls_y() && content_h > area.height;
    let mut hbar = axis.scrolls_x() && content_w > area.width;
    let avail_w = area.width.saturating_sub(u16::from(vbar));
    let avail_h = area.height.saturating_sub(u16::from(hbar));
    if axis.scrolls_x() {
        hbar = content_w > avail_w;
    }
    if axis.scrolls_y() {
        vbar = content_h > avail_h;
    }
    let view_w = area.width.saturating_sub(u16::from(vbar));
    let view_h = area.height.saturating_sub(u16::from(hbar));
    if view_w == 0 || view_h == 0 {
        return;
    }

    let child_w = if axis.scrolls_x() { content_w.max(view_w) } else { view_w };
    let child_h = if axis.scrolls_y() { content_h.max(view_h) } else { view_h };
    let max = (child_w.saturating_sub(view_w), child_h.saturating_sub(view_h));

    let (mut off_x, mut off_y) = super::engine::scroll_offset(&id);
    off_x = off_x.min(max.0);
    off_y = off_y.min(max.1);
    super::engine::set_scroll_offset(&id, (off_x, off_y));

    if let Some(index) = hit_index
        && let Some(hit) = layout.hits.get_mut(index)
    {
        hit.scroll = Some(ScrollTarget {
            id: id.clone(),
            max,
            view: (view_w, view_h),
            content: (child_w, child_h),
            bars: (hbar, vbar),
            keys: true,
        });
    }

    // Render the child into its own buffer at natural size (no negative origin),
    // sharing the layout so hits and focus order keep accumulating.
    let start = layout.hits.len();
    let mut temp = Buffer::new(child_w, child_h);
    render(child, Rect { x: 0, y: 0, width: child_w, height: child_h }, &mut temp, layout, hit_index, enabled);

    let mut row = 0;
    while row < view_h {
        let mut col = 0;
        while col < view_w {
            if let Some(cell) = temp.get(off_x.saturating_add(col), off_y.saturating_add(row)) {
                buffer.set(area.x.saturating_add(col), area.y.saturating_add(row), cell);
            }
            col = col.saturating_add(1);
        }
        row = row.saturating_add(1);
    }

    // Record each child hit's CONTENT-space rect (its current bounds, still in the
    // temp buffer's coordinate space) against this panel, for scroll-to-focused.
    // Only the nearest enclosing panel is recorded (inner panels set it first).
    for hit in layout.hits.iter_mut().skip(start) {
        if hit.in_scroll.is_none() {
            hit.in_scroll = Some((id.clone(), hit.bounds));
        }
    }

    translate_hits(layout, start, area, (view_w, view_h), (off_x, off_y));

    if vbar {
        draw_vscrollbar(buffer, area.x.saturating_add(view_w), area.y, view_h, off_y, max.1, child_h);
    }
    if hbar {
        draw_hscrollbar(buffer, area.x, area.y.saturating_add(view_h), view_w, off_x, max.0, child_w);
    }
}

/// Shift the child's hits (added since `start`) from the child buffer's space
/// into the viewport, clipping any part scrolled out of view.
fn translate_hits(
    layout: &mut Layout,
    start: usize,
    area: Rect,
    view: (u16, u16),
    off: (u16, u16),
) {
    let vx0 = i32::from(area.x);
    let vy0 = i32::from(area.y);
    let vx1 = vx0 + i32::from(view.0);
    let vy1 = vy0 + i32::from(view.1);
    let dx = i32::from(area.x) - i32::from(off.0);
    let dy = i32::from(area.y) - i32::from(off.1);
    // Translate a content-space rect into the (clipped) on-screen viewport.
    let translate = |rect: Rect| {
        let rx = i32::from(rect.x) + dx;
        let ry = i32::from(rect.y) + dy;
        let x0 = rx.max(vx0);
        let y0 = ry.max(vy0);
        let x1 = (rx + i32::from(rect.width)).min(vx1);
        let y1 = (ry + i32::from(rect.height)).min(vy1);
        if x1 <= x0 || y1 <= y0 {
            Rect { x: 0, y: 0, width: 0, height: 0 }
        } else {
            Rect { x: clamp_u16(x0), y: clamp_u16(y0), width: clamp_u16(x1 - x0), height: clamp_u16(y1 - y0) }
        }
    };
    for hit in layout.hits.iter_mut().skip(start) {
        hit.bounds = translate(hit.bounds);
        // The selectable (text) rect must move with the content too, or hit-testing
        // and the selection highlight land on the wrong rows after scrolling.
        hit.selectable = hit.selectable.map(translate);
    }
}

/// Draw a vertical scrollbar (track + proportional thumb) in column `x`.
fn draw_vscrollbar(buffer: &mut Buffer, x: u16, y: u16, height: u16, off: u16, max: u16, content: u16) {
    let thumb_len = mul_div(height, height, content).max(1).min(height);
    let thumb_pos = mul_div(height.saturating_sub(thumb_len), off, max);
    let mut row = 0;
    while row < height {
        let on_thumb = row >= thumb_pos && row < thumb_pos.saturating_add(thumb_len);
        let ch = if on_thumb { '█' } else { '░' };
        buffer.set(x, y.saturating_add(row), Cell {
            ch,
            foreground: Color::Default,
            background: Color::Default,
            attributes: 0,
        });
        row = row.saturating_add(1);
    }
}

/// Draw a horizontal scrollbar (track + proportional thumb) in row `y`.
fn draw_hscrollbar(buffer: &mut Buffer, x: u16, y: u16, width: u16, off: u16, max: u16, content: u16) {
    let thumb_len = mul_div(width, width, content).max(1).min(width);
    let thumb_pos = mul_div(width.saturating_sub(thumb_len), off, max);
    let mut col = 0;
    while col < width {
        let on_thumb = col >= thumb_pos && col < thumb_pos.saturating_add(thumb_len);
        let ch = if on_thumb { '█' } else { '─' };
        buffer.set(x.saturating_add(col), y, Cell {
            ch,
            foreground: Color::Default,
            background: Color::Default,
            attributes: 0,
        });
        col = col.saturating_add(1);
    }
}

/// `available * percent / 100`, saturating.
fn percent_of(available: u16, percent: u16) -> u16 {
    u16::try_from(u32::from(available) * u32::from(percent) / 100).unwrap_or(available)
}

/// Resolve a single non-fill unit to a concrete size; `Fill` returns `None`.
fn fixed_size(unit: Unit, natural: u16, available: u16) -> Option<u16> {
    match unit {
        Unit::Ch(n) => Some(n),
        Unit::Percent(p) => Some(percent_of(available, p)),
        Unit::MatchContent => Some(natural),
        Unit::Fill => None,
    }
}

/// Distribute `available` cells among children along the main axis given their
/// `units` and natural sizes. `Fill` children split the leftover evenly, with any
/// odd remainder given to the earliest fills (tolerance absorption).
fn resolve_main(units: &[Unit], naturals: &[u16], available: u16) -> Vec<u16> {
    let bases: Vec<Option<u16>> = units
        .iter()
        .zip(naturals)
        .map(|(&unit, &natural)| fixed_size(unit, natural, available))
        .collect();
    let used = bases.iter().flatten().copied().fold(0u16, u16::saturating_add);
    let fills = u16::try_from(bases.iter().filter(|base| base.is_none()).count()).unwrap_or(u16::MAX);
    let remaining = available.saturating_sub(used);
    let share = remaining.checked_div(fills).unwrap_or(0);
    let mut extra = remaining.checked_rem(fills).unwrap_or(0);
    bases
        .into_iter()
        .map(|base| {
            base.unwrap_or_else(|| {
                let bonus = u16::from(extra > 0);
                extra = extra.saturating_sub(1);
                share.saturating_add(bonus)
            })
        })
        .collect()
}

/// The element's explicit width unit (from its style), if any.
fn width_of(ui: &Ui) -> Option<Unit> {
    ui.style.and_then(|style| style.width)
}

/// The element's explicit height unit (from its style), if any.
fn height_of(ui: &Ui) -> Option<Unit> {
    ui.style.and_then(|style| style.height)
}

/// The element's out-of-flow position (from its style), if any.
fn position_of(ui: &Ui) -> Option<(super::offset::Offset, super::offset::Offset)> {
    ui.style.and_then(|style| style.position)
}

/// Clamp a resolved axis `size` to the element's min/max for that axis (resolved
/// against `available`; `Fill` min/max is ignored). Max is applied before min so
/// an explicit min always wins.
fn clamp_axis(size: u16, ui: &Ui, is_width: bool, available: u16) -> u16 {
    let Some(style) = ui.style else {
        return size;
    };
    let (min_unit, max_unit) = if is_width {
        (style.min_width, style.max_width)
    } else {
        (style.min_height, style.max_height)
    };
    let mut result = size;
    if let Some(max) = max_unit.and_then(|unit| fixed_size(unit, size, available)) {
        result = result.min(max);
    }
    if let Some(min) = min_unit.and_then(|unit| fixed_size(unit, size, available)) {
        result = result.max(min);
    }
    result
}

/// The element's layer / stacking order (from its style; `0` = no layer, in flow).
fn z_of(ui: &Ui) -> u16 {
    ui.style.map_or(0, |style| style.z_index)
}

/// Whether the element is on its own layer (out of flow): `z_index != 0`.
fn is_layered(ui: &Ui) -> bool {
    z_of(ui) != 0
}

/// The height unit used for LAYOUT. A single-line input IGNORES any style height
/// (only a multiline input honours height), so it falls back to its natural size
/// (one text row plus box overhead); every other element uses its explicit height.
fn height_unit_of(ui: &Ui) -> Option<Unit> {
    if matches!(ui.kind, Kind::Input { multiline: false, .. }) {
        return None;
    }
    height_of(ui)
}

/// Resolve an element's size on one axis. Explicit units win; otherwise `auto`:
/// a flex main axis hugs content; elements that naturally span an axis (stacks,
/// scroll panels, progress bars, sliders, the matching line) fill it; everything
/// else hugs its content.
fn resolve_unit(explicit: Option<Unit>, kind: &Kind, is_width: bool, flex_main: bool) -> Unit {
    if let Some(unit) = explicit {
        return unit;
    }
    if flex_main {
        return Unit::MatchContent;
    }
    let fills = if is_width {
        matches!(
            kind,
            Kind::Stack { .. }
                | Kind::Scroll { .. }
                | Kind::Tabs { .. }
                | Kind::Image { .. }
                | Kind::Progress { .. }
                | Kind::Slider { .. }
                | Kind::Line { horizontal: true }
        )
    } else {
        matches!(
            kind,
            Kind::Scroll { .. } | Kind::Tabs { .. } | Kind::Image { .. } | Kind::Line { horizontal: false }
        )
    };
    if fills { Unit::Fill } else { Unit::MatchContent }
}

/// The leading offset and inter-child gap that a `justify` produces from `free`
/// leftover main-axis space across `count` children.
fn justify_spacing(justify: Justify, free: u16, count: u16) -> (u16, u16) {
    match justify {
        Justify::Start => (0, 0),
        Justify::End => (free, 0),
        Justify::Center => (free / 2, 0),
        Justify::SpaceBetween => (0, free.checked_div(count.saturating_sub(1)).unwrap_or(0)),
        Justify::SpaceAround => {
            let gap = free.checked_div(count).unwrap_or(0);
            (gap / 2, gap)
        }
        Justify::SpaceEvenly => {
            let gap = free.checked_div(count.saturating_add(1)).unwrap_or(0);
            (gap, gap)
        }
    }
}

/// The natural height an element needs when laid out at outer width `outer_w`,
/// accounting for text wrapping and horizontal flex-wrap. Used for the auto
/// (`MatchContent`) height of wrapping content; explicit heights ignore this.
fn height_for_width(ui: &Ui, outer_w: u16) -> u16 {
    if ui.visibility() == Visibility::Collapsed {
        return 0;
    }
    let (h_overhead, v_overhead) = overhead(ui.style.as_ref());
    let content_w = outer_w.saturating_sub(h_overhead);
    let content_h = match &ui.kind {
        Kind::Text(content) | Kind::Button(content) => {
            let wrapped = wrap_text(content, content_w).len();
            // Ellipsis caps the height: single-line modes to 1, `Lines(n)` to n.
            // `Fit`/`None` hug the full wrapped height (an external constraint - a
            // Fill/percent height or max_height - is what makes `Fit` truncate).
            let lines = match ui.ellipsis {
                Ellipsis::None | Ellipsis::Fit => wrapped,
                Ellipsis::Lines(n) => wrapped.min(usize::from(n).max(1)),
                _ => 1,
            };
            u16::try_from(lines).unwrap_or(u16::MAX)
        }
        Kind::Stack { direction: Direction::Vertical, children } => children
            .iter()
            .filter(|c| !is_layered(c) && c.visibility() != Visibility::Collapsed)
            .map(|c| height_for_width(c, child_cross(c, content_w)))
            .fold(0u16, u16::saturating_add),
        Kind::Stack { direction: Direction::Horizontal, children } => {
            hwrap_height(children, content_w)
        }
        Kind::Markdown { source, .. } => md_height_for_width(source, content_w),
        // A tab panel: the strip (2 rows) + frame (top + bottom = 2) + the active
        // child reflowed to the inner width.
        Kind::Tabs { children, active, .. } => {
            let inner = children
                .get(*active)
                .map_or(0, |c| height_for_width(c, content_w.saturating_sub(2)));
            inner.saturating_add(4)
        }
        // A multiline input wraps to the width; a single-line one is always 1.
        Kind::Input { value, multiline: true, .. } => {
            u16::try_from(input_lines(value, content_w).len()).unwrap_or(u16::MAX)
        }
        Kind::Input { multiline: false, .. } => 1,
        // Other kinds do not reflow vertically; fall back to their intrinsic height.
        _ => measure(ui).1.saturating_sub(v_overhead),
    };
    content_h.saturating_add(v_overhead)
}

/// The outer width a child gets on the cross axis of a width-`avail` vertical
/// stack (mirrors `render_children`'s cross sizing, minus alignment).
fn child_cross(child: &Ui, avail: u16) -> u16 {
    let natural = measure(child).0;
    let unit = resolve_unit(width_of(child), &child.kind, true, false);
    fixed_size(unit, natural, avail).unwrap_or(avail).min(avail)
}

/// Total height of a horizontal stack's children flex-wrapped into rows within
/// width `avail` (each row as tall as its tallest child).
fn hwrap_height(children: &[Ui], avail: u16) -> u16 {
    let flow = children
        .iter()
        .filter(|c| !is_layered(c) && c.visibility() != Visibility::Collapsed);
    let mut total = 0u16;
    let mut row_w = 0u16;
    let mut row_h = 0u16;
    for child in flow {
        let w = measure(child).0.min(avail);
        if row_w > 0 && row_w.saturating_add(w) > avail {
            total = total.saturating_add(row_h);
            row_w = 0;
            row_h = 0;
        }
        row_h = row_h.max(height_for_width(child, w));
        row_w = row_w.saturating_add(w);
    }
    total.saturating_add(row_h)
}

/// A stack's layout configuration (direction + flex distribution/alignment).
#[derive(Clone, Copy)]
struct StackLayout {
    direction: Direction,
    justify: Justify,
    align: Align,
}

/// Lay out a stack's children in `area`, applying `justify` (main-axis
/// distribution) and `align` (cross-axis placement).
fn render_children(
    children: &[Ui],
    area: Rect,
    buffer: &mut Buffer,
    layout: &mut Layout,
    parent: Option<usize>,
    stack: StackLayout,
    enabled: bool,
) {
    let StackLayout { direction, justify, align } = stack;
    let vertical = direction == Direction::Vertical;
    let main_avail = if vertical { area.height } else { area.width };
    let cross_avail = if vertical { area.width } else { area.height };
    let flex = justify != Justify::Start;

    // Positioned children leave the flow (painted later); collapsed children are
    // removed entirely. Hidden children stay (they keep their space).
    let flow: Vec<&Ui> = children
        .iter()
        .filter(|c| !is_layered(c) && c.visibility() != Visibility::Collapsed)
        .collect();
    let measures: Vec<(u16, u16)> = flow.iter().map(|&c| measure(c)).collect();

    let main_units: Vec<Unit> = flow
        .iter()
        .map(|&c| {
            let explicit = if vertical { height_unit_of(c) } else { width_of(c) };
            resolve_unit(explicit, &c.kind, !vertical, flex)
        })
        .collect();

    // A horizontal row that overflows its width flex-wraps its children onto more
    // rows (like CSS `flex-wrap`), instead of overflowing off the edge. Only
    // NON-`Fill` children count toward the overflow: a `Fill` child is elastic and
    // shrinks to the leftover space, so its wide natural content must never force a
    // wrap (else a wide message would push the whole chat column onto a new row).
    if !vertical {
        let total: u16 = main_units
            .iter()
            .zip(&measures)
            .map(|(&unit, &(w, _))| {
                if matches!(unit, Unit::Fill) { 0 } else { fixed_size(unit, w, main_avail).unwrap_or(w) }
            })
            .fold(0, u16::saturating_add);
        if total > area.width {
            render_hwrap(&flow, area, buffer, layout, parent, enabled);
            render_positioned_children(children, area, layout, parent, enabled);
            return;
        }
    }
    // On a vertical stack the main axis is height, which for wrapping content
    // depends on the child's cross (width); compute it via height-for-width.
    let main_naturals: Vec<u16> = flow
        .iter()
        .zip(&measures)
        .map(|(&c, &(w, _))| {
            if vertical {
                height_for_width(c, child_cross(c, cross_avail))
            } else {
                w
            }
        })
        .collect();
    let main_sizes = resolve_main(&main_units, &main_naturals, main_avail);
    // Clamp each child's main size to its min/max on that axis.
    let main_sizes: Vec<u16> = main_sizes
        .iter()
        .zip(&flow)
        .map(|(&size, &child)| clamp_axis(size, child, !vertical, main_avail))
        .collect();

    let used: u16 = main_sizes.iter().copied().fold(0, u16::saturating_add);
    let count = u16::try_from(flow.len()).unwrap_or(u16::MAX);
    let (leading, gap) = justify_spacing(justify, main_avail.saturating_sub(used), count);

    let mut cursor = (if vertical { area.y } else { area.x }).saturating_add(leading);
    let end = (if vertical { area.y } else { area.x }).saturating_add(main_avail);
    for ((&child, &main), &(natural_w, natural_h)) in
        flow.iter().zip(&main_sizes).zip(&measures)
    {
        if cursor >= end {
            break;
        }
        let main = main.min(end - cursor);
        let cross_explicit = if vertical { width_of(child) } else { height_unit_of(child) };
        let cross_natural = if vertical { natural_w } else { natural_h };
        let cross = if align == Align::Stretch {
            cross_avail
        } else {
            let unit = resolve_unit(cross_explicit, &child.kind, vertical, false);
            fixed_size(unit, cross_natural, cross_avail).unwrap_or(cross_avail).min(cross_avail)
        };
        let cross = clamp_axis(cross, child, vertical, cross_avail);
        let cross_off = match align {
            Align::Start | Align::Stretch => 0,
            Align::Center => cross_avail.saturating_sub(cross) / 2,
            Align::End => cross_avail.saturating_sub(cross),
        };
        let child_area = if vertical {
            Rect { x: area.x.saturating_add(cross_off), y: cursor, width: cross, height: main }
        } else {
            Rect { x: cursor, y: area.y.saturating_add(cross_off), width: main, height: cross }
        };
        render(child, child_area, buffer, layout, parent, enabled);
        cursor = cursor.saturating_add(main).saturating_add(gap);
    }

    render_positioned_children(children, area, layout, parent, enabled);
}

/// Render every out-of-flow (positioned) child of a stack over `area`.
fn render_positioned_children(
    children: &[Ui],
    area: Rect,
    layout: &mut Layout,
    parent: Option<usize>,
    enabled: bool,
) {
    // Defer each positioned child to the top layer; `flush_overlays` paints the
    // whole set globally z-sorted, so ordering here does not matter.
    for child in children
        .iter()
        .filter(|c| is_layered(c) && c.visibility() != Visibility::Collapsed)
    {
        render_positioned(child, area, layout, parent, enabled);
    }
}

/// Lay out a horizontal stack's children with flex-wrap: pack left-to-right,
/// starting a new row when the next child would overflow the width. Each row is
/// as tall as its tallest child; rows past the bottom edge are clipped.
fn render_hwrap(
    flow: &[&Ui],
    area: Rect,
    buffer: &mut Buffer,
    layout: &mut Layout,
    parent: Option<usize>,
    enabled: bool,
) {
    let bottom = area.y.saturating_add(area.height);
    let right = area.x.saturating_add(area.width);
    let mut x = area.x;
    let mut y = area.y;
    let mut row_h = 0u16;
    for &child in flow {
        let w = measure(child).0.min(area.width);
        // Wrap to the next row when this child would overflow the current one.
        if x > area.x && x.saturating_add(w) > right {
            y = y.saturating_add(row_h);
            x = area.x;
            row_h = 0;
        }
        if y >= bottom {
            break;
        }
        let h = height_for_width(child, w).min(bottom.saturating_sub(y));
        let child_area = Rect { x, y, width: w, height: h };
        render(child, child_area, buffer, layout, parent, enabled);
        row_h = row_h.max(h);
        x = x.saturating_add(w);
    }
}

/// Render a layered (out-of-flow) child. Without a `position` ("absolute") the origin
/// is `area`'s top-left (the parent's content corner) and it is moved only by its
/// `margin`. With a `position` ("fixed") the origin is the whole SCREEN's top-left and
/// the offset resolves against the screen size, independent of the parent. `margin`
/// also applies in both cases (the box model insets the element within its area), so
/// with a `position` it shifts the element further on top of that offset.
fn render_positioned(
    child: &Ui,
    area: Rect,
    layout: &mut Layout,
    parent: Option<usize>,
    enabled: bool,
) {
    // "fixed" (position set) is screen-relative; "absolute" (no position) is parent-relative.
    let origin = if position_of(child).is_some() { layout.screen } else { area };
    let (dx, dy) = position_of(child)
        .map_or((0, 0), |(ox, oy)| (ox.resolve(origin.width), oy.resolve(origin.height)));
    let (natural_w, natural_h) = measure(child);
    let width_unit = resolve_unit(width_of(child), &child.kind, true, false);
    let height_unit = resolve_unit(height_unit_of(child), &child.kind, false, false);
    let width = clamp_axis(
        fixed_size(width_unit, natural_w, origin.width).unwrap_or(origin.width),
        child,
        true,
        origin.width,
    );
    let height = clamp_axis(
        fixed_size(height_unit, natural_h, origin.height).unwrap_or(origin.height),
        child,
        false,
        origin.height,
    );
    let x = clamp_u16(i32::from(origin.x) + dx);
    let y = clamp_u16(i32::from(origin.y) + dy);
    // Defer to the top layer instead of painting inline, so the overlay sits above
    // ALL later-painted flow (not just this parent's siblings).
    layout.deferred.push(Deferred {
        ui: child.clone(),
        area: Rect { x, y, width, height },
        parent,
        enabled,
        z: z_of(child),
    });
}

/// Paint the deferred top-layer (positioned) elements after the main tree,
/// globally sorted by z-index. Looping drains overlays nested inside overlays.
/// Draw a single-line tooltip (`" text "`) next to `anchor`, kept fully on the
/// `(cols, rows)` screen: placed just below the element (or above it when there is
/// no room below), and shifted left so it never runs off the right edge.
pub fn draw_tooltip(buffer: &mut Buffer, anchor: Rect, text: &str, screen: (u16, u16), fg: Color, bg: Color) {
    let (cols, rows) = screen;
    if cols == 0 || rows == 0 {
        return;
    }
    let mut label = format!(" {text} ");
    if text_width(&label) > cols {
        label = ellipsize(&label, cols);
    }
    let width = text_width(&label);
    let below = anchor.y.saturating_add(anchor.height);
    let y = if below < rows { below } else { anchor.y.saturating_sub(1) }.min(rows.saturating_sub(1));
    let x = anchor.x.min(cols.saturating_sub(width));
    buffer.write_str(x, y, &label, fg, bg, 0);
}

pub fn flush_overlays(buffer: &mut Buffer, layout: &mut Layout) {
    while !layout.deferred.is_empty() {
        let mut batch = std::mem::take(&mut layout.deferred);
        batch.sort_by_key(|d| d.z);
        for item in batch {
            render(&item.ui, item.area, buffer, layout, item.parent, item.enabled);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Rect, flush_overlays, render};
    use crate::components::buffer::Buffer;
    use crate::components::direction::Direction;
    use crate::components::style::Style;
    use crate::components::table::table;
    use crate::components::ui::{Ui, stack_panel, text};
    use crate::components::unit::Unit;

    /// Render a tree into a `w` x `h` buffer and return its text, one row per
    /// line with trailing spaces trimmed (a golden snapshot of the layout).
    fn snapshot(ui: &Ui, w: u16, h: u16) -> String {
        let mut buffer = Buffer::new(w, h);
        let mut layout =
            Layout {
                hits: Vec::new(),
                focused_index: None,
                focus_visible: false,
                next_focusable: 0,
                hovered_index: None,
                deferred: Vec::new(),
                screen: Rect { x: 0, y: 0, width: w, height: h },
            };
        render(ui, Rect { x: 0, y: 0, width: w, height: h }, &mut buffer, &mut layout, None, true);
        flush_overlays(&mut buffer, &mut layout);
        let mut out = String::new();
        for y in 0..h {
            let mut row = String::new();
            for x in 0..w {
                let ch = buffer.get(x, y).map_or(' ', |cell| if cell.ch == '\0' { ' ' } else { cell.ch });
                row.push(ch);
            }
            out.push_str(row.trim_end());
            out.push('\n');
        }
        out
    }

    #[test]
    fn text_word_wraps_to_width() {
        let got = snapshot(&text("aaaa bbbb cccc"), 6, 4);
        assert_eq!(got, "aaaa\nbbbb\ncccc\n\n");
    }

    #[test]
    fn horizontal_stack_flex_wraps_when_too_narrow() {
        let cell = |label: &str| {
            text(label.to_owned()).style(&Style { width: Some(Unit::Ch(4)), ..Style::default() })
        };
        let ui = stack_panel(Direction::Horizontal, [cell("aa"), cell("bb"), cell("cc")]);
        // Width 8 fits two 4-wide cells per row, so the third wraps.
        let got = snapshot(&ui, 8, 3);
        assert_eq!(got, "aa  bb\ncc\n\n");
    }

    #[test]
    fn tab_panel_records_regions() {
        use super::TabRegion;
        use crate::components::tab_source::TabSource;
        use crate::components::tab_type::TabType;
        use crate::components::ui::tab_panel;
        let source = TabSource::from_titles(["A", "B"]);
        let ui = tab_panel(&source, TabType::Dynamic, vec![text("x"), text("y")]);
        let mut buffer = Buffer::new(40, 10);
        let mut layout = Layout {
            hits: Vec::new(),
            focused_index: None,
            focus_visible: false,
            next_focusable: 0,
            hovered_index: None,
            deferred: Vec::new(),
            screen: Rect { x: 0, y: 0, width: 40, height: 10 },
        };
        render(&ui, Rect { x: 0, y: 0, width: 40, height: 10 }, &mut buffer, &mut layout, None, true);
        let count = |want: TabRegion| {
            layout.hits.iter().filter(|h| h.tab.is_some_and(|t| t.region == want)).count()
        };
        assert_eq!(count(TabRegion::Tab), 2, "two tab regions");
        assert_eq!(count(TabRegion::Close), 2, "two close regions");
        assert_eq!(count(TabRegion::Add), 1, "one add region");
    }

    #[test]
    fn fill_child_with_wide_content_does_not_wrap_row() {
        // A `Fill` child is elastic: its wide natural content must NOT trigger a
        // flex-wrap of the horizontal row (regression: a wide chat message used to
        // push the whole chat column onto a second row under the sidebar).
        let side = text("S".to_owned()).style(&Style { width: Some(Unit::Ch(2)), ..Style::default() });
        let main = text("this content is far wider than the row".to_owned())
            .style(&Style { width: Some(Unit::Fill), ..Style::default() });
        let ui = stack_panel(Direction::Horizontal, [side, main]);
        // Width 10: side takes 2, the Fill child shrinks into the remaining 8 and
        // wraps its TEXT internally, but the row itself must not wrap. So "S" stays
        // on row 0 with the message beside it, not pushed below.
        let got = snapshot(&ui, 10, 4);
        assert!(got.starts_with("S this"), "row wrapped unexpectedly:\n{got}");
    }

    #[test]
    fn table_draws_bordered_grid() {
        let ui = table(&["A", "B"], &[&["1", "2"]]);
        let got = snapshot(&ui, 20, 6);
        let expected = "\
┌───┬───┐
│ A │ B │
├───┼───┤
│ 1 │ 2 │
└───┴───┘

";
        assert_eq!(got, expected);
    }

    #[test]
    fn fixed_ch_child_reserves_exact_rows() {
        // A Ch(2)-high child must not leave phantom rows for a sibling.
        let top = text("x").style(&Style { height: Some(Unit::Ch(2)), ..Style::default() });
        let ui = stack_panel(Direction::Vertical, [top, text("y")]);
        let got = snapshot(&ui, 4, 4);
        assert_eq!(got, "x\n\ny\n\n");
    }

    #[test]
    fn single_line_click_is_width_aware() {
        // "aあb": a (1 cell) at col 0, あ (2 cells) at cols 1-2, b (1 cell) at col 3.
        let value = "aあb";
        assert_eq!(super::single_line_click(value, 0, 10, 0), 0); // before a
        assert_eq!(super::single_line_click(value, 0, 10, 1), 1); // before あ
        assert_eq!(super::single_line_click(value, 0, 10, 2), 1); // mid あ -> before it
        assert_eq!(super::single_line_click(value, 0, 10, 3), 2); // before b
        assert_eq!(super::single_line_click(value, 0, 10, 99), 3); // past end
    }

    #[test]
    fn wide_chars_render_with_a_continuation_cell() {
        // A double-width char occupies two cells: the glyph then a '\0' the renderer
        // skips (snapshot maps '\0' to a space, then trailing-trims it).
        let got = snapshot(&text("あ"), 4, 1);
        assert_eq!(got, "あ\n");
    }
}
