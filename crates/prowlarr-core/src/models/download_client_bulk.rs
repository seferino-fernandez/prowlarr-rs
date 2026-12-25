//! Bulk changes applied to download clients.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
/// Applies tag, enablement, and priority changes to multiple download clients.
///
/// A key that is none of these fields is an error, because Prowlarr ignores it
/// and answers as if the change was made.
pub struct DownloadClientBulk {
    /// Required positive resource IDs; always serialized, including an empty list.
    pub ids: Vec<models::DownloadClientId>,
    /// Upstream `tags` property; missing and null both mean absent.
    pub tags: Option<Vec<models::TagId>>,
    /// Upstream `applyTags` property.
    pub apply_tags: Option<models::ApplyTags>,
    /// Upstream `enable` property; missing and null both mean absent.
    pub enable: Option<bool>,
    /// Upstream `priority` property; missing and null both mean absent.
    pub priority: Option<i32>,
}
