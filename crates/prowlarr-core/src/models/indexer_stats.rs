//! Indexer statistics grouped by indexer, user agent, and host.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Aggregate statistics report containing indexer, user-agent, and host rows.
pub struct IndexerStats {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::IndexerStatsId>,
    /// Upstream `indexers` property; missing and null both mean absent.
    pub indexers: Option<Vec<models::IndexerStatistics>>,
    /// Upstream `userAgents` property; missing and null both mean absent.
    pub user_agents: Option<Vec<models::UserAgentStatistics>>,
    /// Upstream `hosts` property; missing and null both mean absent.
    pub hosts: Option<Vec<models::HostStatistics>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
