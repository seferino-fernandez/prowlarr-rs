//! The [`Redacted`] wrapper that every presentable value passes through.

#[cfg(feature = "schema")]
use std::borrow::Cow;
use std::marker::PhantomData;

use serde::Serialize;

use super::redact_json;

/// The single Masked value that replaces every credential in presented output.
pub const MASKED_VALUE: &str = "********";

/// Data of type `T` that has passed through redaction exactly once.
///
/// [`Redacted::new`] is the only constructor. It serializes the data and
/// redacts the resulting JSON, so a `Redacted<T>` can never hold unredacted
/// data. It serializes as that redacted JSON and, with the `schema` feature,
/// has exactly `T`'s JSON schema.
///
/// # Examples
///
/// ```
/// use prowlarr_core::redact::Redacted;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let data = serde_json::json!({
///     "fields": [{"privacy": "apiKey", "value": "test-key"}],
///     "username": "operator"
/// });
/// let redacted = Redacted::new(&data)?;
///
/// assert_eq!(redacted.as_value()["fields"][0]["value"], "********");
/// assert_eq!(redacted.as_value()["username"], "operator");
/// # Ok(())
/// # }
/// ```
pub struct Redacted<T> {
    value: serde_json::Value,
    _type: PhantomData<fn() -> T>,
}

impl<T: Serialize> Redacted<T> {
    /// Serializes `data` once and redacts the result once.
    ///
    /// A non-string value under a credential-like key becomes the string
    /// [`MASKED_VALUE`]; the result is never decoded back into `T`.
    ///
    /// # Errors
    ///
    /// Returns the [`serde_json::Error`] when `data` cannot be serialized to
    /// JSON, such as a map with non-string keys.
    pub fn new(data: &T) -> Result<Self, serde_json::Error> {
        let mut value = serde_json::to_value(data)?;
        redact_json(&mut value);
        Ok(Self {
            value,
            _type: PhantomData,
        })
    }
}

impl<T> Redacted<T> {
    /// Erases the original type without serializing or redacting the value again.
    ///
    /// This moves the existing JSON representation into a uniform output type.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::redact::Redacted;
    ///
    /// # fn main() -> Result<(), serde_json::Error> {
    /// let redacted = Redacted::new(&"apikey=secret")?;
    /// let erased: Redacted<serde_json::Value> = redacted.erase();
    /// assert_eq!(erased.as_value(), "apikey=********");
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn erase(self) -> Redacted<serde_json::Value> {
        Redacted {
            value: self.value,
            _type: PhantomData,
        }
    }

    /// Borrows the redacted JSON.
    #[must_use]
    pub const fn as_value(&self) -> &serde_json::Value {
        &self.value
    }

    /// Moves the redacted JSON out without copying, serializing or redacting
    /// it again.
    ///
    /// This is how an adapter hands the one redacted representation to its
    /// output, such as an MCP tool result, without a deep clone.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::redact::Redacted;
    ///
    /// # fn main() -> Result<(), serde_json::Error> {
    /// let redacted = Redacted::new(&serde_json::json!({"password": "hunter2"}))?;
    /// let value: serde_json::Value = redacted.into_value();
    /// assert_eq!(value["password"], "********");
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn into_value(self) -> serde_json::Value {
        self.value
    }
}

impl<T> std::fmt::Debug for Redacted<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("Redacted")
            .field(&self.value)
            .finish()
    }
}

impl<T> Serialize for Redacted<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(serializer)
    }
}

#[cfg(feature = "schema")]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Redacted<T> {
    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }

    fn inline_schema() -> bool {
        T::inline_schema()
    }
}
