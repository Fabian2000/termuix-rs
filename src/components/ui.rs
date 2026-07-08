//! The UI tree a component returns.
//!
//! Every element shares a base ([`Ui`]) carrying its id, style, and event
//! handlers; the widget-specific part is the [`Kind`]. New widgets only add a
//! `Kind`; the base (style, box model, id, handlers) is shared. Elements are
//! configured with builder methods ([`Ui::id`], [`Ui::style`], [`Ui::on`]).

use std::sync::Arc;

use super::char_limit::CharLimit;
use super::direction::Direction;
use super::ellipsis::Ellipsis;
use super::event::Event;
use super::event_args::EventArgs;
use super::focusable::Focusable;
use super::image_source::ImageSource;
use super::scroll_axis::ScrollAxis;
use super::spinner_style::SpinnerStyle;
use super::style::Style;
use super::tab_source::TabSource;
use super::tab_type::TabType;
use crate::console::Color;
use super::visibility::Visibility;

/// An event handler, receiving the [`EventArgs`] for the event it fired on.
/// `Arc` so the tree stays cloneable.
pub(crate) type Handler = Arc<dyn Fn(EventArgs) + Send + Sync>;

/// An inline-style edit: mutates the element's [`Style`] in place. Stored (not
/// just applied once) so it is re-applied after a later [`Ui::style`], keeping
/// inline overrides authoritative regardless of call order. `Arc` to stay
/// cloneable; `Fn` so it can run again on re-apply.
pub(crate) type InlineEdit = Arc<dyn Fn(&mut Style) + Send + Sync>;

/// The widget-specific content of an element.
#[derive(Clone, PartialEq)]
pub(crate) enum Kind {
    /// A single line of text.
    Text(String),
    /// A clickable/focusable button with a label.
    Button(String),
    /// A text input: current text and cursor position (in chars). Single-line
    /// inputs scroll horizontally and ignore height; multiline inputs wrap to the
    /// width and honor height (growing with `MatchContent`, else clipping).
    Input {
        /// The current text.
        value: String,
        /// The cursor position, as a char index into `value`.
        cursor: usize,
        /// Whether the input is multiline (wraps and accepts newlines).
        multiline: bool,
        /// Faint hint shown when the value is empty.
        placeholder: String,
        /// Mask the displayed characters with `•` (a password field).
        password: bool,
        /// Maximum character count the input accepts (shared with its edit handler).
        max_length: CharLimit,
        /// Stable key into the engine scroll-offset store for a multiline input's
        /// vertical scroll (derived from the persistent cursor hook, so it survives
        /// re-renders without a user-set id).
        scroll_id: String,
    },
    /// A progress bar. Determinate: filled `value`/`max`. Marquee: an infinite
    /// looping block (indeterminate), ignoring `value`/`max`.
    Progress {
        /// Current amount (determinate mode).
        value: u16,
        /// Full amount (determinate mode).
        max: u16,
        /// Infinite looping indeterminate mode.
        marquee: bool,
    },
    /// A separator line (horizontal or vertical) filling its axis.
    Line {
        /// Horizontal (`─`) if true, else vertical (`│`).
        horizontal: bool,
    },
    /// A horizontal slider with a draggable handle at `value`/`max`.
    Slider {
        /// Current value.
        value: u16,
        /// Maximum value.
        max: u16,
    },
    /// A continuously animated spinner.
    Spinner {
        /// Which frame set to animate.
        style: SpinnerStyle,
        /// Milliseconds per frame (lower is faster).
        interval_ms: u64,
    },
    /// A table: a header row and data rows, columns auto-sized to content.
    Table {
        /// Column headers.
        headers: Vec<String>,
        /// Rows of cells (each row a Vec of cell strings).
        rows: Vec<Vec<String>>,
    },
    /// Markdown text: headings (`#`) render bold, `**bold**` and `` `code` ``
    /// inline, fenced code blocks syntax-highlighted.
    Markdown {
        /// The markdown source (may contain `\n`).
        source: String,
        /// Dark (vs light) token palette for code blocks.
        dark: bool,
        /// Optional background for fenced code blocks (none by default).
        code_bg: Option<Color>,
    },
    /// An image rendered with half-block cells (each cell = two vertical pixels:
    /// foreground = top pixel, background = bottom pixel).
    Image {
        /// Where the image bytes come from (a disk path, or `'static` embedded bytes).
        source: ImageSource,
        /// Whether the wheel zooms the image (engine-managed zoom, keyed by id).
        enable_zoom: bool,
        /// Whether dragging pans the image (engine-managed pan, keyed by id).
        enable_mouse: bool,
    },
    /// Children laid out in a direction.
    Stack {
        /// Layout direction.
        direction: Direction,
        /// The children.
        children: Vec<Ui>,
    },
    /// A single child clipped to a viewport, scrollable when it overflows.
    Scroll {
        /// Which directions may scroll.
        axis: ScrollAxis,
        /// The single scrollable child.
        child: Box<Ui>,
    },
    /// A tabbed panel: a tab strip on top and the active tab's content below, in a
    /// connected frame (the active tab merges into the content, browser-style).
    Tabs {
        /// The tab titles (one per child).
        titles: Vec<String>,
        /// The active tab index; its child is the one shown.
        active: usize,
        /// Fixed tabs or user-editable (with close / add controls).
        tab_type: TabType,
        /// The engine scroll-store key for the strip's horizontal scroll.
        scroll_key: String,
        /// One content element per tab (only the active one renders).
        children: Vec<Ui>,
    },
}

