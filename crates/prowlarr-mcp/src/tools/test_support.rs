//! The one test harness for calling MCP tools.
//!
//! Every tool test talks JSON-RPC to an [`AppTools`] served over an in-memory
//! pipe, the way stdio serves it, and the core client answers from
//! [`InMemory`]. A call therefore takes the path a real request takes: message
//! framing, params decoding, the read-only gate, confirmation and the
//! response budget.

use prowlarr_core::testing::InMemory;
use prowlarr_core::{ProwlarrClient, SecretString};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, InputRequiredResult, JsonObject, Tool,
};
use rmcp::{ErrorData as McpError, ServiceExt};
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};

use super::handler::AppTools;
use super::schema::conformance::violation;
use crate::config::McpConfig;

/// The API key every test client sends, and so the one errors mask.
pub(crate) const API_KEY: &str = "test-key";

/// The legacy protocol version that introduced form elicitation.
pub(crate) const LEGACY_ELICITATION_PROTOCOL: &str = "2025-06-18";

/// The protocol version a legacy client negotiates with `initialize`.
const LEGACY_PROTOCOL: &str = "2025-11-25";

/// The first protocol version with stateless requests and confirmation.
const MODERN_PROTOCOL: &str = "2026-07-28";

/// The response budget of [`tools_for`]: 1 MiB, more than any test result
/// needs. The production default is 64 KiB.
const TEST_RESPONSE_BYTES: usize = 1024 * 1024;

/// The number of catalogue operations the MCP server exposes as tools.
pub(crate) fn catalogue_tool_count() -> usize {
    struct Count(usize);
    impl prowlarr_catalog::Visitor for Count {
        fn mcp<O: prowlarr_catalog::mcp::McpOperation>(&mut self) {
            self.0 = self.0.saturating_add(1);
        }
    }
    let mut count = Count(0);
    prowlarr_catalog::visit(&mut count);
    count.0
}

/// A client whose transport is `upstream`, with API key [`API_KEY`].
pub(crate) fn client_over(upstream: &InMemory) -> ProwlarrClient {
    ProwlarrClient::builder()
        .api_key(SecretString::from(API_KEY))
        .transport(upstream.clone())
        .build()
        .expect("test client builds")
}

/// Tools answered by `upstream` with a 1 MiB budget and otherwise the
/// production defaults.
pub(crate) fn tools_for(upstream: &InMemory) -> AppTools {
    tools_with_budget(upstream, TEST_RESPONSE_BYTES)
}

/// [`tools_for`] with a response budget of `max_response_bytes`.
pub(crate) fn tools_with_budget(upstream: &InMemory, max_response_bytes: usize) -> AppTools {
    tools_configured(
        upstream,
        &McpConfig {
            max_response_bytes,
            ..McpConfig::default()
        },
    )
}

/// [`tools_for`] in read-only mode.
pub(crate) fn read_only_tools(upstream: &InMemory) -> AppTools {
    tools_configured(
        upstream,
        &McpConfig {
            read_only: true,
            ..McpConfig::default()
        },
    )
}

/// Tools answered by `upstream` with the MCP settings `mcp`.
pub(crate) fn tools_configured(upstream: &InMemory, mcp: &McpConfig) -> AppTools {
    AppTools::new(client_over(upstream), mcp)
}

/// Every tool, sorted by name, schemas already closed.
pub(crate) fn all_tools(tools: &AppTools) -> &[Tool] {
    &tools.all_tools
}

/// The tool named `name`, schemas already closed.
pub(crate) fn tool<'a>(tools: &'a AppTools, name: &str) -> Option<&'a Tool> {
    tools.entries.get(name).map(|entry| &entry.tool)
}

/// What the client on a [`McpConnection`] tells the server about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Client {
    /// Negotiates the legacy protocol with `initialize`, so it cannot answer a
    /// confirmation.
    Legacy,
    /// Sends stateless modern requests declaring form elicitation, so it can
    /// answer a confirmation.
    Eliciting,
}

