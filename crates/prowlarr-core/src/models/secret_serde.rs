//! Serializes secret model fields that Prowlarr expects back on save.
//!
//! [`SecretString`] has no `Serialize` impl, so a model that must send a
//! secret to the API exposes it here and nowhere else.

use crate::{ExposeSecret, SecretString};
use serde::Serializer;

/// Writes the exposed value of a secret field, or `null` for `None`.
///
/// Callers pair this with `skip_serializing_none`, so `None` never reaches
/// the wire.
#[expect(
    clippy::ref_option,
    reason = "serde's serialize_with passes the field by reference"
)]
pub(crate) fn serialize<S: Serializer>(
    secret: &Option<SecretString>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match secret {
        Some(secret) => serializer.serialize_str(secret.expose_secret()),
        None => serializer.serialize_none(),
    }
}
