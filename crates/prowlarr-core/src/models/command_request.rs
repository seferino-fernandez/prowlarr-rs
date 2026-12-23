//! Validated command request.
use crate::Error;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, fmt};
/// A validated background command.
#[serde_with::skip_serializing_none]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandRequest {
    name: String,
    #[serde(flatten)]
    arguments: BTreeMap<String, Value>,
}

impl CommandRequest {
    /// Creates a command request after validating its discriminant.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use prowlarr_core::models::CommandRequest;
    ///
    /// let request = CommandRequest::new("RefreshApplication", BTreeMap::new())?;
    /// assert_eq!(request.name(), "RefreshApplication");
    /// assert!(request.arguments().is_empty());
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request is sent when `name`
    /// is blank or an argument would overwrite the required `name` field.
    pub fn new(name: impl Into<String>, arguments: BTreeMap<String, Value>) -> crate::Result<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "name",
                message: "must not be blank".to_string(),
            });
        }
        if arguments.keys().any(|key| key.eq_ignore_ascii_case("name")) {
            return Err(Error::InvalidInput {
                field: "arguments",
                message: "must not contain the reserved key name".to_string(),
            });
        }
        Ok(Self { name, arguments })
    }

    /// Returns the command discriminant sent as `name`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the flattened command-specific arguments.
    #[must_use]
    pub fn arguments(&self) -> &BTreeMap<String, Value> {
        &self.arguments
    }
}

impl fmt::Debug for CommandRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CommandRequest")
            .field("name", &self.name)
            .field("argument_keys", &self.arguments.keys().collect::<Vec<_>>())
            .finish()
    }
}
