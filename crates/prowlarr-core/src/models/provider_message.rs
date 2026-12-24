//! Status messages reported by provider implementations.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Reports a status message from a configured provider.
///
/// An absent message or JSON `null` becomes `None`, which is omitted on write.
pub struct ProviderMessage {
    /// Human-readable status message.
    pub message: Option<String>,
    /// Severity assigned to the message.
    pub r#type: Option<models::ProviderMessageType>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
