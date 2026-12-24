//! One page of a list that Prowlarr has no paging for.

use serde::{Deserialize, Serialize};

use super::{Page, PageSize};

/// Contains one page of a list that Prowlarr only returns whole.
///
/// The client reads the whole list but decodes only the records on the page,
/// so a record that does not match its documented shape fails only the page
/// it is on.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPage<T> {
    /// One-based number of this page.
    pub page: Page,
    /// Most records a page holds.
    pub page_size: PageSize,
    /// Records in the list across every page, after any filter.
    pub total_records: usize,
    /// Records on this page, in Prowlarr's order; empty past the last page.
    pub records: Vec<T>,
}
