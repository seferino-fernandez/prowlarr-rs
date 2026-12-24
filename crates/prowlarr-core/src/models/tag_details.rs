//! Resource associations reported for a tag.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Lists the resources associated with a tag.
pub struct TagDetails {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::TagId>,
    /// Upstream `label` property; missing and null both mean absent.
    pub label: Option<String>,
    /// Upstream `notificationIds` property; missing and null both mean absent.
    pub notification_ids: Option<Vec<models::NotificationId>>,
    /// Upstream `indexerIds` property; missing and null both mean absent.
    pub indexer_ids: Option<Vec<models::IndexerId>>,
    /// Upstream `indexerProxyIds` property; missing and null both mean absent.
    pub indexer_proxy_ids: Option<Vec<models::IndexerProxyId>>,
    /// Upstream `applicationIds` property; missing and null both mean absent.
    pub application_ids: Option<Vec<models::ApplicationId>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
