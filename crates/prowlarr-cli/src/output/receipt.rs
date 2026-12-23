//! Receipts of writes that return no resource.

use std::io::{self, Write};

use serde_json::Value;

use super::cell::{Mode, snake_case};
use super::table::{TableWidth, write_table};
use super::{Outcome, OutputFormat, csv};

/// The receipt's fields, read back from its redacted JSON.
struct Fields<'a> {
    operation: String,
    ids_key: &'a str,
    ids: Vec<String>,
    count: String,
    queued: bool,
}

impl<'a> Fields<'a> {
    fn read(value: &'a Value) -> Self {
        let (ids_key, ids) = value
            .as_object()
            .into_iter()
            .flatten()
            .find(|(key, _)| key.ends_with("Ids"))
            .map_or(("ids", &[][..]), |(key, ids)| {
                (key.as_str(), ids.as_array().map_or(&[][..], Vec::as_slice))
            });
        Self {
            operation: Mode::Csv.text(value.get("operation")),
            ids_key,
            ids: ids.iter().map(|id| Mode::Csv.text(Some(id))).collect(),
            count: Mode::Csv.text(value.get("count")),
            queued: value.get("queued").and_then(Value::as_bool) == Some(true),
        }
    }
}

/// Writes a receipt: `Operation | <Noun> IDs | Count | Queued` in a table,
/// `operation,<noun>_ids,count,queued` in CSV with ids joined by `;`, and
/// the JSON contract in its key order.
pub(super) fn write_receipt(
    out: &mut impl Write,
    format: OutputFormat,
    width: TableWidth,
    value: &Value,
) -> io::Result<()> {
    let fields = Fields::read(value);
    match format {
        OutputFormat::Json => write_json_object(
            out,
            &[
                ("operation", value.get("operation")),
                (fields.ids_key, value.get(fields.ids_key)),
                ("count", value.get("count")),
                ("queued", value.get("queued")),
            ],
        ),
        OutputFormat::Csv => {
            csv::write_row(
                out,
                ["operation", &snake_case(fields.ids_key), "count", "queued"],
            )?;
            csv::write_row(
                out,
                [
                    fields.operation.as_str(),
                    &fields.ids.join(";"),
                    &fields.count,
                    Mode::Csv.flag(fields.queued),
                ],
            )
        }
        OutputFormat::Table => {
            let ids_header = format!("{} IDs", title_noun(fields.ids_key));
            let row = vec![
                fields.operation,
                fields.ids.join(", "),
                fields.count,
                Mode::Table.flag(fields.queued).to_owned(),
            ];
            write_table(
                out,
                &["Operation", &ids_header, "Count", "Queued"],
                vec![row],
                width,
            )
        }
    }
}

/// The exit note of a receipt: a queued one is pending until checked.
pub(super) fn outcome(value: &Value) -> Outcome {
    let fields = Fields::read(value);
    if fields.queued {
        Outcome::Pending(format!(
            "queued; check with prowlarr commands get {}",
            fields.ids.join(" ")
        ))
    } else {
        Outcome::Success
    }
}

/// `downloadClientIds` becomes `Download Client`.
fn title_noun(ids_key: &str) -> String {
    snake_case(ids_key.strip_suffix("Ids").unwrap_or(ids_key))
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Writes pretty JSON with the keys in the given order, which a `serde_json`
/// map would sort.
fn write_json_object(out: &mut impl Write, object: &[(&str, Option<&Value>)]) -> io::Result<()> {
    writeln!(out, "{{")?;
    let last = object.len().saturating_sub(1);
    for (index, (key, value)) in object.iter().enumerate() {
        let key = serde_json::to_string(key)?;
        let value =
            serde_json::to_string_pretty(value.unwrap_or(&Value::Null))?.replace('\n', "\n  ");
        let comma = if index == last { "" } else { "," };
        writeln!(out, "  {key}: {value}{comma}")?;
    }
    writeln!(out, "}}")
}
