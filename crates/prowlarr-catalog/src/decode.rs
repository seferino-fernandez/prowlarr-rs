//! Says why submitted JSON does not decode, without repeating a submitted
//! value, because a value may be a credential.

use serde_json::error::Category;

/// Error kinds whose message quotes a submitted value before `, expected ...`.
const VALUE_QUOTING_KINDS: [&str; 4] = [
    "invalid type",
    "invalid value",
    "invalid length",
    "unknown variant",
];

/// Error kinds whose message holds only key names, or text this client wrote.
const PLAIN_KINDS: [&str; 3] = ["missing field", "duplicate field", "invalid input for"];

/// Describes a decoding error by the path of the part that failed, the
/// reason, and the position when the JSON was text.
///
/// A message that is not one of serde's own can quote the submitted value, so
/// `other` decides what stands for it.
pub fn describe(
    error: &serde_path_to_error::Error<serde_json::Error>,
    other: impl FnOnce(&str) -> String,
) -> String {
    let source = error.inner();
    let full = source.to_string();
    let position = if source.line() > 0 {
        format!(" at line {} column {}", source.line(), source.column())
    } else {
        String::new()
    };
    let message = full.strip_suffix(&position).unwrap_or(&full);
    let reason = match source.classify() {
        // Text that is not JSON has a position but no path.
        Category::Io | Category::Syntax | Category::Eof => return full,
        Category::Data => reason(message).unwrap_or_else(|| other(message)),
    };
    let path = error.path().to_string();
    // The path of an unknown field ends in the name the reason already gives.
    let path = if reason.starts_with("unknown field ") {
        path.rsplit_once('.').map_or("", |(parent, _name)| parent)
    } else {
        path.as_str()
    };
    if matches!(path, "" | ".") {
        format!("{reason}{position}")
    } else {
        format!("{path}: {reason}{position}")
    }
}

/// `message` without any submitted value, or `None` when it is not a text
/// that serde or this client writes.
fn reason(message: &str) -> Option<String> {
    if PLAIN_KINDS.iter().any(|kind| message.starts_with(kind)) {
        return Some(message.to_string());
    }
    // The quoted text can itself hold `, expected `, and what follows it can't.
    let (quoted, expected) = match message.rsplit_once(", expected ") {
        Some((quoted, expected)) => (quoted, Some(expected)),
        None => (message, None),
    };
    let named = if quoted.starts_with("unknown field ") {
        quoted
    } else {
        VALUE_QUOTING_KINDS
            .into_iter()
            .find(|kind| message.starts_with(kind))?
    };
    Some(expected.map_or_else(
        || named.to_string(),
        |expected| format!("{named}; expected {expected}"),
    ))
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
                "invalid type: string \"a, expected SENTINEL\", expected i32",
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
            (
                "unknown field `enabled`, expected one of `ids`, `enable`",
                "unknown field `enabled`; expected one of `ids`, `enable`",
            ),
            ("missing field `id`", "missing field `id`"),
        ] {
            assert_eq!(reason(message).as_deref(), Some(expected));
        }
        assert_eq!(reason("bad timestamp SENTINEL"), None);
    }
}