/// How a legacy client answers server-initiated `elicitation/create` requests.
#[derive(Clone, Debug)]
pub(crate) enum ElicitationResponder {
    /// Reply with `result: value`.
    Reply(Value),
    /// Reply with a JSON-RPC error.
    Error { code: i64, message: &'static str },
    /// Do not reply and advance paused Tokio time past the 5-minute TTL.
    Timeout,
}

/// The client end of one MCP connection, served over an in-memory pipe the
/// way stdio serves standard input and output.
pub(crate) struct McpConnection {
    tools: AppTools,
    client: Client,
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
    elicitation_responder: Option<ElicitationResponder>,
    elicitation_requests: Vec<Value>,
}

impl McpConnection {
    /// Serves `tools` on a fresh pipe and connects to it as `client`. A
    /// legacy client completes the `initialize` handshake first. The server
    /// task ends when the connection is dropped.
    pub(crate) async fn open(tools: &AppTools, client: Client) -> Self {
        match client {
            Client::Legacy => Self::open_legacy(tools, LEGACY_PROTOCOL, json!({}), None).await,
            Client::Eliciting => {
                let (reader, writer) = Self::spawn_server(tools);
                Self {
                    tools: tools.clone(),
                    client,
                    writer,
                    lines: BufReader::new(reader).lines(),
                    next_id: 1,
                    elicitation_responder: None,
                    elicitation_requests: Vec::new(),
                }
            }
        }
    }

    /// Serves `tools` on a fresh pipe and completes an `initialize` handshake
    /// with `protocol_version` and `capabilities`.
    pub(crate) async fn open_legacy(
        tools: &AppTools,
        protocol_version: &str,
        capabilities: Value,
        elicitation_responder: Option<ElicitationResponder>,
    ) -> Self {
        let (reader, writer) = Self::spawn_server(tools);
        let mut connection = Self {
            tools: tools.clone(),
            client: Client::Legacy,
            writer,
            lines: BufReader::new(reader).lines(),
            next_id: 1,
            elicitation_responder,
            elicitation_requests: Vec::new(),
        };
        let response = connection
            .send(
                "initialize",
                json!({
                    "protocolVersion": protocol_version,
                    "capabilities": capabilities,
                    "clientInfo": { "name": "test-client", "version": "0" }
                }),
            )
            .await;
        assert_eq!(
            response["result"]["protocolVersion"], protocol_version,
            "initialize is answered: {response}"
        );
        connection
            .write(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        connection
    }

    fn spawn_server(tools: &AppTools) -> (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>) {
        let (client_end, server_end) = tokio::io::duplex(1024 * 1024);
        let tools = tools.clone();
        tokio::spawn(async move {
            // A failed handshake reaches the test as a JSON-RPC error or a
            // closed pipe, so the error itself is not needed here.
            if let Ok(running) = tools.serve(server_end).await {
                drop(running.waiting().await);
            }
        });
        tokio::io::split(client_end)
    }

    /// Every `elicitation/create` `params` received from the server on this
    /// connection, in order.
    pub(crate) fn elicitation_requests(&self) -> &[Value] {
        &self.elicitation_requests
    }

    async fn write(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("server is reading");
    }

    /// Sends request `method` with `params` and returns the response carrying
    /// its id, answering any server-initiated `elicitation/create` requests
    /// along the way. An eliciting client carries its lifecycle metadata in
    /// `_meta` on every request.
    pub(crate) async fn send(&mut self, method: &str, params: Value) -> Value {
        let id = self.write_request(method, params).await;
        loop {
            let message = self.read().await;
            if message.get("method").and_then(Value::as_str) == Some("elicitation/create") {
                self.handle_elicitation_request(&message).await;
                continue;
            }
            if message["id"] == id {
                return message;
            }
        }
    }

    /// Sends `request` as `tools/call`, cancels it once the server asks to
    /// confirm it, and only then answers `answer`. The server never answers a
    /// cancelled call.
    pub(crate) async fn cancel_then_answer(
        &mut self,
        request: CallToolRequestParams,
        answer: Value,
    ) {
        let params = serde_json::to_value(request).expect("request serializes");
        let id = self.write_request("tools/call", params).await;
        let asked = self.read().await;
        assert_eq!(asked["method"], "elicitation/create", "{asked}");
        self.write(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": { "requestId": id }
        }))
        .await;
        self.write(&json!({ "jsonrpc": "2.0", "id": asked["id"], "result": answer }))
            .await;
    }

