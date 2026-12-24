//! Query and grab statistics grouped by destination host.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Summarizes query and grab counts for one destination host.
pub struct HostStatistics {
    /// Upstream `host` property; missing and null both mean absent.
    pub host: Option<String>,
    /// Upstream `numberOfQueries` property.
    pub number_of_queries: Option<i32>,
    /// Upstream `numberOfGrabs` property.
    pub number_of_grabs: Option<i32>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
