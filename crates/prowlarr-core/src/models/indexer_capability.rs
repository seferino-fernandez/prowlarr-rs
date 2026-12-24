//! Search capabilities advertised by an indexer.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes the categories, limits, and search parameters supported by an indexer.
pub struct IndexerCapability {
    /// Upstream `id` property.
    pub id: Option<super::CategoryId>,
    /// Upstream `limitsMax` property; missing and null both mean absent.
    pub limits_max: Option<i32>,
    /// Upstream `limitsDefault` property; missing and null both mean absent.
    pub limits_default: Option<i32>,
    /// Upstream `categories` property; missing and null both mean absent.
    pub categories: Option<Vec<models::IndexerCategory>>,
    /// Upstream `supportsRawSearch` property.
    pub supports_raw_search: Option<bool>,
    /// Upstream `searchParams` property; missing and null both mean absent.
    pub search_params: Option<Vec<models::SearchParam>>,
    /// Upstream `tvSearchParams` property; missing and null both mean absent.
    pub tv_search_params: Option<Vec<models::TvSearchParam>>,
    /// Upstream `movieSearchParams` property; missing and null both mean absent.
    pub movie_search_params: Option<Vec<models::MovieSearchParam>>,
    /// Upstream `musicSearchParams` property; missing and null both mean absent.
    pub music_search_params: Option<Vec<models::MusicSearchParam>>,
    /// Upstream `bookSearchParams` property; missing and null both mean absent.
    pub book_search_params: Option<Vec<models::BookSearchParam>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
