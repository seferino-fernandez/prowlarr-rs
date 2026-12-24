//! Keeps credentials out of error messages, logs and `Debug` output.
//!
//! The client doesn't mask the data it returns. These rules cover the text
//! this crate writes itself: upstream messages quoted in an [`Error`],
//! and the `Debug` output of provider resources and unknown fields.
//! Provider-field objects whose `privacy` marks a password, API key, or an
//! unrecognized level, values under credential-like keys, the user
//! information of `http` and `https` URLs, credentials in free text, and the
//! secrets a request carried all become `********`.
//!
//! [`redact_text`] applies the free-text rules to one string, for a caller
//! that writes Prowlarr's text to a log or a diagnostic.
//!
//! [`Error`]: crate::Error
//! [`redact_text`]: crate::redact::redact_text

mod free_text;
mod json;
mod keys;
mod secrets;
mod url;

pub use self::free_text::redact_text;
pub(crate) use self::json::fmt_redacted_provider;
use self::keys::{is_sensitive_key, starts_with_ignore_ascii_case};
pub(crate) use self::secrets::{PreparedSecrets, source_secrets};

/// The single value that replaces every masked credential.
pub(crate) const MASKED_VALUE: &str = "********";

#[cfg(test)]
mod tests;
