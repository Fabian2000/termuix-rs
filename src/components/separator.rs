//! Separator line widgets.

use super::ui::{Kind, Ui};

/// A horizontal separator line (`─`) filling the available width.
#[must_use]
pub fn separator() -> Ui {
    Ui::new(Kind::Line { horizontal: true })
}

/// A vertical separator line (`│`) filling the available height.
#[must_use]
pub fn separator_vertical() -> Ui {
    Ui::new(Kind::Line { horizontal: false })
}
