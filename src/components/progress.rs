//! A progress bar widget.

use super::ui::{Kind, Ui};

/// A progress bar filled `value`/`max` of the way, filling its width by default.
#[must_use]
pub fn progress_bar(value: u16, max: u16) -> Ui {
    Ui::new(Kind::Progress { value, max, marquee: false })
}

/// An indeterminate progress bar: an infinite looping block (no known end). The
/// engine advances it over time via the render clock.
#[must_use]
pub fn progress_bar_marquee() -> Ui {
    Ui::new(Kind::Progress { value: 0, max: 0, marquee: true })
}
