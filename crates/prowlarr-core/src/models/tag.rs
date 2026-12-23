//! Reusable labels assigned to Prowlarr resources.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Associates a numeric identifier with a reusable label.
pub struct Tag {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::TagId>,
    /// Upstream `label` property; missing and null both mean absent.
    pub label: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}
