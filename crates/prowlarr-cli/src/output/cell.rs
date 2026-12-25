//! Cell text shared by tables and CSV.

use prowlarr_catalog::view::{Column, value_cell};
use serde_json::Value;

/// Where a cell is shown: tables are read by people, CSV by programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Table,
    Csv,
}

impl Mode {
    /// A boolean as `Yes`/`No` in a table and `true`/`false` in CSV.
    pub(super) const fn flag(self, value: bool) -> &'static str {
        match (self, value) {
            (Self::Table, true) => "Yes",
            (Self::Table, false) => "No",
            (Self::Csv, true) => "true",
            (Self::Csv, false) => "false",
        }
    }

    /// A field value: scalars as text, an array of scalars joined with `, `.
    /// Anything deeper is compact JSON; detail cards flatten it first.
    pub(super) fn text(self, value: Option<&Value>) -> String {
        match value {
            Some(Value::Bool(flag)) => self.flag(*flag).to_owned(),
            Some(Value::Array(items)) if items.iter().all(is_scalar) => items
                .iter()
                .map(|item| self.text(Some(item)))
                .collect::<Vec<_>>()
                .join(", "),
            other => value_cell(other),
        }
    }

    /// A column's cell for one item. A table shows a rounded column's number
    /// with one decimal; CSV keeps it exact.
    pub(super) fn column(self, column: &Column, item: &Value) -> String {
        let value = item.get(column.key());
        if let Some(Value::Bool(flag)) = value {
            return self.flag(*flag).to_owned();
        }
        match value.and_then(Value::as_f64) {
            Some(number) if self == Self::Table && column.is_rounded() => format!("{number:.1}"),
            _ => column.cell(item),
        }
    }
}

/// `text` as a terminal can safely show it: each line break and each other
/// control character becomes a space.
///
/// Prowlarr passes on text from indexers and applications, and an escape code
/// in it could clear the screen or restyle everything after it.
pub(crate) fn printable(text: &str) -> String {
    text.replace("\r\n", " ").replace(char::is_control, " ")
}

pub(super) const fn is_scalar(value: &Value) -> bool {
    !matches!(value, Value::Array(_) | Value::Object(_))
}

/// `indexerId`, `IndexerID` and `Failed Queries` become `indexer_id`,
/// `indexer_id` and `failed_queries`; dots are kept as path separators.
pub(super) fn snake_case(text: &str) -> String {
    let chars = text.chars().collect::<Vec<_>>();
    let mut snake = String::with_capacity(text.len());
    for (index, &current) in chars.iter().enumerate() {
        if current.is_ascii_uppercase() {
            let previous = index.checked_sub(1).and_then(|before| chars.get(before));
            let next = chars.get(index.saturating_add(1));
            let starts_word = previous.is_some_and(|previous| {
                previous.is_ascii_lowercase()
                    || previous.is_ascii_digit()
                    || (previous.is_ascii_uppercase() && next.is_some_and(char::is_ascii_lowercase))
            });
            if starts_word && !snake.ends_with('_') {
                snake.push('_');
            }
            snake.push(current.to_ascii_lowercase());
        } else if current.is_alphanumeric() || current == '.' {
            snake.push(current);
        } else if !snake.is_empty() && !snake.ends_with('_') {
            snake.push('_');
        }
    }
    while snake.ends_with('_') {
        snake.pop();
    }
    snake
}

#[cfg(test)]
mod tests {
    use super::snake_case;

    #[test]
    fn keys_and_labels_become_snake_case() {
        for (text, snake) in [
            ("id", "id"),
            ("indexerId", "indexer_id"),
            ("IndexerID", "indexer_id"),
            ("SyncLevel", "sync_level"),
            ("Failed Queries", "failed_queries"),
            ("Age (h)", "age_h"),
            ("trustCgnatIpAddresses", "trust_cgnat_ip_addresses"),
            ("settings.baseUrl", "settings.base_url"),
        ] {
            assert_eq!(snake_case(text), snake, "{text}");
        }
    }
}
