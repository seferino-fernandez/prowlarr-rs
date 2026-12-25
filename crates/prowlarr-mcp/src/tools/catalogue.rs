//! The MCP adapter over the operation catalogue: every tool, its schemas and
//! its handler come from [`prowlarr_catalog::visit`], built once into a
//! per-tool entry table rather than with rmcp's `#[tool]` macro and router.
//!
//! This is the only code that turns an operation's result into a tool result.
//! The JSON moves into the structured content without a copy, and its text is
//! serialized once.

use std::any::TypeId;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use prowlarr_catalog::mcp::{McpOperation, NoArgs};
use prowlarr_catalog::{Visitor, visit};
use rmcp::handler::server::common::{schema_for_empty_input, schema_for_input};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, JsonObject, Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde_json::Value;

use super::arguments::decode;
use super::handler::AppTools;
use super::schema::{close_object_map, output_schema};
use super::types::ToolError;

/// A running tool call.
pub(super) type ToolFuture<'a> = Pin<Box<dyn Future<Output = CallToolResult> + Send + 'a>>;

/// A decoded tool call.
pub(super) struct Call<'a> {
    /// What it does, such as `delete Prowlarr indexer 7`.
    pub(super) action: String,
    /// Runs it.
    pub(super) run: ToolFuture<'a>,
}

/// Decodes a tool's arguments into the call that runs it, or says what is wrong
/// with them.
pub(super) type Prepare = for<'a> fn(&'a AppTools, &Value) -> Result<Call<'a>, String>;

/// One tool: its advertised definition and the facts every call checks.
pub(super) struct ToolEntry {
    /// The tool as advertised, its schemas closed.
    pub(super) tool: Tool,
    /// The argument names its input schema declares.
    pub(super) declared_keys: Box<[Box<str>]>,
    /// Whether its policy asks the caller to confirm.
    pub(super) needs_confirm: bool,
    /// Whether its policy only reads.
    pub(super) read_only: bool,
    /// Decodes its arguments and builds the call.
    pub(super) prepare: Prepare,
}

/// One entry for every catalogue operation the MCP server exposes, in
/// catalogue order.
pub(super) fn entries() -> Vec<(&'static str, ToolEntry)> {
    struct Entries(Vec<(&'static str, ToolEntry)>);
    impl Visitor for Entries {
        fn mcp<O: McpOperation>(&mut self) {
            if let Some((name, tool)) = tool::<O>() {
                self.0.push((name, entry::<O>(tool)));
            }
        }
    }
    let mut entries = Entries(Vec::new());
    visit(&mut entries);
    entries.0
}

fn entry<O: McpOperation>(mut tool: Tool) -> ToolEntry {
    close_object_map(Arc::make_mut(&mut tool.input_schema));
    if let Some(output) = tool.output_schema.as_mut() {
        close_object_map(Arc::make_mut(output));
    }
    let declared_keys = tool
        .input_schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|properties| properties.keys().map(|key| key.as_str().into()))
        .collect();
    ToolEntry {
        tool,
        declared_keys,
        needs_confirm: O::SPEC.policy.needs_confirmation(),
        read_only: O::SPEC.policy.read_only,
        prepare: prepare::<O>,
    }
}

/// Decodes the arguments of operation `O`, with any body in them, and builds
/// the call that runs it.
fn prepare<'a, O: McpOperation>(
    tools: &'a AppTools,
    arguments: &Value,
) -> Result<Call<'a>, String> {
    let read_only = O::SPEC.policy.read_only;
    let args = decode::<O::Args>(arguments)?;
    let (params, shape) =
        O::params(args).map_err(|failure| ToolError::of(failure, read_only).to_string())?;
    Ok(Call {
        action: O::action(&params),
        run: Box::pin(async move {
            match O::handle_tool(&tools.client, params, shape).await {
                Ok(result) => tool_result(result),
                Err(failure) => ToolError::of(failure, read_only).into_result(),
            }
        }),
    })
}

/// The tool an operation's MCP face and policy describe.
///
/// The title is set both at the top level and in the annotations, because
/// clients read either one.
fn tool<O: McpOperation>() -> Option<(&'static str, Tool)> {
    let face = O::SPEC.mcp.face()?;
    let policy = O::SPEC.policy;
    Some((
        face.name,
        Tool::new_with_raw(face.name, Some(face.description.get()), input::<O::Args>())
            .with_title(O::SPEC.title)
            .with_raw_output_schema(output_schema::<O::Result>())
            .with_annotations(ToolAnnotations::from_raw(
                Some(O::SPEC.title.into()),
                Some(policy.read_only),
                policy.destructive,
                Some(policy.idempotent),
                Some(policy.open_world),
            )),
    ))
}

