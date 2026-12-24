//! Locale choices exposed by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Provides the display name and wire value for a localization choice.
pub struct LocalizationOption {
    /// Upstream `name` property; missing and null both mean absent.
    pub name: Option<String>,
    /// Upstream `value` property; missing and null both mean absent.
    pub value: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
