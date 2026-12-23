#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

//! Debug tracing contracts for every core request.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use prowlarr_core::models::{Tag, TagId};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Error, Method, ProwlarrClient, SecretString};
use serde_json::json;
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::EnvFilter;

const API_KEY: &str = "trace-api-key-7f3c9a";
const REQUEST_MARKER: &str = "request-body-marker-5d17";
const RESPONSE_MARKER: &str = "response-body-marker-9a42";

/// Shared in-memory sink for formatted tracing output.
#[derive(Clone, Default)]
struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl CapturedLogs {
    fn text(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl io::Write for CapturedLogs {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Installs a thread-local subscriber with the CLI's `prowlarr_core` filter.
fn capture() -> (CapturedLogs, DefaultGuard) {
    let captured = CapturedLogs::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("prowlarr_core=debug"))
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    (captured, tracing::subscriber::set_default(subscriber))
}

/// A client sending this file's own API key, so that key can be looked for in
/// the captured output.
fn client_for(server: &InMemory) -> ProwlarrClient {
    ProwlarrClient::builder()
        .api_key(SecretString::from(API_KEY))
        .transport(server.clone())
        .build()
        .unwrap()
}

/// Checks that `server` received exactly `expected`, as method and path.
fn assert_requests(server: &InMemory, expected: &[(Method, &str)]) {
    let requests = server.requests();
    assert_eq!(
        requests
            .iter()
            .map(|request| (request.method.clone(), request.path.as_str()))
            .collect::<Vec<_>>(),
        expected
    );
}

fn assert_absent(output: &str, needle: &str) {
    assert!(
        !output.contains(needle),
        "captured output leaked {needle:?}: {output}"
    );
}

#[tokio::test]
async fn successful_request_emits_one_debug_event() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/status",
        200,
        &json!({"appName": "Prowlarr"}),
    );
    let client = client_for(&server);
    let (captured, _guard) = capture();

    client.system().status().await.unwrap();

    assert_requests(&server, &[(Method::GET, "/api/v1/system/status")]);
    let output = captured.text();
    assert_eq!(output.lines().count(), 1, "expected one event: {output}");
    assert!(
        output.contains(r#"DEBUG call{method=GET route="/api/v1/system/status"}: prowlarr_core"#),
        "the event must sit inside the request span: {output}"
    );
    assert!(output.contains("request completed"), "{output}");
    assert!(output.contains("status=200"), "{output}");
    assert!(output.contains("elapsed_ms="), "{output}");
    assert_absent(&output, API_KEY);
}

#[tokio::test]
async fn non_success_status_still_emits_event_with_status() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/status",
        500,
        &json!({"message": RESPONSE_MARKER}),
    );
    let client = client_for(&server);
    let (captured, _guard) = capture();

    let error = client.system().status().await.unwrap_err();

    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 500),
        "{error:?}"
    );
    let output = captured.text();
    assert_eq!(output.lines().count(), 1, "expected one event: {output}");
    assert!(output.contains("method=GET"), "{output}");
    assert!(
        output.contains(r#"route="/api/v1/system/status""#),
        "{output}"
    );
    assert!(output.contains("status=500"), "{output}");
    assert_absent(&output, RESPONSE_MARKER);
    assert_absent(&output, API_KEY);
}

#[tokio::test]
async fn api_key_value_never_appears_in_output() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/health", 200, &json!([]));
    let client = client_for(&server);
    let (captured, _guard) = capture();

    client.system().health().await.unwrap();

    assert_requests(&server, &[(Method::GET, "/api/v1/health")]);
    let output = captured.text();
    assert!(output.contains(r#"route="/api/v1/health""#), "{output}");
    assert_absent(&output, API_KEY);
    assert_absent(&output, "X-Api-Key");
}

#[tokio::test]
async fn request_and_response_bodies_never_appear_in_output() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/status",
        200,
        &json!({"appName": RESPONSE_MARKER}),
    );
    server.respond_json(
        Method::POST,
        "/api/v1/tag",
        200,
        &json!({"id": 17, "label": RESPONSE_MARKER}),
    );
    let client = client_for(&server);
    let body = Tag {
        label: Some(REQUEST_MARKER.to_string()),
        ..Tag::default()
    };
    let (captured, _guard) = capture();

    let status = client.system().status().await.unwrap();
    let created = client.tags().create(&body, ()).await.unwrap();

    assert_requests(
        &server,
        &[
            (Method::GET, "/api/v1/system/status"),
            (Method::POST, "/api/v1/tag"),
        ],
    );
    assert_eq!(status.app_name.as_deref(), Some(RESPONSE_MARKER));
    assert_eq!(created.label.as_deref(), Some(RESPONSE_MARKER));
    let output = captured.text();
    assert_eq!(output.lines().count(), 2, "expected two events: {output}");
    assert!(output.contains("method=POST"), "{output}");
    assert!(output.contains(r#"route="/api/v1/tag""#), "{output}");
    assert_absent(&output, REQUEST_MARKER);
    assert_absent(&output, RESPONSE_MARKER);
}

#[tokio::test]
async fn search_query_values_never_appear_in_output() {
    let server = InMemory::new();
    let query_marker = "trace-query-marker-2b8e41";
    server.respond_json(Method::GET, "/api/v1/search", 200, &json!([]));
    let client = client_for(&server);
    let (captured, _guard) = capture();

    client
        .search()
        .search(prowlarr_core::SearchQuery::new(query_marker))
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .query
            .iter()
            .any(|(key, value)| key == "query" && value == query_marker),
        "{:?}",
        requests[0].query
    );
    let output = captured.text();
    assert_eq!(output.lines().count(), 1);
    assert_absent(&output, query_marker);
    assert_absent(&output, API_KEY);
}

#[tokio::test]
async fn span_names_the_route_template_not_the_identifier() {
    let server = InMemory::new();
    server.respond(Method::DELETE, "/api/v1/tag/{id}", 200, "");
    let client = client_for(&server);
    let (captured, _guard) = capture();

    client
        .tags()
        .delete(TagId::new(48213).unwrap())
        .await
        .unwrap();

    assert_requests(&server, &[(Method::DELETE, "/api/v1/tag/48213")]);
    let output = captured.text();
    assert!(
        output.contains(r#"call{method=DELETE route="/api/v1/tag/{id}"}"#),
        "{output}"
    );
    assert!(output.contains("status=200"), "{output}");
    assert!(output.contains("elapsed_ms="), "{output}");
    assert_absent(&output, "48213");
    assert_absent(&output, API_KEY);
}
