//! Translation strings returned for Prowlarr's active locale.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Active Prowlarr UI translation strings.
#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Localization {
    /// Translation keys and their active localized values.
    #[serde(rename = "Strings")]
    pub strings: BTreeMap<String, String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
