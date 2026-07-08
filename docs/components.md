# Components

The `components` layer is a full-screen, reactive TUI framework built on
[`console`](console.md). You describe your UI as a tree of elements returned from
a function; the framework renders it on the alternate screen with diff rendering
(only changed cells are written), routes keyboard and mouse events, and re-renders
whenever your state changes. It is the layer to reach for when you want a real
interactive application rather than line-by-line output.

Everything is cross-platform and runs on a dedicated render thread, so your logic
never blocks drawing.

## The reactive model

A component is just a function that returns a `Ui` tree. State lives in signals.
You do two things: register the view with `set_frame`, and turn the runtime on
with `enable_tui_mode`. The library owns input and rendering from there; you never
write an input loop yourself.

```rust
use termuix::console::{
    self, Direction, Event, EventArgs, Key, Ui, button, signal, stack_panel, text,
};

fn main() -> std::io::Result<()> {
    let count = signal(0i32);
    // A boolean signal is the on/off switch for the whole runtime.
    let active = signal(true);

    // Signals are Copy, so the view closure captures them by value and they stay
    // usable afterwards, no cloning.
    console::set_frame(move || -> Ui {
        stack_panel(Direction::Vertical, [
            text(format!("count: {}", count.get())),
            button("increment").on(Event::Click, move |_| count.update(|n| *n += 1)),
            text("press q to quit"),
        ])
        // Global keys live on the ROOT element: key events bubble up to here, so this
        // handler always gets a chance even if an inner element is focused.
        .on(Event::Key, move |args| {
            if let EventArgs::Key(event) = args
                && event.press.key == Key::Char('q')
            {
                active.set(false);
            }
        })
    });

    // enable_tui_mode OWNS input and rendering and BLOCKS while `active` is true.
    // When a handler sets `active` to false, the terminal is restored and this
    // returns. Setting the signal is the only way out of TUI mode.
    console::enable_tui_mode(&active)?;
    Ok(())
}
```

The order of `set_frame` and `enable_tui_mode` does not matter: `set_frame`
registers the current screen (you can swap it later to show a different screen),
and `enable_tui_mode` is the switch that runs the runtime against whatever view is
registered.

### Signals

A `Signal<T>` holds a piece of state. Reading with `get`, replacing with `set`,
or editing in place with `update` marks the UI dirty and schedules a re-render.
A `Signal` is a tiny `Copy` handle, so you pass it into components, handlers, and
background threads by value, no cloning. `get` returns a clone of the VALUE; when
the value is expensive to clone (a `Vec`, `String`, big struct) and you only need a
field or a length, read it by reference with `with` instead.

```rust
use termuix::console::signal;

let name = signal(String::new());
name.set("Ada".to_owned());
name.update(|s| s.push('!'));
let current = name.get();

let items = signal(vec![1, 2, 3]);
let count = items.with(Vec::len);          // reads by reference, no clone
let first = items.with(|v| v.first().copied());
```

Derived values need no special primitive: because the whole frame re-runs on any
change, just compute them inline from other signals (`let doubled = n.get() * 2;`).

Signals created with `signal()` inside a component are component-local and persist
across renders (their slot is positional, so keep the tree shape stable). Signals
you own outside the view are shared state you can read and write from anywhere,
including other threads.

Writing a signal already redraws: `set` and `update` wake the renderer themselves,
so a background thread (for example a network stream appending tokens to a signal)
needs no extra call. Reach for `console::rerender()` only when the frame depends on
state that is **not** in a signal - a plain `Mutex`, an external data structure -
that you mutated yourself; then call it to request a redraw the library could not
know to trigger.

## Building the tree

