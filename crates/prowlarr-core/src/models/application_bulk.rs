//! Bulk changes applied to synchronized applications.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Applies tag and synchronization changes to multiple applications.
pub struct ApplicationBulk {
    /// Required positive resource IDs; always serialized, including an empty list.
    pub ids: Vec<models::ApplicationId>,
    /// Upstream `tags` property; missing and null both mean absent.
    pub tags: Option<Vec<models::TagId>>,
    /// Upstream `applyTags` property.
    pub apply_tags: Option<models::ApplyTags>,
    /// Upstream `syncLevel` property.
    pub sync_level: Option<models::ApplicationSyncLevel>,
}
