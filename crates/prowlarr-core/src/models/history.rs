//! Indexer queries and grabs recorded in Prowlarr's history.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Records an indexer query or grab event in Prowlarr's history.
///
/// `Debug` output masks the credentials in its `data`.
pub struct History {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::HistoryId>,
    /// Upstream `indexerId` property.
    pub indexer_id: Option<models::Reference<models::IndexerId>>,
    /// Upstream `date` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub date: Option<jiff::Timestamp>,
    /// Upstream `downloadId` property; missing and null both mean absent.
    pub download_id: Option<String>,
    /// Upstream `successful` property.
    pub successful: Option<bool>,
    /// Upstream `eventType` property.
    pub event_type: Option<models::HistoryEventType>,
    /// Upstream `data` heterogeneous JSON; missing and null both mean absent.
    pub data: Option<std::collections::HashMap<String, serde_json::Value>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for History {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("History", self, formatter)
    }
}
