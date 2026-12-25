//! Checks and decodes a tool call's arguments against the tool's input
//! schema. Error text names schema paths and expected types, never a
//! submitted value, because a value may be a credential.

use prowlarr_catalog::decode::describe;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The refusal of the first argument key the input schema does not declare.
pub(super) fn undeclared_key(arguments: &Value, declared: &[Box<str>]) -> Option<String> {
    let key = arguments
        .as_object()?
        .keys()
        .find(|key| !declared.iter().any(|declared| **declared == **key))?;
    Some(if declared.is_empty() {
        format!("invalid_arguments: unknown argument \"{key}\"; this tool takes no arguments")
    } else {
        format!(
            "invalid_arguments: unknown argument \"{key}\"; expected one of: {}",
            declared.join(", ")
        )
    })
}

/// Decodes `arguments` into a tool's argument type.
///
/// # Errors
///
/// Returns an `invalid_arguments` message naming the failing schema path.
pub(super) fn decode<A: DeserializeOwned>(arguments: &Value) -> Result<A, String> {
    serde_path_to_error::deserialize(arguments)
        .map_err(|error| format!("invalid_arguments: {}", describe(&error, str::to_string)))
}
