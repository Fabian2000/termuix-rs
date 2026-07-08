//! A simple table widget.

use super::ui::{Kind, Ui};

/// A table with `headers` and `rows` (each row's cells align into columns,
/// each column sized to its widest cell). Extra/missing cells are tolerated.
#[must_use]
pub fn table(headers: &[&str], rows: &[&[&str]]) -> Ui {
    let headers = headers.iter().map(|h| (*h).to_owned()).collect();
    let rows = rows.iter().map(|r| r.iter().map(|c| (*c).to_owned()).collect()).collect();
    Ui::new(Kind::Table { headers, rows })
}
