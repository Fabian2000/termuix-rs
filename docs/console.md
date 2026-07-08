# Console

The `console` layer is a convenient terminal API built on top of [`raw`](raw.md).
It gives you colors, text styles, cursor control, screen clearing, and a family
of input helpers, all as plain cross-platform calls. Use it when you want direct,
readable terminal control without building a full TUI.

All output is written immediately. Colors and attributes stay active until you
reset them. Every input helper requires the terminal to be in raw mode (see
[`raw::enable_raw_mode`](raw.md)).

## Text output

```rust
use termuix::console;

console::write("no newline")?;
console::write_line("with a line break")?;
# Ok::<(), std::io::Error>(())
```

## Colors

`Color` covers the default color, the 16 named colors, the 256-color palette
(`Ansi256`, an index from 0 to 255), and 24-bit truecolor (`Rgb`, or `Hex` for a
hex string).

```rust
use termuix::console::{self, Color};

console::set_foreground(Color::Red)?;
console::set_background(Color::Blue)?;
console::write_line("red on blue")?;

console::set_foreground(Color::Rgb(255, 128, 0))?;
console::set_foreground(Color::Hex("#ff8000"))?; // also "#f80" shorthand
console::write_line("orange")?;

console::reset()?; // back to defaults
# Ok::<(), std::io::Error>(())
```

`Color::Hex` accepts `#rrggbb`, `#rgb`, or the same without the leading `#`;
invalid hex falls back to the default color. For runtime strings you want to
validate first, use `Color::from_hex`, which returns an `Option<Color>`.

The current pen can be read back with `last_foreground()` and `last_background()`.
These return the last color set through this API (shadow state), not the color of
any particular cell, since the terminal cannot report its colors.

## Text attributes

```rust
use termuix::console::{self, Attribute};

console::set_attribute(Attribute::Bold)?;
console::set_attribute(Attribute::Underline)?;
console::write_line("bold and underlined")?;
let bold = console::is_attribute_set(Attribute::Bold); // true
console::reset()?; // clears colors and all attributes
# let _ = bold;
# Ok::<(), std::io::Error>(())
```

Available attributes: `Bold`, `Dim`, `Italic`, `Underline`, `Blink`, `Reverse`,
`Hidden`, `Strikethrough`.

## Cursor

Cursor coordinates are zero-based; the top-left cell is `(0, 0)`.

```rust
use termuix::console::cursor;

cursor::move_to(10, 5)?; // column 10, row 5
cursor::up(1)?;
cursor::right(3)?;
cursor::hide()?;
cursor::show()?;
cursor::save()?;
cursor::restore()?;

let (x, y) = cursor::last_position();   // tracked, never blocks
let (cx, cy) = cursor::position()?;     // real position, queries the terminal
# let _ = ((x, y), (cx, cy));
# Ok::<(), std::io::Error>(())
```

`last_position` returns the position last set through the cursor functions
(tracked shadow state, assuming the cursor started at `(0, 0)`). `position`
queries the terminal for the real position; it requires terminal support and
blocks until the terminal replies, so prefer `last_position` unless you need the
exact position.

## Clearing

```rust
use termuix::console::screen;

screen::clear()?;            // whole screen, cursor to top-left
screen::clear_line()?;       // the current line
screen::clear_line_right()?; // from the cursor to end of line
screen::clear_below()?;      // from the cursor to end of screen
# Ok::<(), std::io::Error>(())
```

## Reading keys

`Keyboard` reads and decodes key presses, including arrow keys, function keys,
Ctrl combinations, and UTF-8 characters.

```rust
use termuix::raw;
use termuix::console::{Keyboard, Key};

let _raw = raw::enable_raw_mode()?;
let mut keyboard = Keyboard::new();
loop {
    match keyboard.read_key()? {
        Key::Char('q') | Key::Esc => break,
        Key::Up => { /* ... */ }
        Key::Char(c) => { /* typed character */ }
        _ => {}
    }
}
# Ok::<(), std::io::Error>(())
```

`Key` variants include `Char`, `Ctrl`, `Enter`, `Tab`, `Backspace`, `Esc`,
`Delete`, `Insert`, `Up`, `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`,
`PageDown`, and `F(n)` for function keys. Unrecognized input is `Key::Unknown`.

## Reading lines

