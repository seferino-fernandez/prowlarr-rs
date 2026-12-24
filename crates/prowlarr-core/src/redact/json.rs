//! Masks credentials in JSON that goes into an error or `Debug` output.

use std::borrow::Cow;

use super::free_text::redact_free_text;
use super::{MASKED_VALUE, is_sensitive_key};
use crate::models::UnknownFields;

/// Whether a provider field's `privacy` name marks its value as a secret:
/// `password`, `apiKey`, or a level this client does not recognize.
pub(super) fn is_secret_privacy_name(privacy: &str) -> bool {
    !matches!(privacy, "normal" | "userName")
}

/// Recursively masks credentials embedded in JSON.
///
/// Provider-field objects with `privacy` set to `password`, `apiKey`, or an
/// unrecognized level have their `value` replaced. Values under
/// credential-like keys are masked, and every string gets the free-text
/// rules of [`redact_text`](super::redact_text).
pub(super) fn redact_json(value: &mut serde_json::Value) {
    redact_json_with(value, &redact_free_text);
}

/// Applies structural masking and the supplied per-string masking pass.
pub(super) fn redact_json_with(
    value: &mut serde_json::Value,
    redact_string: &impl Fn(&str) -> Cow<'_, str>,
) {
    match value {
        serde_json::Value::Array(values) => {
            for item in values {
                redact_json_with(item, redact_string);
            }
        }
        serde_json::Value::Object(object) => {
            let secret = object
                .get("privacy")
                .and_then(serde_json::Value::as_str)
                .is_some_and(is_secret_privacy_name);
            if secret && object.contains_key("value") {
                let _old = object.insert(
                    "value".to_string(),
                    serde_json::Value::String(MASKED_VALUE.to_string()),
                );
            }
            for (key, member) in object {
                if is_sensitive_key(key) && !member.is_null() {
                    *member = serde_json::Value::String(MASKED_VALUE.to_string());
                } else {
                    redact_json_with(member, redact_string);
                }
            }
        }
        serde_json::Value::String(string) => {
            let redacted = match redact_string(string) {
                Cow::Borrowed(_) => None,
                Cow::Owned(redacted) => Some(redacted),
            };
            if let Some(redacted) = redacted {
                *string = redacted;
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

/// Writes `value` as `Debug` output named `name`, with its credentials and
/// every value in `unknown`, its unmodelled properties, masked.
pub(crate) fn fmt_redacted_provider<T: serde::Serialize>(
    name: &str,
    value: &T,
    unknown: &UnknownFields,
    formatter: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
    match serde_json::to_value(value) {
        Ok(mut json) => {
            redact_json(&mut json);
            for (key, _) in unknown {
                if let Some(property) = json.get_mut(key) {
                    *property = serde_json::Value::String(MASKED_VALUE.to_string());
                }
            }
            formatter.debug_tuple(name).field(&json).finish()
        }
        Err(_) => formatter
            .debug_tuple(name)
            .field(&"[REDACTION FAILED]")
            .finish(),
    }
}
