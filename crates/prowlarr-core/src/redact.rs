//! Redacts credentials from data before it is shown.
//!
//! [`Redacted`] holds a value's presentable form, and the CLI and MCP render
//! every operation result from one; error messages take the separate
//! [`Error::public_message`] path. Its constructor serializes a value once
//! and masks every credential it can find in it.
//! Provider-field objects whose `privacy` marks a password, API key, or an
//! unrecognized level, values under credential-like keys, the user
//! information of `http` and `https` URLs, and credentials in free text all
//! become [`MASKED_VALUE`]. [`redact_text`] applies the free-text rules to
//! one string.
//!
//! Provider `test` and `action` results come back from the client already
//! scrubbed of the secrets in the submitted body, and `test_all` results
//! already have sensitive-property messages masked, so callers need no
//! endpoint knowledge. Redaction does not zero the original allocation.
//!
//! [`Redacted`]: crate::redact::Redacted
//! [`Error::public_message`]: crate::Error::public_message
//! [`MASKED_VALUE`]: crate::redact::MASKED_VALUE
//! [`redact_text`]: crate::redact::redact_text

mod free_text;
mod json;
mod keys;
mod redacted;
mod secrets;
mod url;

pub use self::free_text::redact_text;
pub(crate) use self::json::{fmt_redacted_provider, redact_json};
use self::keys::{is_sensitive_key, starts_with_ignore_ascii_case};
pub use self::redacted::{MASKED_VALUE, Redacted};
pub(crate) use self::secrets::{
    PreparedSecrets, redact_source_less_test_all_results, scrub_provider_test_all_results,
    scrub_provider_test_result, source_secrets,
};

#[cfg(test)]
mod tests;
