//! Writes a redacted result as a table, JSON or CSV.

use std::io::{self, Write};

use prowlarr_catalog::view::Column;
use prowlarr_core::redact::Redacted;
use serde_json::Value;

use super::card::write_card;
use super::cell::{Mode, snake_case};
use super::receipt::{self, write_receipt};
use super::table::{TableWidth, write_table};
use super::{Outcome, OutputFormat, View, csv};

/// A result that can only be constructed from redacted data.
pub(crate) struct Output {
    /// The one redacted representation used by every format and outcome message.
    pub data: Redacted<Value>,
    /// Presentation in table and CSV modes.
    pub view: View,
    /// Status reported after emitting the data.
    pub outcome: Outcome,
}

impl Output {
    /// Retypes the redacted representation without serializing or redacting
    /// again. A queued receipt is pending; anything else succeeded.
    pub(crate) fn new<T>(data: Redacted<T>, view: View) -> Self {
        let data = data.erase();
        let outcome = if matches!(view, View::Receipt) {
            receipt::outcome(data.as_value())
        } else {
            Outcome::Success
        };
        Self {
            data,
            view,
            outcome,
        }
    }
}

/// Writes a result once, deriving all cells from its redacted representation.
///
/// # Errors
///
/// Returns the writer's error, or an `Unsupported` error for a format the
/// view does not support. The caller owns flushing and write-error policy.
pub(crate) fn emit(
    out: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    output: &Output,
) -> io::Result<()> {
    let value = output.data.as_value();
    if !format.supports(&output.view) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("--output {} is not supported here", format.name()),
        ));
    }
    match (&output.view, format) {
        (View::Receipt, _) => write_receipt(out, format, width, value),
        (_, OutputFormat::Json) => {
            serde_json::to_writer_pretty(&mut *out, value)?;
            writeln!(out)
        }
        (View::Detail, _) => write_card(out, format, width, value),
        (View::Lines, _) => write_lines(out, value),
        (View::Rows { headers, rows }, OutputFormat::Csv) => {
            csv::write_row(out, headers.iter().map(|header| snake_case(header)))?;
            rows(value)
                .iter()
                .try_for_each(|row| csv::write_row(out, row))
        }
        (View::Rows { headers, rows }, OutputFormat::Table) => {
            write_table(out, headers, rows(value), width)
        }
        (View::Fields { fields }, OutputFormat::Csv) => {
            csv::write_row(out, fields.iter().map(|(key, _)| snake_case(key)))?;
            csv::write_row(
                out,
                fields
                    .iter()
                    .map(|(key, _)| Mode::Csv.text(value.get(*key))),
            )
        }
        (View::Fields { fields }, OutputFormat::Table) => {
            let rows = fields
                .iter()
                .map(|(key, label)| vec![(*label).to_owned(), Mode::Table.text(value.get(*key))])
                .collect();
            write_table(out, &["Field", "Value"], rows, width)
        }
        (View::Columns { columns }, _) => {
            let items = match value {
                Value::Array(items) => items.as_slice(),
                other @ (Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Object(_)) => std::slice::from_ref(other),
            };
            write_columns(out, format, width, columns, items)
        }
        (View::Nested { key, columns }, _) => {
            let items = value.get(*key).unwrap_or(value).as_array();
            write_columns(
                out,
                format,
                width,
                columns,
                items.map_or(&[], Vec::as_slice),
            )
        }
    }
}

fn write_columns(
    out: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    columns: &[Column],
    items: &[Value],
) -> io::Result<()> {
    if matches!(format, OutputFormat::Csv) {
        csv::write_row(out, columns.iter().map(|column| snake_case(column.key())))?;
        return items.iter().try_for_each(|item| {
            csv::write_row(out, columns.iter().map(|column| column.cell(item)))
        });
    }
    let headers = columns.iter().map(Column::label).collect::<Vec<_>>();
    let rows = items
        .iter()
        .map(|item| {
            columns
                .iter()
                .map(|column| Mode::Table.column(column, item))
                .collect()
        })
        .collect();
    write_table(out, &headers, rows, width)
}

fn write_lines(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let lines = value.get("lines").and_then(Value::as_array);
    for line in lines.into_iter().flatten() {
        writeln!(out, "{}", line.as_str().unwrap_or_default())?;
    }
    Ok(())
}
