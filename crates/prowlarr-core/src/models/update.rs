//! Application updates available to Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes an available or installed Prowlarr update.
pub struct Update {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::UpdateId>,
    /// Upstream `version` property; missing and null both mean absent.
    pub version: Option<String>,
    /// Upstream `branch` property; missing and null both mean absent.
    pub branch: Option<String>,
    /// Upstream `releaseDate` UTC date-time property.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub release_date: Option<jiff::Timestamp>,
    /// Upstream `fileName` property; missing and null both mean absent.
    pub file_name: Option<String>,
    /// Upstream `url` property; missing and null both mean absent.
    pub url: Option<String>,
    /// Upstream `installed` property.
    pub installed: Option<bool>,
    /// Upstream `installedOn` UTC date-time; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub installed_on: Option<jiff::Timestamp>,
    /// Upstream `installable` property.
    pub installable: Option<bool>,
    /// Upstream `latest` property.
    pub latest: Option<bool>,
    /// Upstream `changes` property.
    pub changes: Option<models::UpdateChanges>,
    /// Upstream `hash` property; missing and null both mean absent.
    pub hash: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
