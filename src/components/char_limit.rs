//! A shared character cap for a text input.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The maximum character count an input accepts (`usize::MAX` = unlimited). Cloning
/// shares it, so an input's `.max_length` builder and its edit handler (created in
/// the same render) see the same cap.
#[derive(Clone)]
pub(crate) struct CharLimit(Arc<AtomicUsize>);

impl CharLimit {
    /// No cap.
    pub(crate) fn unlimited() -> CharLimit {
        CharLimit(Arc::new(AtomicUsize::new(usize::MAX)))
    }

    /// Set the cap.
    pub(crate) fn set(&self, max: usize) {
        self.0.store(max, Ordering::Relaxed);
    }

    /// The current cap (`usize::MAX` = unlimited).
    pub(crate) fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for CharLimit {
    fn eq(&self, other: &CharLimit) -> bool {
        self.get() == other.get()
    }
}