/// The input schema of a tool with arguments `A`; a tool without input
/// advertises the empty object schema.
#[expect(
    clippy::expect_used,
    reason = "every catalogue parameter type has an object root, checked by the inventory test"
)]
fn input<A: JsonSchema + 'static>() -> Arc<JsonObject> {
    if TypeId::of::<A>() == TypeId::of::<NoArgs>() {
        schema_for_empty_input()
    } else {
        schema_for_input::<Parameters<A>>().expect("tool input schema has an object root")
    }
}

/// Builds a successful tool result from an operation's JSON result.
///
/// The JSON moves into the structured content, and the text content
/// is that JSON serialized once. No `Json<T>` wrapper re-serializes it.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place a structured result is built"
)]
pub(super) fn tool_result(result: Value) -> CallToolResult {
    CallToolResult::structured(result)
}

#[cfg(test)]
mod tests {
    use prowlarr_core::Method;
    use prowlarr_core::testing::InMemory;
    use serde_json::{Value, json};

    use super::{entries, tool_result};
    use crate::tools::test_support::{assert_sent, call_tool, tools_for};

    #[test]
    fn exactly_the_destructive_tools_need_confirmation() {
        let entries = entries();
        let confirm: Vec<&str> = entries
            .iter()
            .filter(|(_name, entry)| entry.needs_confirm)
            .map(|(name, _entry)| *name)
            .collect();
        for (name, entry) in &entries {
            let destructive = entry
                .tool
                .annotations
                .as_ref()
                .and_then(|annotations| annotations.destructive_hint);
            assert_eq!(entry.needs_confirm, destructive == Some(true), "{name}");
        }
        for name in [
            "prowlarr_delete_provider",
            "prowlarr_bulk_delete_providers",
            "prowlarr_run_command",
            "prowlarr_restart_system",
        ] {
            assert!(confirm.contains(&name), "{name}");
        }
        assert!(!confirm.contains(&"prowlarr_list_tags"));
    }

    /// The address of the heap buffer of the string under `key`.
    fn buffer(value: &Value, key: &str) -> *const u8 {
        value[key].as_str().expect("string member").as_ptr()
    }

    #[test]
    fn a_tool_result_moves_its_value_and_serializes_its_text_once() {
        let value = json!({
            "blob": "x".repeat(4096),
            "apiKey": "sentinel-secret",
        });
        let before = buffer(&value, "blob");

        let result = tool_result(value);

        let structured = result
            .structured_content
            .as_ref()
            .expect("structured content");
        // The same allocation: the value was moved, not cloned or
        // re-serialized through `Json<T>`.
        assert_eq!(buffer(structured, "blob"), before);
        assert_eq!(structured["apiKey"], "sentinel-secret");
        // One text block: the one compact serialization of that value.
        assert_eq!(result.content.len(), 1);
        let text = result.content[0].as_text().expect("text content");
        assert_eq!(
            text.text,
            serde_json::to_string(structured).expect("serializes")
        );
        assert_eq!(result.is_error, Some(false));
    }

    #[tokio::test]
    async fn a_called_tool_returns_prowlarrs_value_as_structured_content_and_one_text() {
        let server = InMemory::new();
        server.respond_json(
            Method::GET,
            "/api/v1/tag",
            200,
            &json!([{ "id": 1, "label": "apikey=sentinel-secret" }]),
        );
        let tools = tools_for(&server);

        let result = call_tool(&tools, "prowlarr_list_tags", json!({})).await;

        let structured = result
            .structured_content
            .as_ref()
            .expect("structured content");
        assert_eq!(
            structured,
            &json!({ "count": 1, "items": [{ "id": 1, "label": "apikey=sentinel-secret" }] })
        );
        assert_eq!(result.content.len(), 1);
        let text = result.content[0].as_text().expect("text content");
        assert_eq!(
            text.text,
            serde_json::to_string(structured).expect("serializes")
        );
        assert_sent(&server, &[("GET", "/api/v1/tag")]);
    }
}
