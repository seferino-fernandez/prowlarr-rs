//! Category mappings used by a download client.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Maps a download client's category name to Prowlarr category identifiers.
pub struct DownloadClientCategory {
    /// Upstream `clientCategory` property; missing and null both mean absent.
    pub client_category: Option<String>,
    /// Upstream `categories` property; missing and null both mean absent.
    pub categories: Option<Vec<i32>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
