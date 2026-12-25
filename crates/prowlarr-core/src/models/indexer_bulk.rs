//! Bulk changes applied to indexers.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
/// Applies operational and seeding settings to multiple indexers.
///
/// A key that is none of these fields is an error, because Prowlarr ignores it
/// and answers as if the change was made.
pub struct IndexerBulk {
    /// Required positive resource IDs; always serialized, including an empty list.
    pub ids: Vec<models::IndexerId>,
    /// Upstream `tags` property; missing and null both mean absent.
    pub tags: Option<Vec<models::TagId>>,
    /// Upstream `applyTags` property.
    pub apply_tags: Option<models::ApplyTags>,
    /// Upstream `enable` property; missing and null both mean absent.
    pub enable: Option<bool>,
    /// Upstream `appProfileId` property; missing and null both mean absent.
    pub app_profile_id: Option<models::AppProfileId>,
    /// Upstream `priority` property; missing and null both mean absent.
    pub priority: Option<i32>,
    /// Upstream `minimumSeeders` property; missing and null both mean absent.
    pub minimum_seeders: Option<i32>,
    /// Upstream `seedRatio` property; missing and null both mean absent.
    pub seed_ratio: Option<f64>,
    /// Upstream `seedTime` property; missing and null both mean absent.
    pub seed_time: Option<i32>,
    /// Upstream `packSeedTime` property; missing and null both mean absent.
    pub pack_seed_time: Option<i32>,
    /// Upstream `preferMagnetUrl` property; missing and null both mean absent.
    pub prefer_magnet_url: Option<bool>,
}