`read` and `read_line` read a full line, echoing characters and handling
Backspace. They differ like `write` and `write_line`: `read` leaves the cursor at
the end of the typed text, `read_line` advances to the next line. For a single
key, use `Keyboard::read_key`.

```rust
use termuix::raw;
use termuix::console;

let _raw = raw::enable_raw_mode()?;
console::write("name> ")?;
let name = console::read_line()?;
console::write_line(&format!("hello, {name}!"))?;
# Ok::<(), std::io::Error>(())
```

## Prompts

`write_read` and `write_read_line` write a prompt and then read a line.
`write_read` stays on the same line; `write_read_line` advances afterwards.

```rust
# use termuix::console;
# fn f() -> std::io::Result<()> {
let answer = console::write_read("continue? ")?;
let name = console::write_read_line("name> ")?;
# let _ = (answer, name);
# Ok(()) }
```

## Passwords

Password input reads without showing the text. A `PasswordMask` controls what is
echoed: `PasswordMask::Char('*')` echoes a mask character per key, while
`PasswordMask::Hidden` echoes nothing. There is a same-line variant and one that
advances afterwards: `read_password` / `read_password_line`, plus the prompt
forms `write_read_password` / `write_read_password_line`.

```rust
# use termuix::console::{self, PasswordMask};
# fn f() -> std::io::Result<()> {
let pin = console::write_read_password_line("pin> ", PasswordMask::Char('*'))?;
let secret = console::write_read_password_line("password> ", PasswordMask::Hidden)?;
# let _ = (pin, secret);
# Ok(()) }
```

## Yes / no

`read_bool` reads a single key press, returning `true` for the `yes` character
and `false` for the `no` character. The characters are passed in so prompts can
be localized, and matching is case-insensitive.

```rust
# use termuix::console;
# fn f() -> std::io::Result<()> {
let proceed = console::write_read_bool("proceed? (y/n) ", 'y', 'n')?;
let weiter = console::write_read_bool("weiter? (j/n) ", 'j', 'n')?;
# let _ = (proceed, weiter);
# Ok(()) }
```

## Selection list

`select_list` shows a list navigated with the arrow keys (wrapping at the ends),
confirmed with Enter or cancelled with Esc. It returns `Some(index)` into the
options, or `None` if cancelled or empty. The chosen string is never copied; only
the index is returned. The list scrolls when it is taller than the terminal, and
is erased once a choice is made. `write_select_list` shows a prompt and writes the
chosen option next to it.

Pass `None` for the settings to use the defaults, or `Some(SelectSettings)` to
refine the behavior:

```rust
# use termuix::console::{self, SelectSettings};
# fn f() -> std::io::Result<()> {
let options = ["Red", "Green", "Blue"];

let choice = console::write_select_list("color: ", &options, None)?;

let settings = SelectSettings { show_search: true, ..SelectSettings::default() };
let filtered = console::select_list(&options, Some(settings))?;
# let _ = (choice, filtered);
# Ok(()) }
```

`SelectSettings` fields: `allow_cancel` (whether Esc cancels, default `true`) and
`show_search` (type to filter the list with a case-insensitive substring search,
default `false`).

## Format-masked input

`read_license` reads input into a fixed format, such as a license key or a phone
number. In the format string, `_` marks an input slot and every other character
is a fixed separator shown in place; separators are skipped automatically while
typing and when deleting with Backspace. The filled template is returned. There
are the usual same-line and next-line variants, plus prompt forms.

```rust
# use termuix::console;
# fn f() -> std::io::Result<()> {
let key = console::write_read_license("key: ", "____-____-____-____")?;

// Fixed leading digits the user completes:
let phone = console::write_read_license("number: ", "123456798___")?;
# let _ = (key, phone);
# Ok(()) }
```

Only `_` is an input slot; letters and digits in the format are fixed literals. A
literal `_` cannot be represented, as it is reserved for slots.

## Title and bell

```rust
use termuix::console;

console::set_title("My App")?;
console::bell()?;
# Ok::<(), std::io::Error>(())
```

`set_title` sets the terminal window or tab title using an OSC sequence that works
on Linux, macOS, and Windows alike (on Windows it relies on the virtual-terminal
processing enabled by raw mode). `bell` rings the terminal bell.

## Platform support

The `console` layer is the same on Linux, macOS, and Windows. It builds on the
cross-platform `raw` layer, so escape sequences behave identically everywhere.