    /// Writes request `method` with `params` and returns its id.
    async fn write_request(&mut self, method: &str, mut params: Value) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        if self.client == Client::Eliciting {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": MODERN_PROTOCOL,
                "io.modelcontextprotocol/clientInfo": { "name": "test-client", "version": "0" },
                "io.modelcontextprotocol/clientCapabilities": { "elicitation": { "form": {} } }
            });
        }
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        id
    }

    /// The next message the server writes.
    async fn read(&mut self) -> Value {
        let line = self
            .lines
            .next_line()
            .await
            .expect("pipe reads")
            .expect("the server keeps the connection open");
        serde_json::from_str(&line).expect("server writes JSON")
    }

    async fn handle_elicitation_request(&mut self, message: &Value) {
        self.elicitation_requests.push(message["params"].clone());
        let request_id = message["id"].clone();
        match self.elicitation_responder.clone() {
            Some(ElicitationResponder::Reply(result)) => {
                self.write(&json!({
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": result,
                }))
                .await;
            }
            Some(ElicitationResponder::Error {
                code,
                message: error_message,
            }) => {
                self.write(&json!({
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "error": { "code": code, "message": error_message },
                }))
                .await;
            }
            Some(ElicitationResponder::Timeout) => {
                tokio::time::advance(std::time::Duration::from_secs(301)).await;
            }
            None => panic!("unexpected elicitation/create request: {message}"),
        }
    }

    /// Asserts a successful `result` of tool `name` matches its output schema.
    fn assert_conforms(&self, name: &str, result: &CallToolResult) {
        if result.is_error == Some(true) {
            return;
        }
        let Some(schema) = tool(&self.tools, name).and_then(|tool| tool.output_schema.as_ref())
        else {
            return;
        };
        let content = result
            .structured_content
            .as_ref()
            .unwrap_or_else(|| panic!("{name} advertises an output schema but returned none"));
        let found = violation(&Value::Object((**schema).clone()), content);
        assert_eq!(found, None, "{name} breaks its output schema: {content}");
    }

    /// The tools `tools/list` advertises.
    pub(crate) async fn list_tools(&mut self) -> Vec<Tool> {
        let response = self.send("tools/list", json!({})).await;
        let tools = response
            .get("result")
            .and_then(|result| result.get("tools"))
            .unwrap_or_else(|| panic!("tools/list is answered: {response}"))
            .clone();
        serde_json::from_value(tools).expect("tools decode")
    }

    /// Sends `request` as `tools/call` and decodes the answer. A successful
    /// result must match the tool's output schema: clients refuse one that
    /// does not.
    pub(crate) async fn call(
        &mut self,
        request: CallToolRequestParams,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.clone();
        let params = serde_json::to_value(request).expect("request serializes");
        let response = self.send("tools/call", params).await;
        if let Some(error) = response.get("error") {
            return Err(serde_json::from_value(error.clone()).expect("error decodes"));
        }
        let result = response
            .get("result")
            .unwrap_or_else(|| panic!("no result in response: {response}"))
            .clone();
        Ok(if result["resultType"] == "input_required" {
            CallToolResponse::InputRequired(
                serde_json::from_value::<InputRequiredResult>(result)
                    .expect("input-required result decodes"),
            )
        } else {
            let result =
                serde_json::from_value::<CallToolResult>(result).expect("tool result decodes");
            self.assert_conforms(&name, &result);
            CallToolResponse::Complete(result)
        })
    }
}

