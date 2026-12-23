//! Diagnostic settings for a Prowlarr instance.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures diagnostic logging and event filtering for a Prowlarr instance.
pub struct DevelopmentConfig {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::DevelopmentConfigId>,
    /// Upstream `consoleLogLevel` property; missing and null both mean absent.
    pub console_log_level: Option<String>,
    /// Upstream `logSql` property.
    pub log_sql: Option<bool>,
    /// Upstream `logIndexerResponse` property.
    pub log_indexer_response: Option<bool>,
    /// Upstream `logRotate` property.
    pub log_rotate: Option<i32>,
    /// Upstream `filterSentryEvents` property.
    pub filter_sentry_events: Option<bool>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}