/// An element: a widget kind plus the shared base (id, style, handlers).
///
/// The tree is plain data and can be cloned and compared (handlers are ignored
/// when comparing, since closures are not comparable).
#[derive(Clone)]
pub struct Ui {
    pub(crate) kind: Kind,
    pub(crate) id: Option<String>,
    pub(crate) groups: Vec<String>,
    /// Arbitrary hidden metadata attached to the element (like an HTML `data-*`
    /// attribute): a single opaque string the app can read back via
    /// [`find`](crate::console::find) / [`find_group`](crate::console::find_group).
    pub(crate) data: Option<String>,
    /// Tooltip text shown after a short hover (like an HTML `title` attribute).
    pub(crate) title: Option<String>,
    pub(crate) style: Option<Style>,
    /// State-overlay styles, applied on top of the base style while the element is
    /// hovered / focused / disabled (only the fields each one sets override).
    pub(crate) hover_style: Option<Style>,
    pub(crate) focus_style: Option<Style>,
    pub(crate) disabled_style: Option<Style>,
    /// Inline-style edits, re-applied after any [`style`](Ui::style) so they stay
    /// authoritative. Not compared in `PartialEq` (closures aren't comparable);
    /// the RESOLVED [`style`](Ui::style) value is, so the tree stays diffable.
    pub(crate) style_edits: Vec<InlineEdit>,
    pub(crate) handlers: Vec<(Event, Handler)>,
    /// Widget-intrinsic default actions (e.g. an input's editing), run after the
    /// user handler unless it called `prevent_default`. Not user-facing.
    pub(crate) default_handlers: Vec<(Event, Handler)>,
    /// Whether / how the element takes keyboard focus (none, Tab-focusable, or
    /// focusable-but-Tab-skipped).
    pub(crate) focus: Focusable,
    /// Whether the element is interactive. A disabled element cannot take focus,
    /// fires no handlers, and renders with the style's disabled colors. Default
    /// `true`.
    pub(crate) enabled: bool,
    /// Whether the element's TEXT content may be selected (drag-copied). Off by
    /// default (labels, chrome); form controls opt in.
    pub(crate) selectable: bool,
    /// Whether the element grabs keyboard focus the moment it appears (like the
    /// HTML `autofocus` attribute). Fires once per appearance, so an overlay that
    /// is shown again re-focuses. Needs an [`id`](Self::id) to track appearance.
    pub(crate) autofocus: bool,
    /// Whether (and when) single-line text is truncated with a trailing `…` instead
    /// of wrapping. A static layout choice; default [`Ellipsis::None`].
    pub(crate) ellipsis: Ellipsis,
}