/// The tools `tools/list` advertises to `client`.
pub(crate) async fn list_tools(tools: &AppTools, client: Client) -> Vec<Tool> {
    McpConnection::open(tools, client).await.list_tools().await
}

/// `arguments` as the object a tool call carries.
pub(crate) fn arguments(arguments: Value) -> JsonObject {
    let Value::Object(object) = arguments else {
        panic!("tool arguments are an object, got {arguments}");
    };
    object
}

/// A `tools/call` request for tool `name` with `arguments`.
pub(crate) fn request(name: &str, arguments: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(name.to_string()).with_arguments(self::arguments(arguments))
}

/// Sends `request` from a fresh connection as `client`.
pub(crate) async fn call_as(
    tools: &AppTools,
    client: Client,
    request: CallToolRequestParams,
) -> Result<CallToolResponse, McpError> {
    McpConnection::open(tools, client).await.call(request).await
}

/// Calls tool `name` from a client that cannot confirm.
pub(crate) async fn call(
    tools: &AppTools,
    name: &str,
    arguments: Value,
) -> Result<CallToolResponse, McpError> {
    call_as(tools, Client::Legacy, request(name, arguments)).await
}

/// Calls tool `name` and returns its result, panicking on a protocol error or
/// a response that is not complete.
pub(crate) async fn call_tool(tools: &AppTools, name: &str, arguments: Value) -> CallToolResult {
    complete(call(tools, name, arguments).await)
}

/// The confirmation answer that accepts.
pub(crate) fn accept() -> Value {
    json!({"action": "accept", "content": {"confirm": true}})
}

/// The sealed state of an input-required `response`.
pub(crate) fn request_state(response: CallToolResponse) -> String {
    let CallToolResponse::InputRequired(input_required) = response else {
        panic!("expected an input-required response, got {response:?}");
    };
    input_required
        .request_state
        .expect("input-required result contains requestState")
}

/// `request` answering the confirmation sealed in `state` with `answer`.
pub(crate) fn answering(
    request: CallToolRequestParams,
    state: String,
    answer: Value,
) -> CallToolRequestParams {
    request
        .with_request_state(state)
        .with_input_responses(std::collections::BTreeMap::from([(
            "confirm".to_string(),
            answer,
        )]))
}

/// Calls destructive tool `name` from a client that can confirm: the first
/// round must ask for confirmation, and the accepted retry's result is
/// returned.
pub(crate) async fn call_confirmed(
    tools: &AppTools,
    name: &str,
    arguments: Value,
) -> CallToolResult {
    let request = request(name, arguments);
    let first = call_as(tools, Client::Eliciting, request.clone())
        .await
        .unwrap_or_else(|error| panic!("{name} asks for confirmation: {error:?}"));
    let state = request_state(first);
    complete(
        call_as(
            tools,
            Client::Eliciting,
            answering(request, state, accept()),
        )
        .await,
    )
}

/// The result a [`call`] completed with, panicking on a protocol error or a
/// response that is not complete.
pub(crate) fn complete(response: Result<CallToolResponse, McpError>) -> CallToolResult {
    let response = response.unwrap_or_else(|error| panic!("tools/call is answered: {error:?}"));
    let CallToolResponse::Complete(result) = response else {
        panic!("expected a complete response, got {response:?}");
    };
    result
}

/// The structured content of a successful tool result.
pub(crate) fn structured(result: CallToolResult) -> Value {
    assert_ne!(result.is_error, Some(true), "tool call failed: {result:?}");
    result
        .structured_content
        .expect("typed tools return structured content")
}

/// The text of a tool error.
pub(crate) fn error_text(result: &CallToolResult) -> String {
    assert_eq!(result.is_error, Some(true), "{result:?}");
    result
        .content
        .first()
        .and_then(|content| content.as_text())
        .map(|text| text.text.clone())
        .expect("a tool error carries one text block")
}

