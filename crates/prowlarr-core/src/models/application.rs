//! Applications that receive indexer settings from Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures an application that receives indexer settings from Prowlarr.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct Application {
    /// Persisted application identifier.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ApplicationId>,
    /// User-facing application name.
    pub name: Option<String>,
    /// Configuration fields understood by the application implementation.
    pub fields: Option<Vec<models::ProviderField>>,
    /// User-facing name of the application implementation.
    pub implementation_name: Option<String>,
    /// Stable implementation identifier used by Prowlarr.
    pub implementation: Option<String>,
    /// Configuration contract implemented by this application definition.
    pub config_contract: Option<String>,
    /// Documentation URL for configuring the application.
    pub info_link: Option<String>,
    /// Status message reported by the application implementation.
    pub message: Option<models::ProviderMessage>,
    /// Numeric tag identifiers assigned to the application.
    pub tags: Option<Vec<models::TagId>>,
    /// Preconfigured variants offered for this implementation.
    pub presets: Option<Vec<Application>>,
    /// Policy used to synchronize Prowlarr indexers with the application.
    pub sync_level: Option<models::ApplicationSyncLevel>,
    /// Whether synchronization with the application is enabled.
    ///
    /// Output-only: Prowlarr derives this value from `sync_level` and ignores
    /// it on input. Change `sync_level` to enable or disable the application.
    pub enable: Option<bool>,
    /// Provider action used to test this configuration.
    pub test_command: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for Application {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted_provider("Application", self, &self.extra, formatter)
    }
}
