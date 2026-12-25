//! Parameter shapes shared by many tools, and decoding of inline bodies.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::Failure;
use crate::decode::describe;

/// What a timestamp argument must be, named in every rejection.
const TIMESTAMP: &str = "an RFC 3339 timestamp";

/// Rejects text that is not a timestamp as a serde `invalid value`, so the
/// argument decoder drops the submitted text instead of echoing the parser's
/// message, which quotes it.
fn parse_timestamp<E: serde::de::Error>(text: &str) -> Result<jiff::Timestamp, E> {
    text.parse()
        .map_err(|_quotes_input| E::invalid_value(serde::de::Unexpected::Str(text), &TIMESTAMP))
}

/// Deserializes a required RFC 3339 timestamp argument.
///
/// # Errors
///
/// Returns an `invalid value` error when the text is not a timestamp.
pub fn timestamp<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<jiff::Timestamp, D::Error> {
    parse_timestamp(&String::deserialize(deserializer)?)
}

/// Deserializes an optional RFC 3339 timestamp argument; `null` reads as absent.
///
/// # Errors
///
/// Returns an `invalid value` error when the text is not a timestamp.
pub fn optional_timestamp<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<jiff::Timestamp>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| parse_timestamp(&text))
        .transpose()
}

/// Preserves the established ID-list item metadata when using core ID types.
/// The parameter's own description already documents what the IDs identify.
pub fn id_list_schema(schema: &mut schemars::Schema) {
    if let Some(items) = schema
        .get_mut("items")
        .and_then(serde_json::Value::as_object_mut)
    {
        items.remove("description");
    }
}

/// Parameters for a tool targeting one persisted resource.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdParams<Id> {
    /// Positive identifier of the persisted resource.
    pub id: Id,
}

/// Parameters carrying one complete typed request body.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyParams {
    /// Complete JSON request body.
    pub body: serde_json::Value,
}

/// Parameters targeting one persisted resource with a complete request body.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdBodyParams<Id> {
    /// Positive identifier of the persisted resource.
    pub id: Id,
    /// Complete JSON request body.
    pub body: serde_json::Value,
}

/// Parameters of a list tool whose only input chooses compact or full items.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerboseParams {
    /// Return full records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// Decodes a JSON body without including submitted content in an error.
///
/// # Errors
///
/// Returns [`Failure::Input`] naming `parameter`, `model` and what is wrong
/// where when the body does not decode.
pub fn decode_body<T: DeserializeOwned>(
    value: serde_json::Value,
    parameter: &str,
    model: &str,
) -> Result<T, Failure> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let reason = describe(&error, |_custom| "invalid value".to_string());
        Failure::Input(format!("invalid {parameter}: expected {model}: {reason}"))
    })
}
