//! Health checks reported by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Reports one health check result and its remediation link.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct Health {
    /// Persisted health result identifier.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::HealthId>,
    /// Component that produced the health result.
    pub source: Option<String>,
    /// Severity assigned to the result.
    pub r#type: Option<models::HealthCheckResult>,
    /// Human-readable explanation of the result.
    pub message: Option<String>,
    /// Documentation URL describing how to resolve the problem.
    pub wiki_url: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
