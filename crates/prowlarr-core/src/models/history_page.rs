//! Paginated history responses returned by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Contains one page of [`History`](models::History) records and paging metadata.
pub struct HistoryPage {
    /// Upstream `page` property.
    pub page: Option<i32>,
    /// Upstream `pageSize` property.
    pub page_size: Option<i32>,
    /// Upstream `sortKey` property; missing and null both mean absent.
    pub sort_key: Option<String>,
    /// Upstream `sortDirection` property.
    pub sort_direction: Option<models::SortDirection>,
    /// Upstream `totalRecords` property.
    pub total_records: Option<i32>,
    /// Upstream `records` property; missing and null both mean absent.
    pub records: Option<Vec<models::History>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
