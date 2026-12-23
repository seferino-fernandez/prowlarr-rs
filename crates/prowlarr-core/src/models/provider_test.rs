//! Validation outcomes returned when testing provider configurations.

use serde::{Deserialize, Serialize};

/// One safe diagnostic returned by Prowlarr provider validation.
#[serde_with::skip_serializing_none]
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderValidationFailure {
    /// Provider property rejected by validation.
    pub property_name: String,
    /// Human-readable validation message.
    pub error_message: String,
}

impl std::fmt::Debug for ProviderValidationFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderValidationFailure")
            .field("property_name", &self.property_name)
            .field("error_message", &crate::redact::MASKED_VALUE)
            .finish()
    }
}

/// Result of testing one candidate provider definition.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderTestResult {
    /// Whether Prowlarr accepted the candidate and its connection test.
    pub is_valid: bool,
    /// Safe validation diagnostics; empty when the test succeeds.
    #[serde(rename = "validationFailures")]
    pub failures: Vec<ProviderValidationFailure>,
}

impl ProviderTestResult {
    pub(crate) const fn valid() -> Self {
        Self {
            is_valid: true,
            failures: Vec::new(),
        }
    }

    pub(crate) fn invalid(failures: Vec<ProviderValidationFailure>) -> Self {
        Self {
            is_valid: false,
            failures,
        }
    }
}

/// Result of testing one saved provider during a test-all sweep.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderTestAllResult<Id> {
    /// Typed identifier of the saved provider.
    pub id: Id,
    /// Whether the provider passed validation and its connection test.
    pub is_valid: bool,
    /// Safe validation diagnostics for this provider.
    #[serde(rename = "validationFailures")]
    pub failures: Vec<ProviderValidationFailure>,
}
