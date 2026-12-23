//! Table and CSV views: how the CLI projects an operation's redacted output.
//!
//! A view is data, never a renderer. It only ever receives the redacted JSON,
//! never the original typed result.

use serde_json::Value;

/// Presentation of the already redacted data in table and CSV formats.
#[derive(Clone, Copy, Debug)]
pub enum View {
    /// Project rows from the redacted value, with the same headers in both formats.
    Rows {
        /// Column labels.
        headers: &'static [&'static str],
        /// Cell projection; never receives the original typed result.
        rows: fn(&Value) -> Vec<Vec<String>>,
    },
    /// One resource as a field/value card: nested keys flattened to dotted
    /// paths, one CSV row with those paths as headers.
    Detail,
    /// Vertical field/value table, or one CSV row with wire-key headers.
    Fields {
        /// Wire keys and human-readable labels, in output order.
        fields: &'static [(&'static str, &'static str)],
    },
    /// One row per item of an array, or one row for any other value.
    Columns {
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// One row per item of the array under `key` of a wrapping object, such as
    /// a paged response's `records`; a bare array is projected itself.
    Nested {
        /// Wire key of the wrapped array.
        key: &'static str,
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// A [`Receipt`](crate::Receipt): one row of its operation, ids, count and
    /// whether it is queued.
    Receipt,
    /// One log line per output line.
    Lines,
}

/// One table column: the wire key it reads, its label, and how its cell renders.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    key: &'static str,
    label: &'static str,
    cell: Cell,
}

/// How a column turns the value under its key into a cell.
#[derive(Debug, Clone, Copy)]
enum Cell {
    /// The scalar as text; an array or object as compact JSON; missing or null as empty.
    Value,
    /// Each array item as a value cell, joined with the separator; a non-array as a value cell.
    List(&'static str),
    /// A value cell whose number a table rounds for reading.
    Rounded,
}

impl Column {
    /// Creates a column showing the value under `key` as a plain cell.
    #[must_use]
    pub const fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            cell: Cell::Value,
        }
    }

    /// Creates a column joining the array under `key` with `separator`.
    #[must_use]
    pub const fn list(key: &'static str, label: &'static str, separator: &'static str) -> Self {
        Self {
            key,
            label,
            cell: Cell::List(separator),
        }
    }

    /// Creates a column whose number is rounded to one decimal in tables only.
    ///
    /// [`Column::cell`] keeps the exact value.
    #[must_use]
    pub const fn rounded(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            cell: Cell::Rounded,
        }
    }

    /// Returns whether tables round the column's number to one decimal.
    #[must_use]
    pub const fn is_rounded(&self) -> bool {
        matches!(self.cell, Cell::Rounded)
    }

    /// Returns the wire key the column reads.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Returns the column label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }

    /// Renders the cell this column shows for one item.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_catalog::Column;
    /// use serde_json::json;
    ///
    /// let name = Column::new("name", "Name");
    /// let tags = Column::list("tags", "Tags", ", ");
    /// let row = json!({ "name": "Example", "tags": [1, 2] });
    ///
    /// assert_eq!(name.cell(&row), "Example");
    /// assert_eq!(tags.cell(&row), "1, 2");
    /// ```
    #[must_use]
    pub fn cell(&self, item: &Value) -> String {
        let value = item.get(self.key);
        match self.cell {
            Cell::Value | Cell::Rounded => value_cell(value),
            Cell::List(separator) => match value {
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|element| value_cell(Some(element)))
                    .collect::<Vec<_>>()
                    .join(separator),
                other => value_cell(other),
            },
        }
    }
}

/// Renders one JSON value as a table cell.
///
/// Scalars render as text, arrays and objects render as compact JSON, and
/// missing or `null` values render as an empty string.
#[must_use]
pub fn value_cell(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(value)) => value.clone(),
        Some(Value::Bool(value)) => value.to_string(),
        Some(Value::Number(value)) => value.to_string(),
        Some(value @ (Value::Array(_) | Value::Object(_))) => value.to_string(),
    }
}
