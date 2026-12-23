//! The formats a command result can be written in.

use clap::ValueEnum;

use super::View;

/// Output format for CLI commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OutputFormat {
    /// Human-readable table (default).
    Table,
    /// JSON (pretty-printed).
    Json,
    /// CSV with a header row.
    Csv,
}

impl OutputFormat {
    /// Whether `view` can be written in this format; checked before any
    /// request so an unsupported format never costs a call.
    pub(crate) const fn supports(self, view: &View) -> bool {
        match view {
            View::Lines => !matches!(self, Self::Csv),
            View::Rows { .. }
            | View::Detail
            | View::Fields { .. }
            | View::Columns { .. }
            | View::Nested { .. }
            | View::Receipt => true,
        }
    }

    /// The name `--output` takes for this format.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}
