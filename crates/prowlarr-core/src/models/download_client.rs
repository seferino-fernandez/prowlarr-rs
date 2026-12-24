//! Download clients configured in Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures a service that receives downloads grabbed through Prowlarr.
pub struct DownloadClient {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::DownloadClientId>,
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
    pub presets: Option<Vec<DownloadClient>>,
    /// Upstream `enable` property.
    pub enable: Option<bool>,
    /// Upstream `protocol` property.
    pub protocol: Option<models::DownloadProtocol>,
    /// Upstream `priority` property.
    pub priority: Option<i32>,
    /// Upstream `categories` property; missing and null both mean absent.
    pub categories: Option<Vec<models::DownloadClientCategory>>,
    /// Upstream `supportsCategories` property.
    pub supports_categories: Option<bool>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for DownloadClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted_provider("DownloadClient", self, &self.extra, formatter)
    }
}
