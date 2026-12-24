//! Scheduled tasks managed by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes a scheduled task and its execution timing.
pub struct Task {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::TaskId>,
    /// Upstream `name` property; missing and null both mean absent.
    pub name: Option<String>,
    /// Upstream `taskName` property; missing and null both mean absent.
    pub task_name: Option<String>,
    /// Upstream `interval` property.
    pub interval: Option<i32>,
    /// Upstream `lastExecution` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_execution: Option<jiff::Timestamp>,
    /// Upstream `lastStartTime` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_start_time: Option<jiff::Timestamp>,
    /// Upstream `nextExecution` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub next_execution: Option<jiff::Timestamp>,
    /// Upstream `lastDuration` property.
    pub last_duration: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
