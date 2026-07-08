//! A continuously animated spinner widget.

use super::spinner_style::SpinnerStyle;
use super::ui::{Kind, Ui};

/// Default milliseconds per spinner frame.
const DEFAULT_INTERVAL_MS: u64 = 120;

/// A spinner that animates forever via the render clock, in the given style.
#[must_use]
pub fn spinner(style: SpinnerStyle) -> Ui {
    Ui::new(Kind::Spinner { style, interval_ms: DEFAULT_INTERVAL_MS })
}

/// A spinner with a custom speed: `interval_ms` milliseconds per frame (lower is
/// faster).
#[must_use]
pub fn spinner_speed(style: SpinnerStyle, interval_ms: u64) -> Ui {
    Ui::new(Kind::Spinner { style, interval_ms: interval_ms.max(1) })
}
