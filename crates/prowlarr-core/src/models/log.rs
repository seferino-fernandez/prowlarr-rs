//! Structured log events emitted by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Records one structured application log event.
pub struct Log {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::LogId>,
    /// Upstream `time` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub time: Option<jiff::Timestamp>,
    /// Upstream `exception` property; missing and null both mean absent.
    pub exception: Option<String>,
    /// Upstream `exceptionType` property; missing and null both mean absent.
    pub exception_type: Option<String>,
    /// Upstream `level` property; missing and null both mean absent.
    pub level: Option<String>,
    /// Upstream `logger` property; missing and null both mean absent.
    pub logger: Option<String>,
    /// Upstream `message` property; missing and null both mean absent.
    pub message: Option<String>,
    /// Upstream `method` property; missing and null both mean absent.
    pub method: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
