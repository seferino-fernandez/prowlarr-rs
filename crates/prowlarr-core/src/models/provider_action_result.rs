//! Result returned by implementation-specific provider actions, scrubbed of the submitted secrets.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::redact::MASKED_VALUE;

/// Opaque JSON returned by a named provider action.
///
/// The wrapper preserves action-specific data while redacting it from
/// [`Debug`](std::fmt::Debug) output.
///
/// # Examples
///
/// ```
/// use prowlarr_core::models::ProviderActionResult;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let result: ProviderActionResult = serde_json::from_value(serde_json::json!({
///     "token": "secret",
///     "accepted": true
/// }))?;
/// assert_eq!(result.as_value()["accepted"], true);
/// assert!(!format!("{result:?}").contains("secret"));
/// # Ok(())
/// # }
/// ```
#[serde_with::skip_serializing_none]
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(transparent)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderActionResult(serde_json::Value);

impl ProviderActionResult {
    /// Borrows the action's JSON value, scrubbed of the submitted secrets.
    #[must_use]
    pub const fn as_value(&self) -> &serde_json::Value {
        &self.0
    }

    /// Consumes the wrapper and returns the action's JSON value, scrubbed of the
    /// submitted secrets.
    #[must_use]
    pub fn into_value(self) -> serde_json::Value {
        self.0
    }
}

impl fmt::Debug for ProviderActionResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProviderActionResult")
            .field("value", &MASKED_VALUE)
            .finish()
    }
}
