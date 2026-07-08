//! Unix backend for the `raw` layer (termios + ioctl).

use std::io;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use super::Stream;

/// Saved terminal state needed to restore cooked mode.
pub struct RawState {
    fd: libc::c_int,
    orig: libc::termios,
}

pub fn enable() -> io::Result<RawState> {
    let fd = libc::STDIN_FILENO;
    unsafe {
        let mut orig: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(fd, &raw mut orig) != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut raw = orig;
        libc::cfmakeraw(&raw mut raw);
        if libc::tcsetattr(fd, libc::TCSANOW, &raw const raw) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(RawState { fd, orig })
    }
}

pub fn disable(state: &RawState) {
    // Best-effort restore; nothing useful to do if this fails during drop.
    unsafe {
        libc::tcsetattr(state.fd, libc::TCSANOW, &raw const state.orig);
    }
}

pub fn drain() {
    // Discard input that the terminal already sent but we have not read (e.g. a
    // burst of mouse-motion reports), so it is not left in the tty buffer for the
    // shell to echo as stray bytes after we exit. Bounded polls keep this from
    // blocking if the fd never goes idle.
    unsafe {
        let mut pfd =
            libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        let mut buf = [0u8; 256];
        for _ in 0..64 {
            if libc::poll(&raw mut pfd, 1, 4) <= 0 || pfd.revents & libc::POLLIN == 0 {
                break;
            }
            if libc::read(libc::STDIN_FILENO, buf.as_mut_ptr().cast(), buf.len()) <= 0 {
                break;
            }
        }
    }
}

pub fn size() -> io::Result<(u16, u16)> {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut ws) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((ws.ws_col, ws.ws_row))
    }
}

pub fn is_tty(stream: Stream) -> bool {
    let fd = match stream {
        Stream::Stdin => libc::STDIN_FILENO,
        Stream::Stdout => libc::STDOUT_FILENO,
        Stream::Stderr => libc::STDERR_FILENO,
    };
    unsafe { libc::isatty(fd) == 1 }
}

static RESIZED: AtomicBool = AtomicBool::new(false);
static SIGWINCH_INSTALLED: Once = Once::new();

extern "C" fn on_sigwinch(_signum: libc::c_int) {
    // Async-signal-safe: only a relaxed atomic store.
    RESIZED.store(true, Ordering::Relaxed);
}

pub fn resize_pending() -> bool {
    SIGWINCH_INSTALLED.call_once(|| unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_sigwinch as *const () as libc::sighandler_t;
        libc::sigemptyset(&raw mut action.sa_mask);
        libc::sigaction(libc::SIGWINCH, &raw const action, std::ptr::null_mut());
    });
    RESIZED.swap(false, Ordering::Relaxed)
}