/// The method and path of every request `upstream` received, in order.
pub(crate) fn sent(upstream: &InMemory) -> Vec<(String, String)> {
    upstream
        .requests()
        .into_iter()
        .map(|request| (request.method.to_string(), request.path))
        .collect()
}

/// Asserts `upstream` received exactly `expected` (method, path) requests,
/// in order.
pub(crate) fn assert_sent(upstream: &InMemory, expected: &[(&str, &str)]) {
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(method, path)| ((*method).to_owned(), (*path).to_owned()))
        .collect();
    assert_eq!(sent(upstream), expected);
}

/// An [`InMemory`] Prowlarr that, like a mock server, checks on drop that it
/// received exactly the requests its [`Mock`]s expect and no request no mock
/// describes.
pub(crate) struct Upstream {
    memory: InMemory,
    mocks: std::sync::Mutex<Vec<Mock>>,
}

impl Upstream {
    /// A Prowlarr with no responses.
    pub(crate) fn new() -> Self {
        Self {
            memory: InMemory::new(),
            mocks: std::sync::Mutex::default(),
        }
    }

    fn mocks(&self) -> std::sync::MutexGuard<'_, Vec<Mock>> {
        self.mocks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Asserts every mock's expected request count and that every request
    /// matched a mock.
    pub(crate) fn verify(&self) {
        let requests = self.memory.requests();
        let mocks = self.mocks();
        for request in &requests {
            assert!(
                mocks.iter().any(|mock| mock.matches(request)),
                "no mock matches {} {} with body {:?}",
                request.method,
                request.path,
                request.body
            );
        }
        for mock in mocks.iter() {
            if let Some(times) = &mock.times {
                let count = requests
                    .iter()
                    .filter(|request| mock.matches(request))
                    .count();
                assert!(
                    times.contains(&count),
                    "{} {} was requested {count} times, expected {times:?}",
                    mock.method,
                    mock.path
                );
            }
        }
    }
}

impl std::ops::Deref for Upstream {
    type Target = InMemory;

    fn deref(&self) -> &InMemory {
        &self.memory
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.verify();
        }
    }
}

/// The status and body one [`Mock`] answers with.
pub(crate) struct Reply {
    status: u16,
    body: Vec<u8>,
}

impl Reply {
    /// An empty reply with `status`.
    pub(crate) fn new(status: u16) -> Self {
        Self {
            status,
            body: Vec::new(),
        }
    }

    /// The reply with `body` serialized as JSON.
    pub(crate) fn json(self, body: impl serde::Serialize) -> Self {
        Self {
            body: serde_json::to_vec(&body).expect("body serializes"),
            ..self
        }
    }

    /// The reply with the text `body`.
    pub(crate) fn text(self, body: impl Into<String>) -> Self {
        Self {
            body: body.into().into(),
            ..self
        }
    }
}

/// One expected request to an [`Upstream`] and its reply.
pub(crate) struct Mock {
    method: prowlarr_core::Method,
    path: String,
    body: Option<Value>,
    query: Option<Vec<(String, String)>>,
    reply: Reply,
    times: Option<std::ops::RangeInclusive<usize>>,
}

