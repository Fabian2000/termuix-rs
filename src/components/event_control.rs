//! Shared control flags for an in-flight event: `prevent_default` (suppress the
//! widget's default action) and `stop_propagation` (stop bubbling to ancestors).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A cheap, shared handle carried by every [`EventArgs`](super::EventArgs) so a
/// handler can suppress the widget's default action (e.g. stop a key from being
/// inserted into an input) or stop the event bubbling to ancestor handlers.
/// Cloning shares the same flags.
#[derive(Debug, Clone, Default)]
pub struct EventControl {
    prevented: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
}

impl EventControl {
    /// A fresh control with the default action allowed and bubbling enabled.
    pub(crate) fn new() -> EventControl {
        EventControl {
            prevented: Arc::new(AtomicBool::new(false)),
            stopped: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Suppress the default action for this event.
    pub(crate) fn prevent(&self) {
        self.prevented.store(true, Ordering::Relaxed);
    }

    /// Whether [`prevent`](EventControl::prevent) was called.
    pub(crate) fn is_prevented(&self) -> bool {
        self.prevented.load(Ordering::Relaxed)
    }

    /// Stop the event bubbling to ancestor handlers.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// Whether [`stop`](EventControl::stop) was called.
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
}
