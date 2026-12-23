//! Saved filters used by the Prowlarr UI.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Stores a named set of UI filter predicates.
pub struct CustomFilter {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CustomFilterId>,
    /// Upstream `type` property; missing and null both mean absent.
    pub r#type: Option<String>,
    /// Upstream `label` property; missing and null both mean absent.
    pub label: Option<String>,
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<Vec<std::collections::HashMap<String, serde_json::Value>>>")
    )]
    /// Upstream `filters` heterogeneous JSON; missing and null both mean absent.
    pub filters: Option<Vec<std::collections::HashMap<String, serde_json::Value>>>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}
