//! Options and report types for an application sync check.

use serde::{Deserialize, Serialize};

use crate::client::CommandWaitOptions;
use crate::models::{
    ApplicationId, ApplicationSyncLevel, Command, IndexerId, ProviderTestResult, TagId,
};

/// Chooses whether [`Applications::sync_check`](crate::client::Applications::sync_check)
/// also runs an application indexer sync.
///
/// The default checks only and queues no command.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use prowlarr_core::CommandWaitOptions;
/// use prowlarr_core::client::{ApplicationSyncCheckOptions, ApplicationSyncRequest};
///
/// let check_only = ApplicationSyncCheckOptions::default();
/// let with_sync = ApplicationSyncCheckOptions {
///     sync: Some(ApplicationSyncRequest {
///         force_sync: false,
///         wait: CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(300))?,
///     }),
/// };
///
/// assert!(check_only.sync.is_none());
/// assert!(with_sync.sync.is_some());
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ApplicationSyncCheckOptions {
    /// Sync to run after the checks, or `None` to only check.
    pub sync: Option<ApplicationSyncRequest>,
}

/// Describes the application indexer sync that a sync check runs and waits for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ApplicationSyncRequest {
    /// Value sent as the command's `forceSync` argument.
    pub force_sync: bool,
    /// How to wait for the sync to finish.
    pub wait: CommandWaitOptions,
}

/// Reports application tests, tag eligibility, and an optional sync result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ApplicationSyncCheck {
    /// One entry per configured application, in Prowlarr's order.
    pub applications: Vec<ApplicationSyncEntry>,
    /// Enabled indexers that no application is eligible to receive.
    pub unsynced_indexers: Vec<IndexerSummary>,
    /// Last record read for the requested sync, or `None` when no sync was
    /// requested. Its `status` is `completed` only when the sync succeeded in
    /// time.
    pub sync: Option<Command>,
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
    /// fail validation. Messages for sensitive properties and URL credentials
    /// are redacted.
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
