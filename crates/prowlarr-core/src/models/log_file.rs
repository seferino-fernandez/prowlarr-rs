//! Log files available through Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes an available log file and the URLs used to access it.
pub struct LogFile {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::LogFileId>,
    /// Upstream `filename` property; missing and null both mean absent.
    pub filename: Option<String>,
    /// Upstream `lastWriteTime` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_write_time: Option<jiff::Timestamp>,
    /// Upstream `contentsUrl` property; missing and null both mean absent.
    pub contents_url: Option<String>,
    /// Upstream `downloadUrl` property; missing and null both mean absent.
    pub download_url: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
