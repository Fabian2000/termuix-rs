//! Windows backend for the `raw` layer (Console API).

use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Console::{
    CONSOLE_SCREEN_BUFFER_INFO, DISABLE_NEWLINE_AUTO_RETURN, ENABLE_ECHO_INPUT,
    ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, ENABLE_VIRTUAL_TERMINAL_INPUT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, FlushConsoleInputBuffer, GetConsoleMode,
    GetConsoleScreenBufferInfo, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
    STD_OUTPUT_HANDLE, SetConsoleMode,
};

use super::Stream;

/// Saved console modes needed to restore the original state.
pub struct RawState {
    stdin: HANDLE,
    stdout: HANDLE,
    in_mode: u32,
    out_mode: u32,
}

// SAFETY: `RawState` only stores Windows console handle values and saved mode
// bitflags. Console handles are process-wide and remain valid from any thread,
// so moving this state across threads is sound. (The raw-pointer `HANDLE` type
// is the only reason it is not auto-`Send`.)
unsafe impl Send for RawState {}

pub fn enable() -> io::Result<RawState> {
    unsafe {
        let stdin = GetStdHandle(STD_INPUT_HANDLE);
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);

        let mut in_mode = 0u32;
        let mut out_mode = 0u32;
        if GetConsoleMode(stdin, &raw mut in_mode) == 0 {
            return Err(io::Error::last_os_error());
        }
        if GetConsoleMode(stdout, &raw mut out_mode) == 0 {
            return Err(io::Error::last_os_error());
        }

        let new_in = (in_mode
            & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT))
            | ENABLE_VIRTUAL_TERMINAL_INPUT;
        let new_out =
            out_mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING | DISABLE_NEWLINE_AUTO_RETURN;

        if SetConsoleMode(stdin, new_in) == 0 {
            return Err(io::Error::last_os_error());
        }
        if SetConsoleMode(stdout, new_out) == 0 {
            // Roll back stdin so we don't leave the console half-configured.
            SetConsoleMode(stdin, in_mode);
            return Err(io::Error::last_os_error());
        }

        Ok(RawState { stdin, stdout, in_mode, out_mode })
    }
}

pub fn disable(state: &RawState) {
    unsafe {
        SetConsoleMode(state.stdin, state.in_mode);
        SetConsoleMode(state.stdout, state.out_mode);
    }
}

pub fn drain() {
    // Discard input records the console already queued (e.g. a burst of mouse
    // reports) but we have not read, so nothing is left for the shell to echo as
    // stray bytes after we exit.
    unsafe {
        FlushConsoleInputBuffer(GetStdHandle(STD_INPUT_HANDLE));
    }
}

pub fn size() -> io::Result<(u16, u16)> {
    unsafe {
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(stdout, &raw mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        let cols = (info.srWindow.Right - info.srWindow.Left + 1).max(0).cast_unsigned();
        let rows = (info.srWindow.Bottom - info.srWindow.Top + 1).max(0).cast_unsigned();
        Ok((cols, rows))
    }
}

pub fn is_tty(stream: Stream) -> bool {
    let std_handle = match stream {
        Stream::Stdin => STD_INPUT_HANDLE,
        Stream::Stdout => STD_OUTPUT_HANDLE,
        Stream::Stderr => STD_ERROR_HANDLE,
    };
    unsafe {
        let handle = GetStdHandle(std_handle);
        let mut mode = 0u32;
        // GetConsoleMode only succeeds for real console handles.
        GetConsoleMode(handle, &raw mut mode) != 0
    }
}

// Packed last-known size; 0 is the "not yet initialized" sentinel.
static LAST_SIZE: AtomicU32 = AtomicU32::new(0);

pub fn resize_pending() -> io::Result<bool> {
    let (cols, rows) = size()?;
    let packed = (u32::from(cols) << 16) | u32::from(rows);
    let previous = LAST_SIZE.swap(packed, Ordering::Relaxed);
    // First call establishes the baseline and reports no change.
    Ok(previous != 0 && previous != packed)
}
