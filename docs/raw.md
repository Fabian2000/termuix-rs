# Raw

The `raw` layer gives you direct, low-level access to the terminal that works the
same way on Linux, macOS, and Windows. It is the foundation the higher-level
APIs build on, but you can use it on its own when you want full control: raw
keystroke input, direct output, terminal size, resize detection, and terminal
detection.

Everything here is cross-platform. The per-platform differences are handled
internally, so your code is identical everywhere.

## Raw mode

Raw mode puts the terminal into a state where input reaches your program
immediately, one keystroke at a time, instead of being collected line by line.

In the terminal's normal (cooked) mode the OS buffers a whole line, echoes typed
characters back to the screen, and handles special keys for you (backspace,
Ctrl+C, …). Raw mode turns all of that off, giving you direct, unbuffered access
to every byte the terminal produces. This is what interactive terminal programs
need: editors, menus, full-screen UIs.

On Windows, entering raw mode also enables virtual-terminal processing for both
input and output, so ANSI escape sequences behave the same way they do on Linux
and macOS.

### Usage

`enable_raw_mode` returns a guard. The terminal stays in raw mode for as long as
the guard is alive, and is automatically restored to its original state when the
guard goes out of scope.

```rust
use termuix::raw;

fn main() -> std::io::Result<()> {
    let _raw = raw::enable_raw_mode()?;

    // The terminal is now in raw mode.
    // Input arrives byte-by-byte; nothing is echoed automatically.

    let mut buf = [0u8; 16];
    let n = raw::read(&mut buf)?;
    raw::write(&buf[..n])?;

    Ok(())
    // `_raw` is dropped here and the terminal returns to normal.
}
```

### Automatic, panic-safe restore

The guard restores the terminal even if your program panics while raw mode is
active. As long as the guard is dropped, whether through normal scope exit or
while unwinding from a panic, the original terminal settings are put back. You never
have to remember a manual cleanup step.

```rust
use termuix::raw;

fn run() -> std::io::Result<()> {
    let _raw = raw::enable_raw_mode()?;
    do_work(); // even if this panics, the terminal is restored
    Ok(())
}
```

Keep the guard bound to a variable (`let _raw = …`). If you drop it immediately
(for example `let _ = …`), raw mode is disabled again on the same line.

This restore on panic relies on Rust's default panic behavior, which unwinds the
stack and runs destructors. If your build is configured with `panic = "abort"`,
destructors do not run on panic, so the terminal will not be restored in that
case.

### Manual restore for exit paths

Sometimes you need to return the terminal to normal on a path where the guard will
never be dropped, typically right before `std::process::exit`. `restore` puts the
terminal back into the state saved when raw mode was enabled:

```rust
use termuix::raw;

fn main() -> std::io::Result<()> {
    let _raw = raw::enable_raw_mode()?;
    // ... work ...
    raw::restore();          // back to cooked mode now
    std::process::exit(0);   // the guard's own drop would never run here
}
```

It is idempotent: the saved state is consumed, so calling it again (or dropping the
guard afterwards) is a harmless no-op.

## Input and output

While the terminal is in raw mode you read and write bytes directly. `read`
returns input as soon as it is available; `write` sends bytes straight to the
terminal.

```rust
use termuix::raw;

let mut buf = [0u8; 16];
let n = raw::read(&mut buf)?;
raw::write(&buf[..n])?;
# Ok::<(), std::io::Error>(())
```

`drain_input` discards any input the terminal has already queued but you have not
read yet, so those bytes do not leak out. This matters at teardown, for example
after turning off mouse reporting: the terminal may still have a burst of
mouse-motion reports buffered, and without draining them the shell would echo them
as stray characters once your program exits.

```rust
use termuix::raw;

raw::drain_input(); // drop any pending unread input before exiting
```

## Terminal size and resizing

- Query the terminal size at any time:

  ```rust
  use termuix::raw;

  let size = raw::size()?;
  println!("{} columns x {} rows", size.cols, size.rows);
  # Ok::<(), std::io::Error>(())
  ```

- Detect whether the terminal was resized since the last check (for example once
  per loop iteration):

  ```rust
  use termuix::raw;

  if raw::resize_pending()? {
      let new_size = raw::size()?;
      // re-layout for new_size
  }
  # Ok::<(), std::io::Error>(())
  ```

## Terminal detection

Check whether a stream is a real terminal before emitting escape sequences. When
output is redirected to a file or a pipe it is not a terminal, so colors and
cursor movement should be skipped.

```rust
use termuix::raw::{self, Stream};

if raw::is_tty(Stream::Stdout) {
    // safe to use colors / cursor movement
}
# Ok::<(), std::io::Error>(())
```

## Platform support

The `raw` layer works identically on Linux, macOS, and Windows. The platform
differences are handled internally, so your code is the same everywhere.
