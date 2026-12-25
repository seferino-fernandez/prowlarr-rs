//! Search results returned by Prowlarr indexers.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize, Serializer};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes a release returned by an indexer search.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
/// `Debug` output masks the credentials in its links.
pub struct Release {
    /// Prowlarr's identifier for this search result.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::ReleaseId>,
    /// Indexer-provided globally unique release identifier.
    pub guid: Option<String>,
    /// Whole age of the release in days.
    pub age: Option<i32>,
    /// Age of the release in hours.
    #[serde(default, serialize_with = "serialize_decimal")]
    pub age_hours: Option<f64>,
    /// Age of the release in minutes.
    #[serde(default, serialize_with = "serialize_decimal")]
    pub age_minutes: Option<f64>,
    /// Download size in bytes.
    pub size: Option<i64>,
    /// Number of files included in the release.
    pub files: Option<i32>,
    /// Number of times the release has been grabbed.
    pub grabs: Option<i32>,
    /// Identifier of the indexer that returned the release.
    pub indexer_id: Option<models::Reference<models::IndexerId>>,
    /// Display name of the indexer that returned the release.
    pub indexer: Option<String>,
    /// Release group reported by the indexer.
    pub sub_group: Option<String>,
    /// Hash used by the indexer to identify the release.
    pub release_hash: Option<String>,
    /// Original release title.
    pub title: Option<String>,
    /// Normalized title used to sort search results.
    pub sort_title: Option<String>,
    /// Associated `IMDb` title identifier.
    pub imdb_id: Option<i32>,
    /// Associated TMDB title identifier.
    pub tmdb_id: Option<i32>,
    /// Associated TVDB series identifier.
    pub tvdb_id: Option<i32>,
    /// Associated `TVmaze` series identifier.
    pub tv_maze_id: Option<i32>,
    /// UTC time when the indexer published the release.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub publish_date: Option<jiff::Timestamp>,
    /// URL of the indexer's comments page for the release.
    pub comment_url: Option<String>,
    /// URL used to download or grab the release.
    pub download_url: Option<String>,
    /// URL of the indexer's information page for the release.
    pub info_url: Option<String>,
    /// URL of poster artwork associated with the release.
    pub poster_url: Option<String>,
    /// Indexer-specific labels attached to the release.
    pub indexer_flags: Option<Vec<String>>,
    /// Indexer categories assigned to the release.
    pub categories: Option<Vec<models::IndexerCategory>>,
    /// Magnet URI for a torrent release.
    pub magnet_url: Option<String>,
    /// `BitTorrent` info hash for the release.
    pub info_hash: Option<String>,
    /// Number of torrent peers advertising a complete copy.
    pub seeders: Option<i32>,
    /// Number of torrent peers downloading the release.
    pub leechers: Option<i32>,
    /// Download protocol used by the release.
    pub protocol: Option<models::DownloadProtocol>,
    /// File name suggested by the indexer.
    pub file_name: Option<String>,
    /// Download client selected for this release.
    pub download_client_id: Option<models::Reference<models::DownloadClientId>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for Release {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("Release", self, formatter)
    }
}

/// Writes a decimal as Prowlarr does: a whole number has no `.0`.
#[expect(clippy::ref_option, reason = "serde passes a reference to the field")]
fn serialize_decimal<S: Serializer>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
    /// Every whole number up to this one converts to an integer exactly.
    const MAX_EXACT: f64 = 9_007_199_254_740_992.0;

    match value {
        #[expect(clippy::cast_possible_truncation, reason = "the guard keeps it exact")]
        Some(whole) if whole.fract() == 0.0 && whole.abs() <= MAX_EXACT => {
            serializer.serialize_i64(*whole as i64)
        }
        _ => value.serialize(serializer),
    }
}
