//! Features and fixes included in an application update.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Lists the features and fixes included in an update.
///
/// Missing lists and JSON `null` both become `None`, which is omitted on write.
pub struct UpdateChanges {
    /// New features and improvements included in the update.
    pub new: Option<Vec<String>>,
    /// Bug fixes included in the update.
    pub fixed: Option<Vec<String>>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
