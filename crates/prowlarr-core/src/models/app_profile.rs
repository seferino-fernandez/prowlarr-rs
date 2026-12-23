//! Search permissions shared by synchronized applications.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures which search modes and seeding requirements an application may use.
pub struct AppProfile {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::AppProfileId>,
    /// Upstream `name` property; missing and null both mean absent.
    pub name: Option<String>,
    /// Upstream `enableRss` property.
    pub enable_rss: Option<bool>,
    /// Upstream `enableAutomaticSearch` property.
    pub enable_automatic_search: Option<bool>,
    /// Upstream `enableInteractiveSearch` property.
    pub enable_interactive_search: Option<bool>,
    /// Upstream `minimumSeeders` property.
    pub minimum_seeders: Option<i32>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}
