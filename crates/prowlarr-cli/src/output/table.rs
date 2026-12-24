//! Tables of one-line cells sized to the terminal.

use std::io::{self, Write};

use comfy_table::{Attribute, Cell, Color, ContentArrangement, Row, Table};

/// How wide a table may grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TableWidth {
    /// Fit the terminal's columns, truncating cells that do not fit.
    Terminal(u16),
    /// Never truncate, for output read by another program.
    Unbounded,
}

impl TableWidth {
    /// The terminal's width for a terminal stream whose size can be read,
    /// otherwise unbounded.
    pub(crate) fn detect(is_terminal: bool) -> Self {
        if is_terminal {
            // Only the process's own terminal is ever passed as a terminal
            // stream, and comfy-table reads that terminal's size.
            Table::new().width().map_or(Self::Unbounded, Self::Terminal)
        } else {
            Self::Unbounded
        }
    }
}

/// How a table is drawn on the stream it goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TableStyle {
    /// How wide the table may grow.
    pub(crate) width: TableWidth,
    /// Whether header cells carry colour codes.
    pub(crate) color: bool,
}

/// Writes a table whose every row is one line, with a `(none)` row when
/// there are no rows.
pub(super) fn write_table(
    out: &mut impl Write,
    headers: &[&str],
    rows: Vec<Vec<String>>,
    style: TableStyle,
) -> io::Result<()> {
    let mut table = Table::new();
    // Width and styling are decided by the caller's stream, not by whether
    // the process's own stdout is a terminal.
    table
        .force_no_tty()
        .enforce_styling()
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_truncation_indicator("…");
    if let TableWidth::Terminal(columns) = style.width {
        table.set_width(columns);
    }
    table.set_header(headers.iter().map(|header| {
        let cell = Cell::new(header);
        if style.color {
            cell.add_attribute(Attribute::Bold).fg(Color::Cyan)
        } else {
            cell
        }
    }));
    let rows = if rows.is_empty() {
        vec![vec!["(none)".to_owned()]]
    } else {
        rows
    };
    for cells in rows {
        let mut row = Row::from(cells.iter().map(|cell| one_line(cell)));
        row.max_height(1);
        table.add_row(row);
    }
    writeln!(out, "{table}")
}

fn one_line(cell: &str) -> String {
    cell.replace("\r\n", " ").replace(['\r', '\n'], " ")
}
