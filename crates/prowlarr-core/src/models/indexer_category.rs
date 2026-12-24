//! Search categories advertised by an indexer.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes a searchable indexer category and its nested subcategories.
pub struct IndexerCategory {
    /// Upstream `id` property.
    pub id: Option<super::CategoryId>,
    /// Upstream `name` property; missing and null both mean absent.
    pub name: Option<String>,
    /// Upstream `description` property; missing and null both mean absent.
    pub description: Option<String>,
    /// Upstream `subCategories` property; missing and null both mean absent.
    pub sub_categories: Option<Vec<IndexerCategory>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
