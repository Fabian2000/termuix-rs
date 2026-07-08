//! A handle to a running repeating timer.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A handle to a running [`interval`](super::interval). Call [`cancel`](Interval::cancel)
/// to stop it; dropping the handle leaves it running (like the browser's
/// `setInterval`), so keep it if you want to stop the timer later.
pub struct Interval {
    cancelled: Arc<AtomicBool>,
}

impl Interval {
    pub(crate) fn new(cancelled: Arc<AtomicBool>) -> Interval {
        Interval { cancelled }
    }

    /// Stop the interval: no further ticks fire.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