impl PartialEq for Ui {
    fn eq(&self, other: &Self) -> bool {
        // Handlers (closures) are not comparable; compare the data only.
        self.kind == other.kind
            && self.id == other.id
            && self.groups == other.groups
            && self.data == other.data
            && self.style == other.style
            && self.hover_style == other.hover_style
            && self.focus_style == other.focus_style
            && self.disabled_style == other.disabled_style
            && self.focus == other.focus
            && self.enabled == other.enabled
            && self.selectable == other.selectable
            && self.autofocus == other.autofocus
            && self.ellipsis == other.ellipsis
    }
}

impl Ui {
    /// The element's visibility (from its style; `Visible` if unstyled).
    pub(crate) fn visibility(&self) -> Visibility {
        self.style.map_or(Visibility::Visible, |style| style.visibility)
    }

    pub(crate) fn new(kind: Kind) -> Ui {
        Ui {
            kind,
            id: None,
            groups: Vec::new(),
            data: None,
            title: None,
            style: None,
            hover_style: None,
            focus_style: None,
            disabled_style: None,
            enabled: true,
            style_edits: Vec::new(),
            handlers: Vec::new(),
            default_handlers: Vec::new(),
            focus: Focusable::No,
            selectable: false,
            autofocus: false,
            ellipsis: Ellipsis::None,
        }
    }

    /// Attach a widget-intrinsic DEFAULT action for `event` (crate-internal, used
    /// by widgets like [`input`](super::input)). It runs after any user handler
    /// unless that handler called `prevent_default`.
    pub(crate) fn on_default(
        mut self,
        event: Event,
        handler: impl Fn(EventArgs) + Send + Sync + 'static,
    ) -> Ui {
        self.default_handlers.push((event, Arc::new(handler)));
        self
    }

    /// Tag this element with a unique identifier (for handlers, hit-testing, and
    /// targeting such as scrolling to it).
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Ui {
        self.id = Some(id.into());
        self
    }

    /// Attach arbitrary hidden metadata to the element (like an HTML `data-*`
    /// attribute): one opaque string, read back later via
    /// [`find`](crate::console::find) / [`find_group`](crate::console::find_group).
    /// The library never interprets it; encode multiple values yourself (e.g.
    /// comma-separated) and split on read.
    #[must_use]
    pub fn data(mut self, data: impl Into<String>) -> Ui {
        self.data = Some(data.into());
        self
    }

