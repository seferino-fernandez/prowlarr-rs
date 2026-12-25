//! Tables of one-line cells sized to the terminal.

use std::io::{self, Write};

use comfy_table::{Attribute, Cell, Color, ContentArrangement, Row, Table};

use super::cell::printable;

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
            Self::of_terminal(Table::new().width())
        } else {
            Self::Unbounded
        }
    }

    /// The width of a terminal that reports `columns`. Serial consoles and
    /// some terminal emulators report 0, which says nothing about their width.
    fn of_terminal(columns: Option<u16>) -> Self {
        columns
            .filter(|columns| *columns > 0)
            .map_or(Self::Unbounded, Self::Terminal)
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
        let mut row = Row::from(cells.iter().map(|cell| printable(cell)));
        row.max_height(1);
        table.add_row(row);
    }
    writeln!(out, "{table}")
}

#[cfg(test)]
mod tests {
    use super::TableWidth;

    #[test]
    fn a_terminal_without_a_size_gets_unbounded_tables() {
        for (columns, expected) in [
            (None, TableWidth::Unbounded),
            (Some(0), TableWidth::Unbounded),
            (Some(80), TableWidth::Terminal(80)),
        ] {
            assert_eq!(TableWidth::of_terminal(columns), expected, "{columns:?}");
        }
    }
}
