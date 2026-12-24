//! Proxies applied to Prowlarr indexer requests.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures a proxy that Prowlarr can apply to indexer requests.
pub struct IndexerProxy {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::IndexerProxyId>,
    /// Upstream `name` property; missing and null both mean absent.
    pub name: Option<String>,
    /// Upstream `fields` property; missing and null both mean absent.
    pub fields: Option<Vec<models::ProviderField>>,
    /// Upstream `implementationName` property; missing and null both mean absent.
    pub implementation_name: Option<String>,
    /// Upstream `implementation` property; missing and null both mean absent.
    pub implementation: Option<String>,
    /// Upstream `configContract` property; missing and null both mean absent.
    pub config_contract: Option<String>,
    /// Upstream `infoLink` property; missing and null both mean absent.
    pub info_link: Option<String>,
    /// Upstream `message` property.
    pub message: Option<models::ProviderMessage>,
    /// Upstream `tags` property; missing and null both mean absent.
    pub tags: Option<Vec<models::TagId>>,
    /// Upstream `presets` property; missing and null both mean absent.
    pub presets: Option<Vec<IndexerProxy>>,
    /// Upstream `link` property; missing and null both mean absent.
    pub link: Option<String>,
    /// Upstream `onHealthIssue` property.
    pub on_health_issue: Option<bool>,
    /// Upstream `supportsOnHealthIssue` property.
    pub supports_on_health_issue: Option<bool>,
    /// Upstream `includeHealthWarnings` property.
    pub include_health_warnings: Option<bool>,
    /// Upstream `testCommand` property; missing and null both mean absent.
    pub test_command: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for IndexerProxy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted_provider("IndexerProxy", self, &self.extra, formatter)
    }
}
