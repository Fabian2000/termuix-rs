//! Layer 1 (`raw`): low-level, cross-platform terminal control.
//!
//! This is the foundation the rest of the library builds on. It exposes the raw
//! primitives: raw mode (via the panic-safe [`RawMode`] guard), terminal
//! [`size`], and unbuffered [`read`]/[`write`](fn@write) byte I/O.
//!
//! On Windows, entering raw mode also enables virtual-terminal processing on
//! both input and output, so ANSI escape sequences work uniformly across
//! platforms.

mod io;
mod raw_mode;
mod resize;
mod size;
mod stream;
mod tty;

#[cfg(unix)]
#[path = "unix.rs"]
mod sys;

#[cfg(windows)]
#[path = "windows.rs"]
mod sys;

#[cfg(not(any(unix, windows)))]
compile_error!("the `raw` layer only supports unix and windows targets");

pub use io::{drain_input, read, write};
pub use raw_mode::{RawMode, enable_raw_mode, restore};
pub use resize::resize_pending;
pub use size::{Size, size};
pub use stream::Stream;
pub use tty::is_tty;
