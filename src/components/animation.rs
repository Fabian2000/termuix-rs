//! A handle to a running animation.

/// A running animation (from [`animate`](super::animate)). Dropping it does NOT
/// stop the animation; call [`cancel`](Animation::cancel) to stop it early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    pub(crate) id: u64,
}

impl Animation {
    /// Stop the animation now, leaving its signal at the current value.
    pub fn cancel(&self) {
        super::engine::cancel_animation(self.id);
    }
}
