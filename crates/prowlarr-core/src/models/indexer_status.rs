//! Failure and disablement status reported for an indexer.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Reports an indexer's failure history and temporary disablement window.
pub struct IndexerStatus {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<super::IndexerStatusId>,
    /// Upstream `indexerId` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub indexer_id: Option<models::IndexerId>,
    /// Upstream `disabledTill` UTC date-time; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub disabled_till: Option<jiff::Timestamp>,
    /// Upstream `mostRecentFailure` UTC date-time; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub most_recent_failure: Option<jiff::Timestamp>,
    /// Upstream `initialFailure` UTC date-time; missing and null both mean absent.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub initial_failure: Option<jiff::Timestamp>,
}