- `text(content)` renders a line of text (it wraps to its width; see
  [Reflow](#reflow)).
- `button(label)` is a focusable, clickable label (its content is centered by
  default).
- `stack_panel(direction, children)` lays children out vertically or horizontally.
- `scroll_panel(axis, child)` clips a child to a viewport and scrolls it.

```rust
use termuix::console::{Direction, stack_panel, text};

stack_panel(Direction::Vertical, [
    text("first"),
    text("second"),
]);
```

Every element is configured with chained builders: `.id("name")`,
`.group_id("g")`, `.data("meta")`, `.style(&style)`, `.inline_style(|s| ...)`,
`.on(event, handler)`, `.focusable(Focusable)`, `.no_tab()`, `.autofocus()`,
`.is_enabled(bool)`, `.selectable()`, `.title("tip")`, `.ellipsis(mode)`,
`.backdrop(opacity)`, `.hover_style(&style)`, `.focus_style(&style)`,
`.disabled_style(&style)`, and their inline forms `.inline_hover_style(|s| ...)`,
`.inline_focus_style(|s| ...)`, `.inline_disabled_style(|s| ...)`.

Purely visual properties are set through the `Style`, not with a dedicated builder:
color, borders, corners (`radius`), sizing, padding/margin, `text_align`, `z_index`,
`justify`/`align`, `shape`, `shadow`/`shadow_color`, and so on are `Style` fields you
set via `.inline_style(|s| ...)`, a shared `Style`, or a hover/focus/disabled overlay.
(`.backdrop` stays a builder because it changes the element's behavior - it traps
clicks and keyboard focus - not just its look.)

## Styling

A `Style` is a plain, copyable value: define it once and share it across many
elements. It carries colors (normal, focus, hover, and disabled), text attributes,
borders, corners, padding, margin, sizing, visibility, and text alignment.

```rust
use termuix::console::{Border, Color, Style, Unit, text};

let card = Style {
    fg: Some(Color::White),
    bg: Some(Color::Ansi256(236)),
    border: Some(Border::Rounded),
    padding: 1,
    width: Some(Unit::Ch(30)),
    ..Style::default()
};

text("hello").style(&card);
```

### Inline styles

To set individual fields without building a whole `Style`, use `inline_style`.
It edits the element's own copy, so a shared base style is never mutated, and
inline edits always win (they are re-applied even after a later `.style(..)`).

```rust
use termuix::console::{Color, text};

text("warning").inline_style(|s| {
    s.fg = Some(Color::Rgb(255, 160, 0));
    s.bold = true;
});
```

### State overlays: hover, focus, disabled

A style can react to interaction. Attach a reusable overlay `Style` that is
layered on top of the base only in that state:

```rust
use termuix::console::{Color, Style, button};

let hover = Style { bg: Some(Color::Ansi256(240)), ..Style::default() };

button("save")
    .hover_style(&hover)   // mouse over the element
    .focus_style(&hover)   // keyboard focus
    .disabled_style(&hover); // disabled
```

To set a few fields without building a whole `Style`, each state has an inline
form mirroring `inline_style`: `.inline_hover_style(|s| ...)`,
`.inline_focus_style(|s| ...)`, `.inline_disabled_style(|s| ...)`.

An overlay only sets the fields that differ from the default, so it changes just
those and leaves everything else from the base intact. Precedence is base, then
hover, then focus; a disabled element uses the disabled overlay. A state overlay
is a full `Style`, so it can change far more than colors (border, padding, size,
alignment, ...); that is the whole reason hover / focus / disabled are separate
styles rather than a handful of color fields.

### Color transitions

`color_transition` animates color changes instead of snapping them, like CSS
`transition` - every color field (`fg`, `bg`, `border_color`, `shadow_color`). Set
it on any element that has an `.id()` (the animation is keyed by id):

```rust
use std::time::Duration;
use termuix::console::{Color, Style, button};

let base = Style {
    fg: Some(Color::Ansi256(245)),
    color_transition: Some(Duration::from_millis(150)),
    ..Style::default()
};
let hover = Style {
    fg: Some(Color::White),
    color_transition: Some(Duration::from_millis(150)),
    ..Style::default()
};

button("save").id("save").style(&base).hover_style(&hover);
```

The duration comes from the style being switched to: base to hover uses the hover
style's `color_transition`, and hover back to base uses the base style's. Set it on
both for a symmetric fade. Every color field animates (`fg`, `bg`, `border_color`,
`shadow_color`); non-color fields switch instantly.

### Sizing

`width` and `height` take a `Unit`:

- `Unit::Ch(n)` a fixed `n` cells / character columns (like CSS's `ch` unit),
- `Unit::Percent(p)` a percentage of the available space,
- `Unit::Fill` share the leftover space with other fills,
- `Unit::MatchContent` hug the content.

Leaving `width` / `height` unset picks a sensible default for the element:

- a container (a stack panel) fills the space it is given,
- content (text, a button) is sized to fit what it holds,
- a child inside a stack is sized to fit along the stack's main axis.

`min_width` / `max_width` / `min_height` / `max_height` then clamp whatever size that
resolves to.

### Box model

`padding` and `margin` set all sides, with per-side overrides
(`padding_top`, `margin_left`, ...). `border` draws all four sides (or use the
per-side `border_top` etc.); `radius` rounds all corners, with per-corner overrides
(`radius_top_left`, etc.), like CSS `border-radius`.

`margin` (and its per-side overrides) may be **negative** (`i16`): a negative margin
pulls the box back toward its origin instead of pushing it away. In flow this lets a
box overlap its previous sibling; on a layered element (see below) it moves the box
up and left past the corner it is anchored to. `padding` and `border` are never negative.

### Shape and shadow

These are `Style` fields (set via `inline_style`, a shared `Style`, or a
hover/focus/disabled overlay).

`shape` (`Some(ShapeMask::Step)`) masks the four outer corners into a stepped (cut)
shape instead of a hard rectangle. The cut part of each corner keeps whatever is
drawn behind it (faking transparency), so it softens the silhouette over any
background, with or without a border. A mask replaces a rounded border at those
corners (a corner cell is a single glyph, so it cannot be both).

`shadow` (`Some(opacity)`) casts a translucent drop shadow one cell to the
bottom-right by dimming the cells there (like a real shadow over the content behind,
not border glyphs). It touches neither the border nor the box math and reserves no
layout space, so it overflows the element; it looks best on overlays and cards with
room around them. `shadow_color` tints it a color instead of black (setting it alone
casts the shadow at a default opacity, the way `border_color` pairs with a border),
for a colored glow - e.g. an accent glow in a `focus_style` overlay.

### Visibility

`visibility` is `Visible`, `Hidden` (keeps its space and keeps animating, just is
not drawn), or `Collapsed` (removed from layout entirely).

### Text alignment and ellipsis

`text_align` is `TextAlign::Left`, `Center`, or `Right`, applied to each wrapped
line within the element's width. Unset, it inherits a sensible default per element
(buttons center, text is left-aligned).

`.ellipsis(mode)` keeps text or button content on a single line, ending it with a
trailing `…` instead of wrapping. It is a static layout choice (an `Ellipsis` mode,
not a `Style` field - there is no case for changing it per interaction state):

- `Ellipsis::None` (default) wraps as usual.
- `Ellipsis::Dynamic` truncates with `…` only when the text overflows the width,
  otherwise shows it in full (like CSS `text-overflow: ellipsis`).
- `Ellipsis::Always` always ends with `…` even when the text fits, but shows nothing
  for empty text; `Ellipsis::EvenEmpty` also renders `…` for empty text.
- `Ellipsis::CharCount(n)` caps the text at `n` characters (`…` when longer), a fixed
  character budget rather than the element's width.
- `Ellipsis::Lines(n)` is multi-line (like CSS `line-clamp`): the text wraps across up
  to `n` lines, and if it overflows, the `n`th line ends with `…`.
- `Ellipsis::Fit` is `Lines` with the budget taken from the element's own resolved
  height instead of a fixed count - the text fills however tall the box currently is
  and ends the last visible line with `…` on overflow. For a dynamically sized box (a
  `Fill`/percent height, `max_height`, a resizable pane) where a static line count
  will not do. Give the box its height some other way; `Fit` only truncates to it.

The element reserves exactly the height the mode implies (1 line for the single-line
modes, `n` for `Lines(n)`), not the full wrapped height. The width-based cut is
width-aware (wide glyphs count double) and follows the element's real width. It also
applies to tree rows and table cells (which truncate when the mode is anything other
than `None`).

### Stack layout: justify and align

How a stack positions its children is two `Style` fields, like CSS flexbox on the
container:

- `justify` (`Justify::Start` / `End` / `Center` / `SpaceBetween` / `SpaceAround` /
  `SpaceEvenly`) distributes the children along the stack's main axis when there is
  spare room (CSS `justify-content`).
- `align` (`Align::Start` / `End` / `Center` / `Stretch`) places them on the cross
  axis (CSS `align-items`).

Being `Style` fields, they are set via `inline_style`, a struct literal, or a
shared/hover/focus `Style` like any other property (`stack.inline_style(|s| s.align
= Align::Center)`). Give a container a size on the main axis (e.g. `width`/`height`)
so there is spare room for `justify` to distribute.

Centering is cell-exact, not pixel-exact: everything lives on a character grid, so
when the spare room is an odd number of cells, `Center` (and `SpaceAround` /
`SpaceEvenly`, and `text_align: Center`) cannot land on a true half cell - it rounds
to one side, leaving one extra cell on the other. The same holds for a
centered even-width element in an odd-width container (or vice versa). It is off by
at most one cell; there is no sub-cell positioning in a terminal.

## Events

Attach handlers with `.on(event, handler)`. The `Event` selector is one of
`Click`, `MouseDown`, `MouseUp`, `MouseMove`, `Hover`, `Focus`, `Key`, or `Change`.
The handler receives an `EventArgs` carrying the element id, its groups, and
event-specific data (mouse position, pressed key).

`Change` fires when a controlled widget's value changes through user interaction:
text typed or deleted in an `input`, a `checkbox` or `radio` toggled, a `slider`
moved, or a `dropdown` option picked. `EventArgs::Change` carries the new value as a
string (`ChangeArgs::value`). It does not fire for programmatic changes to the bound
signal - for those the app already re-renders from the signal itself. Use `Change` for
side effects on user edits (live search while typing, validation, autosave on toggle).

```rust
use termuix::console::{Event, EventArgs, button};

button("save").on(Event::Click, |args| {
    if let EventArgs::Click(click) = args {
        // click.position, click.id, ...
    }
});
```

### Bubbling and default actions

An event fires on the element it happened on, then travels up through that
element's parents to the root, running each handler it passes on the way (the
target's first, the root's last). This upward travel is called bubbling, as in the
browser. It is why global keys go on the root element - every event reaches it. Two
controls on the event args steer this:

- `control.stop_propagation()` stops the event bubbling to ancestors.
- `control.prevent_default()` stops the widget's built-in default action.

For example, a multiline input inserts a newline on Enter as a default action. To
make Enter submit instead, a Key handler does the submit itself AND calls
`prevent_default()` so the input does not also insert the newline. `prevent_default`
only suppresses the built-in action; it never performs one - the submitting is your
handler's own logic.

### Where key events go (focus routing)

A `Key` event is dispatched to one target and then **bubbles up** to the root, so
every `.on(Event::Key)` handler along that chain runs (until one calls
`stop_propagation`). The target depends on focus:

- If an element is **focused**, it is the target - like the browser dispatching to
  `document.activeElement`. A `Key` handler on an ancestor fires because the event
  bubbles through it.
- If **nothing** is focused, the target is the **frontmost element** not hidden
  behind a backdrop, and the event bubbles up from there. This means an overlay
  handles its own keys without needing focus, and a global handler on the **root**
  still catches whatever bubbles up to it.

So an overlay (a popup menu, a dialog) can put its own `.on(Event::Key)` handler
right on the overlay and it fires while the overlay is open - it does not need to
grab focus, and it can `stop_propagation` to keep a key (e.g. `Esc`) from also
reaching the root. Global keys (quit, etc.) live on the root and fire whether or
not something is focused.

Activation is focus-only: `Enter` / `Space` activate (click) the **focused**
control, but with nothing focused they arrive as plain `Key` events - so a
stray `Enter` never clicks whatever element happens to be frontmost.

### Focus

An element that takes keyboard focus is either a focusable widget (inputs,
buttons) or anything you opt in with `.focusable(Focusable::Tab)`. `Tab` moves focus forward
in tree order and `Shift+Tab` moves backward.

- `.focusable(Focusable)` sets the state: `Focusable::Tab` (focusable, in the Tab
  order), `Focusable::No` (not focusable), or `Focusable::NoTab`. `.no_tab()` is
  shorthand for `.focusable(Focusable::NoTab)`: it keeps an element focusable by
  click or programmatically but skips it in the Tab cycle. Read it back with
  `Element::focusable()`, which returns the `Focusable`.
- `.autofocus()` grabs focus the moment the element appears (like the HTML
  `autofocus` attribute), so a freshly shown input or overlay is ready to type in
  with no timing dance. It fires once per appearance; give it an `.id()`.

Focus is shown visually only when it was reached by the keyboard (Tab / Shift+Tab),
the `:focus-visible` idea: a dotted outline (or the element's focus colors/overlay)
is drawn. Focus from a mouse click or a programmatic call still focuses the element
for typing but draws no ring, so clicking around does not litter the screen with
outlines. A mouse click focuses only on a clean click (press and release on the
same element); a clean click on a non-focusable element clears focus (blur), like a
browser moving focus to the page body when you click outside a field.

### Finding and driving elements

`console` has no per-id action functions (there is no `console::focus(id)` or
`console::click(id)`). Instead it exposes two lookups, and the element they return
carries the actions, like the browser's `getElementById`:

```rust
use termuix::console;

if let Some(input) = console::find("editor") {
    input.focus();
}

for cell in console::find_group("row-actions") {
    // cell.data(), cell.click(), cell.bounds(), ...
}
```

`find(id)` returns an `Option<Element>`; `find_group(group)` returns every element
in a group, in tree order; `focused()` returns the element that currently holds
keyboard focus. An `Element` both acts and reports:

- Act: `.focus()`, `.click()`, and for a scroll panel `.scroll_to(x, y, behavior)`
  (scroll to an ABSOLUTE offset) or `.scroll_by(dx, dy, behavior)` (scroll by a
  RELATIVE delta from the current offset; `dx`/`dy` are signed, so negative scrolls
  back). Both clamp to the panel's bounds; `ScrollBehavior::Instant` jumps, `Smooth`
  eases on the render clock.
- Report: `.bounds()` (screen rect) and `.size()` (content size), `.id()` /
  `.groups()`, `.data()` (its opaque metadata), `.focusable()` (its `Focusable`
  state), `.is_focused()`, `.is_hovered()`,
  `.is_in_viewport()` (on screen, not scrolled out), and for a scroll panel
  `.scroll_offset()` (current offset) / `.scroll_max()` (the largest reachable
  offset). The panel is at the end of an axis when the two are equal - e.g. scrolled
  to the bottom when `scroll_offset().1 == scroll_max().1`.

The methods that may not apply return an `Option` so a stale or wrong-kind handle
is a clean no-op rather than a panic. `console::size()` gives the terminal size as
`(cols, rows)`.

### Enabled / disabled

`.is_enabled(false)` disables an element (and its whole subtree): it takes no
focus, fires no handlers, and renders with the disabled colors / overlay.

### Overlays and z-index

`z_index` (a `u16` Style field) is what takes an element **out of flow onto its own
layer**. `0` means "no layer" (off, the default), so the element stays in normal
flow; any value `>= 1` lifts it onto a global top layer painted **above everything,
never clipped by an ancestor** (like a portal), and orders overlapping layers (higher
is on top). An element never leaves the flow without its own layer: `position` alone,
with `z_index == 0`, does nothing.

How the layer is placed depends on whether `position` is set:

- **Anchored (no `position`)** - like CSS `absolute`. The layer sits at the **parent's
  content top-left** and is moved only by its `margin` (which may be negative to move it
  up and left past the corner). Use this when you just want an element at its natural
  spot but on top of everything.
- **Positioned (`position` set)** - like CSS `fixed`. `position` is an `(Offset, Offset)`
  (`Offset::Ch` / `Offset::Percent`) measured from the **screen's** top-left, independent
  of the parent, and is the primary placement; `margin` still shifts it further on top of
  that. `Offset::Percent` and any percentage sizing resolve against the whole screen.

### Backdrop

`.backdrop(opacity)` (0 to 255) makes a panel a translucent scrim: instead of
painting an opaque fill, it alpha-blends its background over whatever is already
drawn beneath it, so the content behind shows through dimmed (there is no real
transparency in a terminal, so this fakes it by blending each cell). A backdrop
also lies over the content in its area for interaction: it absorbs clicks, hover,
selection, and keyboard focus to anything fully beneath it. Put one behind a modal
dialog to dim the app and trap focus inside the dialog; an opacity of 0 gives an
invisible scrim that still traps focus (handy for a click-away layer that closes a
popup).

### Tooltips

`.title(text)` gives an element a hover tooltip, like the HTML `title` attribute.
After the mouse rests on the element for a short delay a single-line popup appears
next to it; it is dismissed the moment the mouse leaves, and never shows
instantly. The popup is clamped to stay on screen (it flips above the element or
shifts sideways near an edge).

```rust
use termuix::console::button;

button("🔍").title("Search"); // shows "Search" on hover
```

The tooltip is drawn in black text on a white background.

## Widgets

Controlled widgets take a signal you own:

```rust
use termuix::console::{checkbox, dropdown, input, signal, slider};

let text_value = signal(String::new());
input(&text_value, /* multiline */ false); // single-line, scrolls horizontally
input(&text_value, true);                    // multiline, wraps, Enter = newline

let on = signal(false);
checkbox(&on, "enable feature");

let amount = signal(50u16);
slider(&amount, 100);

let choice = signal(String::new());
dropdown(["Red".to_owned(), "Green".to_owned(), "Blue".to_owned()], &choice);
```

A multiline input wraps to its width and honors its height: Enter inserts a newline
(as a default action), Up/Down move the caret between lines, and when the text grows
past the height it scrolls to keep the caret in view and shows a vertical scrollbar
(which the mouse wheel scrolls and whose bar you can drag, like a scroll panel).
Whether Enter submits or inserts a newline is the application's choice, decided in a
Key handler from the modifiers on the press (the console has no Shift, so Ctrl is the
usual newline modifier). A single-line input ignores its height and scrolls
horizontally instead. An input can be `.password()` (characters shown as `•`, the real
value still in your signal) and `.max_length(n)` (further typing ignored).

Other widgets: `radio`, `progress_bar(value, max)`, `progress_bar_marquee()`,
`spinner(style)` / `spinner_speed(style, ms)`, `separator()` /
`separator_vertical()`, `table(headers, rows)`, `markdown(source)`, and
`tree(nodes, &selected)` built from `tree_node(label)`.

### Table

```rust
use termuix::console::table;

table(&["Name", "Age"], &[&["Alice", "30"], &["Bob", "7"]]);
```

Real box-drawing borders with row separators; the border kind follows the style's
`border` (Single / Double / Rounded). With `.ellipsis(..)` set (any mode but
`None`), columns shrink to fit the available width and over-long cells truncate
with `…`.

### Markdown

`markdown(source)` renders headings (`#`), inline `**bold**` and `` `code` ``, and
fenced code blocks with real syntax highlighting. The code-block background is
yours to set (none by default):

```rust
use termuix::console::{Color, markdown};

markdown("# Title\nSome **bold** text.\n```rust\nfn main() {}\n```")
    .code_block_color(Color::Rgb(40, 42, 54)) // background for fenced blocks
    .code_light();                             // light token palette (default dark)
```

### Images

`image(path)` renders a raster image (PNG, JPEG, ...) in the terminal using
half-block cells, so each character row shows two vertical pixels at full color.
`image_bytes(bytes)` does the same from data already in memory, so you can embed a
texture in the binary with `include_bytes!` (no file to ship or find at runtime):

```rust
use termuix::console::{ImageFit, image, image_bytes};

image("assets/logo.png");

static LOGO: &[u8] = include_bytes!("../assets/logo.png");
image_bytes(LOGO).inline_style(|s| s.image_fit = ImageFit::Cover);
```

How the image is scaled inside its area is the `image_fit` style field, like CSS
`object-fit`:

- `ImageFit::Contain` (default) fits the whole image, keeping aspect ratio (may
  letterbox),
- `ImageFit::Cover` fills the area, keeping aspect ratio (may crop),
- `ImageFit::Stretch` fills the area exactly, ignoring aspect ratio,
- `ImageFit::Scale(percent)` scales the `Contain` fit by a percentage (`50` = half,
  `200` = double), centered.

Give an image a `width` / `height` (or let it fill its container) to control the
area it fits into. Decoded images are cached, so re-rendering the same source each
frame is cheap.

## Tabs

`tab_panel(&source, tab_type, children)` is a browser-style tabbed panel: a tab
strip on top and, below it in a connected frame, the active tab's content (the
active tab merges into the content, with no line under it). It is driven by a
shared [`TabSource`], and `children` are one content element per tab, built in the
source's order.

```rust
use termuix::console::{self, Event, TabSource, TabType, Signal, tab_panel, text, signal};

let tabs = TabSource::from_titles(["Overview", "Details", "Settings"]);

console::set_frame({
    let tabs = tabs.clone();
    move || {
        let panes: Vec<_> = tabs.tabs().iter().map(|tab| text(tab.title.clone())).collect();
        let add = tabs.clone();
        tab_panel(&tabs, TabType::Dynamic, panes)
            // The panel selects / closes / reorders on the source itself; only the
            // `+` is yours: decide what to add and push it.
            .on(Event::TabAdd, move |_| { add.push("New"); })
    }
});
```

### The tab source

A `TabSource` is the shared model of a panel's tabs: their order, the active tab,
and stable ids. It is a cheap clonable handle; keep one per panel and clone it into
handlers (unlike a `Signal`, which is `Copy`, a `TabSource` is cloned). You add and
remove tabs; the panel reorders them and tracks the active one.

- `TabSource::new()` / `TabSource::from_titles(iter)`
- `push(title) -> TabId`, `remove(id)`, `set_title(id, title)`
- `active() -> Option<TabId>`, `set_active(id)`, `select_next()` / `select_prev()`
  (wrapping, for keyboard navigation)
- `tabs() -> Vec<Tab>` (the tabs in order, to build one pane each), `len()`,
  `is_empty()`

Each tab has a stable [`TabId`] that survives reordering and neighbours closing, so
the active tab stays on the right tab through a drag or a close.

### Interaction

`TabType::Static` shows just the titles. `TabType::Dynamic` adds a `✕` on each tab
and a trailing `+`. The panel handles the common gestures itself, on the source:

- **click** a tab selects it, **✕** closes it, **drag** a tab onto another reorders
  it (the dragged tab follows the cursor). These are the panel's default actions, so
  you write no handlers for them.
- **`+`** fires [`TabAdd`](Event::TabAdd); handle it to decide what the new tab is
  and `push` it (leaving templates to you).

All four tab events (`TabSelect`, `TabClose`, `TabReorder`, `TabAdd`) are still
observable with `.on(..)` if you want to react (or `prevent_default` to override the
built-in action). The tab under the mouse is highlighted. When the tabs overflow
the width the strip scrolls by whole tabs (mouse wheel over the strip, `‹` / `›`
hints at the edges); the active tab is kept in view. For keyboard tab switching,
handle a key and call `select_next()` / `select_prev()` on the source.

## Scrolling

`scroll_panel(axis, child)` scrolls on `ScrollAxis::X`, `Y`, or `Both`. Give it an
`.id()` so its position persists. It is focusable, so arrow keys / PageUp / Home /
End scroll the focused panel; the mouse wheel scrolls the panel under the mouse
and bubbles to an outer panel when the inner one is at its limit. Scrollbars are
draggable. A `Y`-only scroll constrains the width, so text and markdown inside it
wrap. Focus moving into an off-screen element scrolls it into view automatically.

## Reflow

Text wraps to the available width (a full-width element never overflows), and a
horizontal `stack_panel` whose children do not fit wraps them onto more rows (like
CSS flex-wrap). A `Fill` child is elastic and shrinks to the leftover space instead
of forcing a wrap. Height grows to fit only when it is automatic (`MatchContent`);
a fixed height (`Ch` / `Percent` / `Fill`) clips instead.

## Selection and copy

Mark an element `.selectable()` to allow its text (only its text, never borders or
padding) to be drag-selected with the mouse; releasing copies the selection to the
system clipboard via OSC 52 (with tmux passthrough when running under tmux).
Trigger a copy yourself with `console::copy_selection()`, or read the selected text
with `console::selection()` (`None` when nothing is selected). Selection inside a
scroll panel follows the content as it scrolls, and a backdrop over the text blocks
it.

## Animation

`animate(&signal, target, duration, easing)` animates a `Signal<f32>` over time on
the shared render clock, returning a handle you can `cancel`. Spinners and marquee
progress bars animate on the same clock.

## Timers

`console::after(duration, || ...)` runs a callback once after a delay;
`console::interval(duration, || ...)` runs it repeatedly and returns an `Interval`
you can `.cancel()` (dropping the handle leaves it running). Both run off the render
thread and request a re-render after each call, so a callback that mutates a signal
just works, e.g. a clock, a poll, or a debounce.

## Terminal resize

Resizing the terminal automatically re-lays-out and repaints; you do not need to
handle it yourself.
