use prowlarr_core::models::{
    AppProfile, Application, Backup, Command, CommandName, CustomFilter, DevelopmentConfig,
    DownloadClient, DownloadClientCategory, DownloadClientConfig, Health, History, HistoryPage,
    HostConfig, HostStatistics, Indexer, IndexerCapability, IndexerCategory, IndexerId,
    IndexerProxy, IndexerStatistics, IndexerStats, IndexerStatus, Log, LogFile, LogPage,
    Notification, Ping, ProviderField, ProviderMessage, ProviderTestAllResult,
    ProviderValidationFailure, Release, RestartResult, SelectOption, ShutdownResult, SystemStatus,
    Tag, TagDetails, Task, UiConfig, Update, UpdateChanges, UserAgentStatistics,
};
use rmcp::model::JsonObject;
use serde_json::Value;
use std::sync::Arc;

use super::output_schema;

type SchemaFn = fn() -> Arc<JsonObject>;

/// Pairs each model's `$defs` name with its schema function.
macro_rules! schemas {
    ($($model:ident $(<$id:ty>)?),* $(,)?) => {
        &[$((stringify!($model), output_schema::<$model $(<$id>)?>)),*]
    };
}

/// Models of what Prowlarr sends. They keep the properties they do not model,
/// so their schemas stay open. The schema function recognizes the model when a
/// tool returns it as the output root, where rmcp strips the title.
const TOLERANT_OBJECT_SCHEMAS: &[(&str, SchemaFn)] = schemas![
    AppProfile,
    Application,
    Backup,
    Command,
    CommandName,
    CustomFilter,
    DevelopmentConfig,
    DownloadClient,
    DownloadClientCategory,
    DownloadClientConfig,
    Health,
    History,
    HistoryPage,
    HostConfig,
    HostStatistics,
    Indexer,
    IndexerCapability,
    IndexerCategory,
    IndexerProxy,
    IndexerStatistics,
    IndexerStats,
    IndexerStatus,
    Log,
    LogFile,
    LogPage,
    Notification,
    Ping,
    ProviderField,
    ProviderMessage,
    ProviderTestAllResult<IndexerId>,
    ProviderValidationFailure,
    Release,
    RestartResult,
    SelectOption,
    ShutdownResult,
    SystemStatus,
    Tag,
    TagDetails,
    Task,
    UiConfig,
    Update,
    UpdateChanges,
    UserAgentStatistics,
];

/// Asserts that every object schema is closed, except tolerant models and
/// output objects that name no property, which must advertise
/// `additionalProperties: true`: closed, the latter would allow only `{}`.
pub(crate) fn assert_every_object_is_closed(schema: &Value, tool_name: &str, location: &str) {
    assert_object_schema(schema, tolerant_root(schema), tool_name, location);
}

fn tolerant_root(schema: &Value) -> Option<&'static str> {
    TOLERANT_OBJECT_SCHEMAS
        .iter()
        .find_map(|(name, schema_for)| {
            let mut expected = (*schema_for()).clone();
            super::close_object_map(&mut expected);
            (Value::Object(expected) == *schema).then_some(*name)
        })
}

fn assert_object_schema(schema: &Value, definition: Option<&str>, tool_name: &str, location: &str) {
    match schema {
        Value::Object(map) => {
            let is_object = map.get("type").and_then(Value::as_str) == Some("object")
                || map.contains_key("properties");
            if is_object {
                let shapeless = location == "output"
                    && !map.contains_key("properties")
                    && !map.contains_key("patternProperties");
                let tolerant = shapeless
                    || definition.is_some_and(|definition| {
                        TOLERANT_OBJECT_SCHEMAS
                            .iter()
                            .any(|(name, _schema)| *name == definition)
                    });
                assert_eq!(
                    map.get("additionalProperties"),
                    Some(&Value::Bool(tolerant)),
                    "{tool_name} {location} object schema {definition:?} must set \
                     additionalProperties to {tolerant}: {schema}"
                );
                assert!(
                    map.get("required").is_some_and(Value::is_array),
                    "{tool_name} {location} object lacks an explicit required array: {schema}"
                );
            }
            for (key, value) in map {
                match (key.as_str(), value) {
                    ("$defs" | "definitions", Value::Object(definitions)) => {
                        for (name, nested) in definitions {
                            assert_object_schema(nested, Some(name), tool_name, location);
                        }
                    }
                    _ => assert_object_schema(value, None, tool_name, location),
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_object_schema(item, None, tool_name, location);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
