//! Indexers configured in Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures an indexer and describes its search and download capabilities.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct Indexer {
    /// Persisted indexer identifier.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::IndexerId>,
    /// User-facing indexer name.
    pub name: Option<String>,
    /// Configuration fields understood by the indexer implementation.
    pub fields: Option<Vec<models::ProviderField>>,
    /// User-facing name of the indexer implementation.
    pub implementation_name: Option<String>,
    /// Stable implementation identifier used by Prowlarr.
    pub implementation: Option<String>,
    /// Configuration contract implemented by this indexer definition.
    pub config_contract: Option<String>,
    /// Documentation URL for configuring the indexer.
    pub info_link: Option<String>,
    /// Status message reported by the indexer implementation.
    pub message: Option<models::ProviderMessage>,
    /// Numeric tag identifiers assigned to the indexer.
    pub tags: Option<Vec<models::TagId>>,
    /// Preconfigured variants offered for this implementation.
    pub presets: Option<Vec<Indexer>>,
    /// Base URLs supported by the indexer definition.
    pub indexer_urls: Option<Vec<String>>,
    /// Obsolete base URLs retained for configuration migration.
    pub legacy_urls: Option<Vec<String>>,
    /// Name of the indexer definition backing this configuration.
    pub definition_name: Option<String>,
    /// Human-readable description of the indexer.
    pub description: Option<String>,
    /// Primary language of releases from the indexer.
    pub language: Option<String>,
    /// Character encoding used by indexer responses.
    pub encoding: Option<String>,
    /// Whether Prowlarr may query this indexer.
    pub enable: Option<bool>,
    /// Whether grabs should redirect through the indexer.
    pub redirect: Option<bool>,
    /// Whether the indexer supports RSS synchronization queries.
    pub supports_rss: Option<bool>,
    /// Whether the indexer supports interactive searches.
    pub supports_search: Option<bool>,
    /// Whether the implementation supports redirected grabs.
    pub supports_redirect: Option<bool>,
    /// Whether search results can be fetched in pages.
    pub supports_pagination: Option<bool>,
    /// Application profile controlling permitted search modes.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub app_profile_id: Option<models::AppProfileId>,
    /// Download protocol provided by the indexer.
    pub protocol: Option<models::DownloadProtocol>,
    /// Membership requirements for accessing the indexer.
    pub privacy: Option<models::IndexerPrivacy>,
    /// Search parameters, categories, and limits advertised by the indexer.
    pub capabilities: Option<models::IndexerCapability>,
    /// Selection priority used when multiple indexers return a release.
    pub priority: Option<i32>,
    /// Download client selected for grabs from this indexer.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub download_client_id: Option<models::DownloadClientId>,
    /// UTC time when the indexer was added to Prowlarr.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub added: Option<jiff::Timestamp>,
    /// Failure and temporary disablement state for the indexer.
    pub status: Option<models::IndexerStatus>,
    /// Normalized name used to sort indexer lists.
    pub sort_name: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for Indexer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted_provider("Indexer", self, &self.extra, formatter)
    }
}
