# termuix

A reactive terminal UI framework for Rust.

`termuix` is built in layers, each usable on its own:

1. **`raw`** - low-level, cross-platform terminal control (raw mode, size, byte I/O).
2. **`console`** - a convenient console API (colors, styles, cursor, key and line
   input) built on `raw`. It is also the entry point for the full-screen UI.
3. **`components`** - the full-screen reactive UI: a diff-rendered cell buffer,
   `Signal` state, a component tree with flexbox-style layout, styling, mouse, and an
   event loop.
4. **`tui`** - the interaction layer: look up rendered elements by id or group and
   drive them (click, focus, scroll, query).

## Example

```rust
use std::io;

use termuix::console::{
    self, Direction, Event, EventArgs, Key, Signal, Ui, button, signal, stack_panel, text,
};

// A component is just a function that returns a UI tree. Signals are Copy, so pass
// them by value and capture them in handlers freely, no cloning.
fn counter(count: Signal<i32>) -> Ui {
    stack_panel(Direction::Vertical, [
        text(format!("count: {}", count.get())),
        button("increment").on(Event::Click, move |_| count.update(|c| *c += 1)),
    ])
}

fn app(count: Signal<i32>, running: Signal<bool>) -> Ui {
    // Global keys live on the root; press q to quit.
    counter(count).on(Event::Key, move |args| {
        if let EventArgs::Key(e) = args
            && e.press.key == Key::Char('q')
        {
            running.set(false);
        }
    })
}

fn main() -> io::Result<()> {
    let running = signal(true);
    let count = signal(0);

    console::set_frame(move || app(count, running));
    console::enable_tui_mode(&running)
}
```

Components are plain functions returning a `Ui` tree, composed by calling them.
State lives in `Signal`s (cheap `Copy` handles): setting one re-renders the frame, and
`.on(Event, handler)` wires interaction.

See [`docs/`](docs/) for the full guide (`components.md`, `console.md`, `raw.md`).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