    /// Set a tooltip shown after the mouse rests on the element briefly (like an
    /// HTML `title` attribute). It appears after a short delay, never instantly, and
    /// vanishes when the mouse leaves; it is a single line, kept on screen, drawn
    /// white-on-black by default.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Ui {
        self.title = Some(title.into());
        self
    }

    /// Add a shared group identifier (like a CSS class): many elements can share
    /// one, and a group can be addressed as a whole. Can be called more than once
    /// to put the element in several groups.
    #[must_use]
    pub fn group_id(mut self, group: impl Into<String>) -> Ui {
        self.groups.push(group.into());
        self
    }

    /// Attach a reusable style to this element (copied in, so the source can be
    /// shared across many elements). Any [`inline_style`](Ui::inline_style) edits
    /// are re-applied on top, so inline overrides win regardless of call order.
    #[must_use]
    pub fn style(mut self, style: &Style) -> Ui {
        self.style = Some(*style);
        self.reapply_inline();
        self
    }

    /// A reusable style applied on top of the base while the mouse hovers this
    /// element. Only the fields it sets override the base (so a shared hover style
    /// can change just `bg`, or also border/padding/bold/etc). Focus beats hover.
    #[must_use]
    pub fn hover_style(mut self, style: &Style) -> Ui {
        self.hover_style = Some(*style);
        self
    }

    /// A reusable style applied on top of the base while this element is focused.
    /// Only the fields it sets override the base, so a focus/hover/disabled state can
    /// change ANY style field (colors, border, bold, ...), not just a colour.
    #[must_use]
    pub fn focus_style(mut self, style: &Style) -> Ui {
        self.focus_style = Some(*style);
        self
    }

    /// A reusable style applied on top of the base while this element is disabled.
    /// Only the fields it sets override the base.
    #[must_use]
    pub fn disabled_style(mut self, style: &Style) -> Ui {
        self.disabled_style = Some(*style);
        self
    }

    /// Edit the hover overlay style in place, the inline form of
    /// [`hover_style`](Ui::hover_style): the closure gets the current hover style (or
    /// a default) so you can set a couple of fields without building a whole `Style`,
    /// e.g. `el.inline_hover_style(|s| s.bg = Some(Color::Red))`.
    #[must_use]
    pub fn inline_hover_style(mut self, edit: impl FnOnce(&mut Style)) -> Ui {
        let mut style = self.hover_style.unwrap_or_default();
        edit(&mut style);
        self.hover_style = Some(style);
        self
    }

    /// Edit the focus overlay style in place, the inline form of
    /// [`focus_style`](Ui::focus_style).
    #[must_use]
    pub fn inline_focus_style(mut self, edit: impl FnOnce(&mut Style)) -> Ui {
        let mut style = self.focus_style.unwrap_or_default();
        edit(&mut style);
        self.focus_style = Some(style);
        self
    }

    /// Edit the disabled overlay style in place, the inline form of
    /// [`disabled_style`](Ui::disabled_style).
    #[must_use]
    pub fn inline_disabled_style(mut self, edit: impl FnOnce(&mut Style)) -> Ui {
        let mut style = self.disabled_style.unwrap_or_default();
        edit(&mut style);
        self.disabled_style = Some(style);
        self
    }

    /// Edit this element's style in place (an "inline style"). The closure gets a
    /// mutable [`Style`] (the element's OWN copy, starting from its current style
    /// or a default), so you can set individual fields without building a whole
    /// `Style`: `el.inline_style(|s| { s.bg = Some(Color::Red); s.padding = 1; })`.
    ///
    /// Inline edits ALWAYS win: they are stored and re-applied after any later
    /// [`style`](Ui::style), and never mutate a shared style (it was copied in).
    #[must_use]
    pub fn inline_style(mut self, edit: impl Fn(&mut Style) + Send + Sync + 'static) -> Ui {
        let edit: InlineEdit = Arc::new(edit);
        edit(self.style.get_or_insert_with(Style::default));
        self.style_edits.push(edit);
        self
    }

    /// Re-apply the stored inline-style edits on top of the current style (used
    /// after [`style`](Ui::style) replaces the base, so inline overrides persist).
    fn reapply_inline(&mut self) {
        if self.style_edits.is_empty() {
            return;
        }
        let edits = std::mem::take(&mut self.style_edits);
        let style = self.style.get_or_insert_with(Style::default);
        for edit in &edits {
            edit(style);
        }
        self.style_edits = edits;
    }

    /// Attach an event handler to this element. The handler receives the
    /// [`EventArgs`] for the fired event (mouse position, pressed key).
    #[must_use]
    pub fn on(mut self, event: Event, handler: impl Fn(EventArgs) + Send + Sync + 'static) -> Ui {
        self.handlers.push((event, Arc::new(handler)));
        self
    }

    /// Set whether and how this element takes keyboard focus, as a [`Focusable`]:
    /// [`Focusable::Tab`] (focusable and in the Tab order, like HTML `tabindex`),
    /// [`Focusable::No`] (not focusable), or [`Focusable::NoTab`] (focusable by
    /// click / [`Element::focus`](crate::console::Element::focus) but skipped by Tab). Togglable so it can be
    /// data-driven.
    #[must_use]
    pub fn focusable(mut self, focusable: Focusable) -> Ui {
        self.focus = focusable;
        self
    }

    /// Shorthand for `.focusable(`[`Focusable::NoTab`]`)`: focusable via a click or
    /// [`Element::focus`](crate::console::Element::focus) but SKIPPED by Tab / Shift+Tab. Useful for elements
    /// you focus programmatically or by mouse but that should not be part of the tab
    /// order (e.g. a menu you navigate with the arrow keys).
    #[must_use]
    pub fn no_tab(mut self) -> Ui {
        self.focus = Focusable::NoTab;
        self
    }

    /// Set whether this element is enabled (interactive). A disabled element takes
    /// no focus, fires no handlers, and renders with its
    /// [`disabled_style`](Ui::disabled_style) overlay if one is set.
    /// Togglable (a `bool`) so it can be driven by state.
    #[must_use]
    pub fn is_enabled(mut self, enabled: bool) -> Ui {
        self.enabled = enabled;
        self
    }

    /// Set the background of fenced code blocks (only affects [`markdown`](crate::console::markdown)). By
    /// default code blocks have no background of their own.
    #[must_use]
    pub fn code_block_color(mut self, color: Color) -> Ui {
        if let Kind::Markdown { code_bg, .. } = &mut self.kind {
            *code_bg = Some(color);
        }
        self
    }

    /// Set the placeholder hint shown when an [`input`](super::input) is empty
    /// (only affects inputs).
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Ui {
        if let Kind::Input { placeholder: slot, .. } = &mut self.kind {
            *slot = placeholder.into();
        }
        self
    }

    /// Use the light token palette for code blocks (only affects [`markdown`](crate::console::markdown);
    /// the default is the dark palette).
    #[must_use]
    pub fn code_light(mut self) -> Ui {
        if let Kind::Markdown { dark, .. } = &mut self.kind {
            *dark = false;
        }
        self
    }

    /// Allow this element's TEXT content to be selected (drag-copied). Selection
    /// is off by default for every element (only text glyphs would be selectable,
    /// never borders/padding/margins); form controls like inputs opt in.
    #[must_use]
    pub fn selectable(mut self) -> Ui {
        self.selectable = true;
        self
    }

    /// Mask an [`input`](super::input)'s characters with `•` (a password field).
    /// The real value still lives in your signal; only the display is masked.
    #[must_use]
    pub fn password(mut self) -> Ui {
        if let Kind::Input { password, .. } = &mut self.kind {
            *password = true;
        }
        self
    }

    /// Cap an [`input`](super::input) at `max` characters (further typing is
    /// ignored). No effect on other elements.
    #[must_use]
    pub fn max_length(self, max: usize) -> Ui {
        if let Kind::Input { max_length, .. } = &self.kind {
            max_length.set(max);
        }
        self
    }

    /// Grab keyboard focus the moment this element appears (like the HTML
    /// `autofocus` attribute), so no imperative `find(id).focus()` timing dance is
    /// needed for a freshly shown input/overlay. It fires once each time the
    /// element (re)appears; give it an [`id`](Self::id) so its appearance can be
    /// tracked across renders.
    #[must_use]
    pub fn autofocus(mut self) -> Ui {
        self.autofocus = true;
        self
    }

    /// Keep text/button content on a single line, ending it with a trailing `…`
    /// per the [`Ellipsis`] mode (e.g. [`Dynamic`](Ellipsis::Dynamic) truncates only
    /// when it overflows, like CSS `text-overflow: ellipsis`). The cut is width-aware
    /// (wide glyphs count double) and follows the element's actual width, so callers
    /// do not have to guess a character count.
    #[must_use]
    pub fn ellipsis(mut self, mode: Ellipsis) -> Ui {
        self.ellipsis = mode;
        self
    }

    /// Make this element a translucent BACKDROP at `opacity` (`0` = invisible,
    /// `255` = opaque). Instead of an opaque background fill, it blends its
    /// [`style` bg](Style::bg) over whatever is drawn underneath (text, borders,
    /// backgrounds), faking transparency. Use it as a positioned overlay behind a
    /// popup to dim the rest of the screen while it still shows through.
    #[must_use]
    pub fn backdrop(mut self, opacity: u8) -> Ui {
        self.style.get_or_insert_with(Style::default).backdrop = Some(opacity);
        self
    }

}

