#![warn(clippy::pedantic)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::indexing_slicing
)]

//! termuix: a reactive terminal UI framework for Rust.
//!
//! The library is built in layers, each usable on its own:
//!
//! 1. [`raw`]: low-level, cross-platform terminal control (raw mode, size,
//!    byte I/O). The foundation everything else builds on.
//! 2. [`console`]: a convenient console API (colors, styles, cursor, screen
//!    clearing, key and line input) built on [`raw`]. It is also the entry point
//!    for the full-screen UI, re-exporting the reactive building blocks below.
//! 3. [`components`]: the full-screen reactive UI - a diff-rendered cell
//!    [`Buffer`](components::Buffer), [`Signal`](components::Signal) state, a
//!    component tree with flexbox-style layout, styling, mouse, and an event loop
//!    ([`enable_tui_mode`](console::enable_tui_mode)).
//!
//! [`console`] is also the interaction layer: look up a rendered element by id or
//! group with [`find`](console::find) / [`find_group`](console::find_group) and drive
//! it (click, focus, scroll, query) through the returned [`Element`](console::Element).

pub mod components;
pub mod console;
pub mod raw;
mod tui;
