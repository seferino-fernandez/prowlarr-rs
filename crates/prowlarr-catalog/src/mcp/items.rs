//! Result envelopes: a collection with its paging, and an opaque body.

use prowlarr_core::models::{RecordPage, SortDirection, UnknownFields};
use schemars::JsonSchema;
use serde::Serialize;

use super::views::Projection;

/// Structured MCP result for a collection, with the paging of a paged read.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Items<T> {
    /// Returned collection items.
    pub items: Vec<T>,
    /// Number of returned items.
    pub count: usize,
    /// One-based page number of a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Requested page size of a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    /// Records matching a paged read across every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_records: Option<u64>,
    /// Field Prowlarr sorted a paged read by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_key: Option<String>,
    /// Direction Prowlarr sorted a paged read in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_direction: Option<SortDirection>,
    /// Other properties Prowlarr sent with a paged read, as it sent them.
    #[serde(default, skip_serializing_if = "UnknownFields::is_empty")]
    pub extra: UnknownFields,
}

impl<T> From<Vec<T>> for Items<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            count: items.len(),
            items,
            page: None,
            page_size: None,
            total_records: None,
            sort_key: None,
            sort_direction: None,
            extra: UnknownFields::default(),
        }
    }
}

impl<T> Items<T> {
    /// These items with the paging of a paged read; a negative value is left
    /// out.
    #[must_use]
    pub fn paged(
        self,
        page: Option<i32>,
        page_size: Option<i32>,
        total_records: Option<i32>,
    ) -> Self {
        Self {
            page: page.and_then(|value| u32::try_from(value).ok()),
            page_size: page_size.and_then(|value| u32::try_from(value).ok()),
            total_records: total_records.and_then(|value| u64::try_from(value).ok()),
            ..self
        }
    }

    /// These items with the order Prowlarr sorted them in.
    #[must_use]
    pub fn sorted(self, sort_key: Option<String>, sort_direction: Option<SortDirection>) -> Self {
        Self {
            sort_key,
            sort_direction,
            ..self
        }
    }

    /// These items with the page properties this client does not model.
    #[must_use]
    pub fn with_extra(self, extra: UnknownFields) -> Self {
        Self { extra, ..self }
    }
}

impl<S: From<F>, F> Items<Projection<S, F>> {
    /// Each record as its summary, or whole when `verbose`.
    #[must_use]
    pub fn project(records: Vec<F>, verbose: bool) -> Self {
        records
            .into_iter()
            .map(|record| {
                if verbose {
                    Projection::Full(record)
                } else {
                    Projection::Summary(record.into())
                }
            })
            .collect::<Vec<_>>()
            .into()
    }

    /// Each record of `page` as its summary, or whole when `verbose`, with
    /// the page's paging.
    #[must_use]
    pub fn project_page(page: RecordPage<F>, verbose: bool) -> Self {
        Self::project(page.records, verbose).paged(
            Some(page.page.get()),
            Some(page.page_size.get()),
            i32::try_from(page.total_records).ok(),
        )
    }
}

/// Structured MCP result for an upstream provider action with an opaque body.
#[derive(Debug, Serialize, JsonSchema)]
pub struct OpaqueResult {
    /// Provider action result.
    pub result: serde_json::Value,
}
