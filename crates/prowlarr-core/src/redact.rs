//! Keeps credentials out of logs.
//!
//! The client doesn't mask what Prowlarr sends, its error messages included.
//! These rules cover the text that ends up in logs: the `Display` and `Debug`
//! output of an [`Error`], and the `Debug` output of provider resources,
//! releases, history records and unknown fields. Provider fields whose `privacy` or name marks a
//! credential, values under credential-like keys, the user information of
//! `http` and `https` URLs, credentials in free text, and the secrets a
//! request carried all become `********`.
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
pub(crate) use self::json::fmt_redacted;
use self::keys::{is_sensitive_key, starts_with_ignore_ascii_case};
pub(crate) use self::secrets::{PreparedSecrets, source_secrets};

/// The single value that replaces every masked credential.
pub(crate) const MASKED_VALUE: &str = "********";

#[cfg(test)]
mod tests;
