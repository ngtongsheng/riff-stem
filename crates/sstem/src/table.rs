//! The one table style for human output: no borders, a rule under a header, fitted to the terminal.

use comfy_table::{ColumnConstraint, ContentArrangement, LineStyle, Table, TableStyle, Width};

const STYLE: TableStyle =
    TableStyle::new().header_separator(LineStyle::none().fill('─').junction('─'));

/// Padding after each cell; the style's column junction adds one more blank.
const GAP: u16 = 1;

/// An empty table wrapped to `width`, or to the terminal's width when `None`.
pub fn new(width: Option<u16>) -> Table {
    let mut table = Table::new();
    table
        .load_style(STYLE)
        .set_content_arrangement(ContentArrangement::Dynamic);
    if let Some(width) = width {
        table.set_width(width);
    }
    table
}

/// Keeps `column` at least `width` characters wide, even when that overflows a narrow terminal.
pub fn at_least(table: &mut Table, column: usize, width: usize) {
    let width = u16::try_from(width).unwrap_or(u16::MAX).saturating_add(GAP);
    if let Some(column) = table.column_mut(column) {
        column.set_constraint(ColumnConstraint::LowerBoundary(Width::Fixed(width)));
    }
}

/// The table's text; call once its rows are in.
pub fn render(mut table: Table) -> String {
    for column in table.column_iter_mut() {
        column.set_padding((0, GAP));
    }
    table.trim_fmt()
}

/// `bytes` in MB, or in GB from 1 GB up (binary units).
pub fn size(bytes: u64) -> String {
    const GIB: u64 = 1 << 30;
    if bytes >= GIB {
        format!("{:.1} GB", bytes as f64 / GIB as f64)
    } else {
        format!("{} MB", bytes >> 20)
    }
}
