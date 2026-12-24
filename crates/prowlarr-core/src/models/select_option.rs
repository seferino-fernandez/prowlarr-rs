//! Choices exposed by provider select fields.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes one choice available for a provider select field.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct SelectOption {
    /// Numeric value sent when this option is selected.
    pub value: Option<i32>,
    /// User-facing name of the option.
    pub name: Option<String>,
    /// Display order within the select list.
    pub order: Option<i32>,
    /// Additional guidance displayed beside the option.
    pub hint: Option<String>,
    /// Parent option value for a dependent select list.
    pub parent_value: Option<i32>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
