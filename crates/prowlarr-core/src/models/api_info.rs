//! API version information reported by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes the current API version and versions marked as deprecated.
pub struct ApiInfo {
    /// Upstream `current` property; missing and null both mean absent.
    pub current: Option<String>,
    /// Upstream `deprecated` property; missing and null both mean absent.
    pub deprecated: Option<Vec<String>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
