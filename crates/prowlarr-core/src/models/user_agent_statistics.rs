//! Query and grab statistics grouped by client user agent.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Summarizes query and grab counts for one client user agent.
pub struct UserAgentStatistics {
    /// Upstream `userAgent` property; missing and null both mean absent.
    pub user_agent: Option<String>,
    /// Upstream `numberOfQueries` property.
    pub number_of_queries: Option<i32>,
    /// Upstream `numberOfGrabs` property.
    pub number_of_grabs: Option<i32>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