/// A line of text.
#[must_use]
pub fn text(content: impl Into<String>) -> Ui {
    Ui::new(Kind::Text(content.into()))
}

/// A clickable/focusable button with a label. Focusable by default (no handler
/// required).
#[must_use]
pub fn button(label: impl Into<String>) -> Ui {
    let mut ui = Ui::new(Kind::Button(label.into()));
    ui.focus = Focusable::Tab;
    // Button labels center by default; that default lives in the renderer (it
    // resolves `text_align == None` to `Center` for buttons), so both `.style`
    // and `.inline_style` keep it unless they explicitly set `Some(_)` align.
    ui
}

/// A scroll panel: wraps a SINGLE child in a scrollable viewport. Scrollbars
/// appear only when the child overflows on an allowed axis. Give it an
/// [`id`](Ui::id) so its scroll position persists across renders.
#[must_use]
pub fn scroll_panel(axis: ScrollAxis, child: Ui) -> Ui {
    // Fills its slot by default (auto-sizing) so the child can overflow and clip.
    // Focusable so it can take Tab focus and scroll via the arrow / Page keys.
    let mut ui = Ui::new(Kind::Scroll { axis, child: Box::new(child) });
    ui.focus = Focusable::Tab;
    ui
}

/// A stack panel: children laid out in the given direction. Width/height default
/// to auto (containers fill, resolved during layout).
#[must_use]
pub fn stack_panel(direction: Direction, children: impl Into<Vec<Ui>>) -> Ui {
    Ui::new(Kind::Stack { direction, children: children.into() })
}

