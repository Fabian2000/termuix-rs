//! A small markdown text widget.

use super::ui::{Kind, Ui};

/// A multi-line markdown text: `#`/`##`/`###` headings render bold, inline
/// `**bold**` and `` `code` ``, and fenced code blocks are syntax-highlighted.
///
/// Defaults to the dark token palette with NO code-block background; set one with
/// [`code_block_color`](Ui::code_block_color), or switch to the light palette
/// with [`code_light`](Ui::code_light).
#[must_use]
pub fn markdown(source: impl Into<String>) -> Ui {
    Ui::new(Kind::Markdown { source: source.into(), dark: true, code_bg: None })
}
