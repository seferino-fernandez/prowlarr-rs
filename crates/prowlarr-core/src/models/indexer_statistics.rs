//! Query, grab, failure, and latency statistics for one indexer.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Statistics row for one indexer within an [`IndexerStats`](models::IndexerStats) report.
pub struct IndexerStatistics {
    /// Upstream `indexerId` property.
    pub indexer_id: Option<models::Reference<models::IndexerId>>,
    /// Upstream `indexerName` property; missing and null both mean absent.
    pub indexer_name: Option<String>,
    /// Upstream `averageResponseTime` property.
    pub average_response_time: Option<i32>,
    /// Upstream `averageGrabResponseTime` property.
    pub average_grab_response_time: Option<i32>,
    /// Upstream `numberOfQueries` property.
    pub number_of_queries: Option<i32>,
    /// Upstream `numberOfGrabs` property.
    pub number_of_grabs: Option<i32>,
    /// Upstream `numberOfRssQueries` property.
    pub number_of_rss_queries: Option<i32>,
    /// Upstream `numberOfAuthQueries` property.
    pub number_of_auth_queries: Option<i32>,
    /// Upstream `numberOfFailedQueries` property.
    pub number_of_failed_queries: Option<i32>,
    /// Upstream `numberOfFailedGrabs` property.
    pub number_of_failed_grabs: Option<i32>,
    /// Upstream `numberOfFailedRssQueries` property.
    pub number_of_failed_rss_queries: Option<i32>,
    /// Upstream `numberOfFailedAuthQueries` property.
    pub number_of_failed_auth_queries: Option<i32>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
