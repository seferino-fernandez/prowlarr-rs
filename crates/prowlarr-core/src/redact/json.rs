//! Masks credentials in JSON that goes into an error or `Debug` output.

use std::borrow::Cow;

use super::free_text::redact_free_text;
use super::keys::is_credential_field_name;
use super::{MASKED_VALUE, is_sensitive_key};
use crate::models::MaskForDebug;

/// Whether a provider field's `privacy` name marks its value as a secret:
/// `password`, `apiKey`, or a level this client does not recognize.
fn is_secret_privacy_name(privacy: &str) -> bool {
    !matches!(privacy, "normal" | "userName")
}

/// Whether `object` is a provider field that holds a credential, by its
/// `privacy` or, because Prowlarr marks many credentials `normal`, by its
/// `name`.
pub(super) fn is_secret_field(object: &serde_json::Map<String, serde_json::Value>) -> bool {
    let text = |key| object.get(key).and_then(serde_json::Value::as_str);
    text("privacy").is_some_and(is_secret_privacy_name)
        || text("name").is_some_and(is_credential_field_name)
}

/// Recursively masks credentials embedded in JSON.
///
/// Provider-field objects that [hold a credential](is_secret_field) have
/// their `value` replaced. Values under credential-like keys are masked, and every string gets the free-text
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
            if object.contains_key("value") && is_secret_field(object) {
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

/// Writes `value` as `Debug` output named `name`, with its credentials, every
/// provider-field value and every property it does not model, nested ones
/// included, masked.
pub(crate) fn fmt_redacted_provider<T>(
    name: &str,
    value: &T,
    formatter: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result
where
    T: Clone + serde::Serialize + MaskForDebug,
{
    let mut value = value.clone();
    value.mask_for_debug();
    match serde_json::to_value(value) {
        Ok(mut json) => {
            redact_json(&mut json);
            formatter.debug_tuple(name).field(&json).finish()
        }
        Err(_) => formatter
            .debug_tuple(name)
            .field(&"[REDACTION FAILED]")
            .finish(),
    }
}
