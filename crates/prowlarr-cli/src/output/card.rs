//! Detail cards: one resource as field/value rows.

use std::io::{self, Write};

use serde_json::Value;

use super::cell::{Mode, is_scalar, snake_case};
use super::table::{TableWidth, write_table};
use super::{OutputFormat, csv};

/// Writes `value` as a `Field | Value` table, or as one CSV header row and
/// one value row.
pub(super) fn write_card(
    out: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    value: &Value,
) -> io::Result<()> {
    let mut fields = Vec::new();
    flatten(String::new(), value, &mut fields);
    match format {
        OutputFormat::Csv => {
            csv::write_row(out, fields.iter().map(|(path, _)| snake_path(path)))?;
            csv::write_row(
                out,
                fields.iter().map(|(_, leaf)| Mode::Csv.text(Some(leaf))),
            )
        }
        OutputFormat::Table | OutputFormat::Json => {
            let rows = fields
                .into_iter()
                .map(|(path, leaf)| vec![path, Mode::Table.text(Some(leaf))])
                .collect();
            write_table(out, &["Field", "Value"], rows, width)
        }
    }
}

/// Collects every leaf under a dotted path. An array of scalars is one leaf;
/// array items that are objects or arrays are numbered path segments.
fn flatten<'a>(path: String, value: &'a Value, fields: &mut Vec<(String, &'a Value)>) {
    let child = |key: &str| {
        if path.is_empty() {
            key.to_owned()
        } else {
            format!("{path}.{key}")
        }
    };
    match value {
        Value::Object(entries) if !entries.is_empty() => {
            for (key, entry) in entries {
                flatten(child(key), entry, fields);
            }
        }
        Value::Array(items) if !items.iter().all(is_scalar) => {
            for (index, item) in items.iter().enumerate() {
                flatten(child(&index.to_string()), item, fields);
            }
        }
        Value::Object(_) if path.is_empty() => {}
        Value::Object(_) => fields.push((path, &Value::Null)),
        leaf @ (Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)) => fields.push((
            if path.is_empty() {
                child("value")
            } else {
                path
            },
            leaf,
        )),
    }
}

fn snake_path(path: &str) -> String {
    path.split('.')
        .map(snake_case)
        .collect::<Vec<_>>()
        .join(".")
}
