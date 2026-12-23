//! Checks and decodes a tool call's arguments against the tool's input
//! schema. Error text names schema paths and expected types, never a
//! submitted value, because a value may be a credential.

use serde::de::DeserializeOwned;
use serde_json::Value;

/// The serde error kinds whose message quotes the submitted value before
/// `, expected ...`.
const VALUE_QUOTING_KINDS: [&str; 5] = [
    "invalid type",
    "invalid value",
    "invalid length",
    "unknown variant",
    "unknown field",
];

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
    serde_path_to_error::deserialize(arguments).map_err(|error| {
        let reason = reason(&error.inner().to_string());
        let path = error.path().to_string();
        if path == "." {
            format!("invalid_arguments: {reason}")
        } else {
            format!("invalid_arguments: {path}: {reason}")
        }
    })
}

/// `message` with any quoted submitted value dropped.
fn reason(message: &str) -> String {
    let kind = VALUE_QUOTING_KINDS
        .into_iter()
        .find(|kind| message.starts_with(kind));
    match (kind, message.split_once(", expected ")) {
        (Some(kind), Some((_value, expected))) => format!("{kind}; expected {expected}"),
        (Some(kind), None) => kind.to_string(),
        (None, _) => message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::reason;

    #[test]
    fn a_quoted_value_is_dropped_and_the_expectation_kept() {
        for (message, expected) in [
            (
                "invalid type: string \"SENTINEL\", expected i32",
                "invalid type; expected i32",
            ),
            (
                "invalid value: integer `-1`, expected a positive id",
                "invalid value; expected a positive id",
            ),
            ("invalid length 3, expected 2", "invalid length; expected 2"),
            (
                "unknown variant `SENTINEL`, expected `ascending` or `descending`",
                "unknown variant; expected `ascending` or `descending`",
            ),
            ("missing field `id`", "missing field `id`"),
        ] {
            assert_eq!(reason(message), expected);
        }
    }
}
