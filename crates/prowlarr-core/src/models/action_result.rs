//! Empty acknowledgements returned by action endpoints.

use serde::{Deserialize, Serialize};

/// Represents an action result that accepts no JSON properties.
///
/// # Examples
///
/// ```
/// use prowlarr_core::models::ActionResult;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// assert_eq!(
///     serde_json::to_value(ActionResult::default())?,
///     serde_json::json!({})
/// );
/// let unexpected = serde_json::json!({ "unexpected": true });
/// assert!(serde_json::from_value::<ActionResult>(unexpected).is_err());
/// # Ok(())
/// # }
/// ```
#[serde_with::skip_serializing_none]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ActionResult {}