/// A tab panel driven by a shared [`TabSource`]: a tab strip above a connected
/// content frame showing the active tab's child (browser-style, the active tab
/// merging into the content). Like a [`stack_panel`], but the children live in the
/// framed content area below the strip; only the active child is rendered. Build
/// `children` in the source's order (one per [`source.tabs()`](TabSource::tabs)).
///
/// The panel handles selecting, closing (`✕`), and drag-reordering automatically on
/// the source; only [`TabAdd`](super::Event::TabAdd) is left to you (decide what the
/// `+` adds and `push` it). `TabType::Static` shows just the titles, without the
/// `✕` / `+` controls.
#[must_use]
pub fn tab_panel(source: &TabSource, tab_type: TabType, children: impl Into<Vec<Ui>>) -> Ui {
    let titles = source.titles();
    let active = source.active_index().unwrap_or(0);
    let ui = Ui::new(Kind::Tabs {
        titles,
        active,
        tab_type,
        scroll_key: source.scroll_key(),
        children: children.into(),
    });
    // Select / close / reorder are the panel's DEFAULT actions on the source (the
    // dev can still observe them with `.on`, or override with `prevent_default`).
    let (select, close, reorder) = (source.clone(), source.clone(), source.clone());
    ui.on_default(Event::TabSelect, move |args| {
        if let EventArgs::Tab(event) = args {
            select.select_at(event.index);
        }
    })
    .on_default(Event::TabClose, move |args| {
        if let EventArgs::Tab(event) = args {
            close.close_at(event.index);
        }
    })
    .on_default(Event::TabReorder, move |args| {
        if let EventArgs::Tab(event) = args
            && let Some(to) = event.to
        {
            reorder.reorder(event.index, to);
        }
    })
}
