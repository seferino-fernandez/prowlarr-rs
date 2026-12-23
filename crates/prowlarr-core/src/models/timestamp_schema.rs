//! JSON Schema for [`jiff::Timestamp`] fields.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

/// Stands in for [`jiff::Timestamp`] in `#[schemars(with = "...")]`, because
/// schemars implements `JsonSchema` only for Jiff 0.2.
///
/// The schema is an inline RFC 3339 `date-time` string, matching how a
/// timestamp serializes.
pub struct TimestampSchema;

impl JsonSchema for TimestampSchema {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Timestamp".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "jiff::Timestamp".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "format": "date-time"
        })
    }
}
