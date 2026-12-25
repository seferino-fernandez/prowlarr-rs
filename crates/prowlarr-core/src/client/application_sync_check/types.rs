//! Report types for an application sync check.

use serde::{Deserialize, Serialize};

use crate::models::{ApplicationId, ApplicationSyncLevel, IndexerId, ProviderTestResult, TagId};

/// Reports application tests and tag eligibility.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ApplicationSyncCheck {
    /// One entry per configured application, in Prowlarr's order.
    pub applications: Vec<ApplicationSyncEntry>,
    /// Enabled indexers that no application is eligible to receive.
    pub unsynced_indexers: Vec<IndexerSummary>,
}

/// Describes one application's test result and the indexers it is eligible for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ApplicationSyncEntry {
    /// Persisted application identifier.
    pub id: ApplicationId,
    /// User-facing application name.
    pub name: Option<String>,
    /// Stable implementation identifier, such as `Sonarr`.
    pub implementation: Option<String>,
    /// Sync level that decides whether the application takes part in sync.
    pub sync_level: Option<ApplicationSyncLevel>,
    /// Tags assigned to the application, in its order.
    pub tags: Vec<TagSummary>,
    /// Test-all result for the application, or `None` when not tested.
    ///
    /// Prowlarr skips disabled applications and applications whose settings
    /// fail validation.
    pub test: Option<ProviderTestResult>,
    /// Enabled indexers the application is eligible to receive under tag
    /// eligibility, in Prowlarr's order.
    pub eligible_indexers: Vec<IndexerSummary>,
}

/// Identifies one tag by id and label.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TagSummary {
    /// Persisted tag identifier.
    pub id: TagId,
    /// Tag label, or `None` when Prowlarr reports no label for the id.
    pub label: Option<String>,
}

/// Identifies one indexer by id and name.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct IndexerSummary {
    /// Persisted indexer identifier.
    pub id: IndexerId,
    /// User-facing indexer name.
    pub name: Option<String>,
}
