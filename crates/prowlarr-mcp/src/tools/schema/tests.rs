use super::close::close_object_schemas;
use crate::tools::test_support::{all_tools, tools_with_budget};
use prowlarr_core::testing::InMemory;
use rmcp::model::{JsonObject, ListToolsResult};
use serde_json::json;

/// Largest serialized input schema a tool may advertise.
const MAX_INPUT_SCHEMA_BYTES: usize = 4 * 1024;
/// Largest serialized output schema a tool may advertise.
const MAX_OUTPUT_SCHEMA_BYTES: usize = 8 * 1024;
/// Largest serialized `tools/list` result in default mode.
const MAX_TOOLS_LIST_BYTES: usize = 128 * 1024;

fn serialized_len(schema: &JsonObject) -> usize {
    serde_json::to_vec(schema).expect("schema serializes").len()
}

#[test]
fn every_tool_schema_fits_its_size_cap() {
    let tools = tools_with_budget(&InMemory::new(), 65_536);
    let mut oversized = Vec::new();
    for tool in all_tools(&tools) {
        let input = serialized_len(&tool.input_schema);
        if input > MAX_INPUT_SCHEMA_BYTES {
            oversized.push(format!(
                "{} inputSchema is {input} bytes, over {MAX_INPUT_SCHEMA_BYTES}",
                tool.name
            ));
        }
        let output = tool.output_schema.as_deref().map_or(0, serialized_len);
        if output > MAX_OUTPUT_SCHEMA_BYTES {
            oversized.push(format!(
                "{} outputSchema is {output} bytes, over {MAX_OUTPUT_SCHEMA_BYTES}",
                tool.name
            ));
        }
    }
    assert!(oversized.is_empty(), "{}", oversized.join("\n"));
}

#[test]
fn the_default_tools_list_fits_its_size_cap() {
    let tools = tools_with_budget(&InMemory::new(), 65_536);
    let list = ListToolsResult::with_all_items(all_tools(&tools).to_vec());
    let bytes = serde_json::to_vec(&list)
        .expect("tools/list serializes")
        .len();
    assert!(
        bytes < MAX_TOOLS_LIST_BYTES,
        "tools/list is {bytes} bytes, over {MAX_TOOLS_LIST_BYTES}"
    );
}

#[test]
fn closes_top_level_object() {
    let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
    close_object_schemas(&mut schema);
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!([]));
}

#[test]
fn closes_nested_object_and_defs() {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {"type": "object", "properties": {"x": {"type": "number"}}}
            }
        },
        "$defs": {"Inner": {"type": "object", "properties": {"y": {"type": "string"}}}}
    });
    close_object_schemas(&mut schema);
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!([]));
    assert_eq!(
        schema["properties"]["items"]["items"]["additionalProperties"],
        json!(false)
    );
    assert_eq!(
        schema["properties"]["items"]["items"]["required"],
        json!([])
    );
    assert_eq!(
        schema["$defs"]["Inner"]["additionalProperties"],
        json!(false)
    );
    assert_eq!(schema["$defs"]["Inner"]["required"], json!([]));
}

#[test]
fn closes_empty_no_arg_object() {
    let mut schema = json!({"type": "object", "properties": {}});
    close_object_schemas(&mut schema);
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!([]));
}

#[test]
fn inserts_empty_required_when_absent() {
    let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
    assert!(schema.get("required").is_none());
    close_object_schemas(&mut schema);
    assert_eq!(schema["required"], json!([]));
}

#[test]
fn preserves_existing_non_empty_required() {
    let mut schema = json!({
        "type": "object",
        "properties": {"id": {"type": "string"}},
        "required": ["id"]
    });
    close_object_schemas(&mut schema);
    assert_eq!(schema["required"], json!(["id"]));
    assert_eq!(schema["additionalProperties"], json!(false));
}

#[test]
fn preserves_existing_additional_properties() {
    let mut schema = json!({"type": "object", "additionalProperties": true});
    close_object_schemas(&mut schema);
    assert_eq!(schema["additionalProperties"], json!(true));
}