impl Mock {
    /// Matches `method` requests to the encoded `path`, such as
    /// `/api/v1/indexer/7`, answering 200 with no body.
    pub(crate) fn given(method: prowlarr_core::Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            body: None,
            query: None,
            reply: Reply::new(200),
            times: None,
        }
    }

    /// Matches only requests whose JSON body equals `body`.
    pub(crate) fn body_json(self, body: impl serde::Serialize) -> Self {
        Self {
            body: Some(serde_json::to_value(body).expect("body serializes")),
            ..self
        }
    }

    /// Matches only requests whose query pairs are exactly `pairs`, in order.
    pub(crate) fn query(self, pairs: &[(&str, &str)]) -> Self {
        Self {
            query: Some(
                pairs
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
            ),
            ..self
        }
    }

    /// Answers with `reply`.
    pub(crate) fn respond_with(self, reply: Reply) -> Self {
        Self { reply, ..self }
    }

    /// Expects exactly `times` matching requests, or a count in a range.
    pub(crate) fn expect(self, times: impl Into<Times>) -> Self {
        Self {
            times: Some(times.into().0),
            ..self
        }
    }

    /// Queues the reply on `upstream` and registers the expectation.
    pub(crate) fn mount(self, upstream: &Upstream) {
        upstream.memory.respond(
            self.method.clone(),
            route_template(&self.path),
            self.reply.status,
            self.reply.body.clone(),
        );
        upstream.mocks().push(self);
    }

    fn matches(&self, request: &prowlarr_core::testing::PreparedRequest) -> bool {
        request.method == self.method
            && request.path == self.path
            && self
                .query
                .as_ref()
                .is_none_or(|query| *query == request.query)
            && self.body.as_ref().is_none_or(|body| match &request.body {
                prowlarr_core::testing::PreparedBody::Json(bytes) => {
                    serde_json::from_slice::<Value>(bytes).ok().as_ref() == Some(body)
                }
                prowlarr_core::testing::PreparedBody::None
                | prowlarr_core::testing::PreparedBody::Multipart { .. }
                | _ => false,
            })
    }
}

/// The method spelled `name`, such as `GET`.
pub(crate) fn method_named(name: &str) -> prowlarr_core::Method {
    prowlarr_core::Method::from_bytes(name.as_bytes()).expect("a valid method name")
}

/// How many requests a [`Mock`] expects.
pub(crate) struct Times(std::ops::RangeInclusive<usize>);

impl From<usize> for Times {
    fn from(times: usize) -> Self {
        Self(times..=times)
    }
}

impl From<std::ops::RangeInclusive<usize>> for Times {
    fn from(times: std::ops::RangeInclusive<usize>) -> Self {
        Self(times)
    }
}

/// The route template core sends `path` under: identifying segments become
/// their placeholders.
///
/// [`InMemory`] keys replies by a `'static` template, and tests mount only a
/// handful, so the template is leaked rather than interned.
fn route_template(path: &str) -> &'static str {
    let segments: Vec<&str> = path.split('/').collect();
    let template: Vec<&str> = segments
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let previous = index
                .checked_sub(1)
                .and_then(|previous| segments.get(previous));
            match previous {
                Some(&"action") => "{name}",
                Some(&"file") if *segment != "update" => "{filename}",
                Some(&"update") => "{filename}",
                _ if !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()) => {
                    "{id}"
                }
                _ => segment,
            }
        })
        .collect();
    Box::leak(template.join("/").into_boxed_str())
}

mod tests {
    use super::{call_tool, tools_with_budget};
    use prowlarr_core::Method;
    use prowlarr_core::testing::InMemory;
    use serde_json::{Value, json};

    #[tokio::test]
    async fn harness_call_tool_applies_the_response_budget() {
        let upstream = InMemory::new();
        let tags: Vec<Value> = (1..=20)
            .map(|id| json!({ "id": id, "label": format!("tag-{id}") }))
            .collect();
        upstream.respond_json(Method::GET, "/api/v1/tag", 200, &json!(tags));
        let tools = tools_with_budget(&upstream, 300);

        let result = call_tool(&tools, "prowlarr_list_tags", json!({})).await;

        let text = result
            .content
            .first()
            .and_then(|content| content.as_text())
            .map(|text| text.text.as_str())
            .expect("the guarded result is a text block");
        let body: Value = serde_json::from_str(text).expect("the guard text is JSON");
        assert_eq!(body["error"], "response_too_large", "{body}");
        assert_eq!(body["limit"], 300, "{body}");
        assert_eq!(upstream.requests().len(), 1);
    }
}
