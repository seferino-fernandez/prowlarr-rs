//! Configuration fields exposed by provider implementations.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes one configurable field exposed by a provider implementation.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct ProviderField {
    /// Display order within the provider configuration form.
    pub order: Option<i32>,
    /// Stable property name used by the provider implementation.
    pub name: Option<String>,
    /// User-facing field label.
    pub label: Option<String>,
    /// Unit displayed beside numeric values.
    pub unit: Option<String>,
    /// Guidance displayed with the field.
    pub help_text: Option<String>,
    /// Warning displayed with the field.
    pub help_text_warning: Option<String>,
    /// Documentation URL for the field.
    pub help_link: Option<String>,
    /// Heterogeneous field value encoded as JSON.
    pub value: Option<serde_json::Value>,
    /// Form control type used to edit the value.
    pub r#type: Option<String>,
    /// Whether the field is shown only when advanced settings are visible.
    pub advanced: Option<bool>,
    /// Choices available when the field uses a select control.
    pub select_options: Option<Vec<models::SelectOption>>,
    /// Provider action that dynamically supplies select choices.
    pub select_options_provider_action: Option<String>,
    /// Form section containing the field.
    pub section: Option<String>,
    /// Condition used by Prowlarr to hide the field.
    pub hidden: Option<String>,
    /// Sensitivity classification used to mask the value.
    pub privacy: Option<models::PrivacyLevel>,
    /// Placeholder displayed when the field has no value.
    pub placeholder: Option<String>,
    /// Whether a numeric field accepts fractional values.
    pub is_float: Option<bool>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for ProviderField {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted_provider("ProviderField", self, formatter)
    }
}
