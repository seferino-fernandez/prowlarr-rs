//! The kind-keyed provider tools for every kind through the production MCP
//! call path: JSON arguments to parameters, and the shape of each result. The
//! HTTP contract the parameters produce is tested once, in the catalogue.
//! Fixtures and expected projection keys are independent of the adapter's
//! projection implementation.

use super::coverage::Coverage;

use prowlarr_catalog::mcp::McpOperation;
use prowlarr_catalog::ops::providers::{
    BulkDeleteProviders, BulkEditProviders, CreateProvider, RunProviderAction, TestProvider,
    UpdateProvider,
};
use prowlarr_core::models::{Application, DownloadClient, Indexer, IndexerProxy, Notification};
use serde_json::{Value, json};

use super::provider_fixtures::{BulkFixture, Fixture};
use crate::tools::handler::AppTools;
use crate::tools::test_support::{
    Mock, Reply, Upstream, assert_sent, call_confirmed, call_tool, structured, tools_for,
};

use prowlarr_core::Method;
const LIST: &str = "prowlarr_list_providers";
const GET: &str = "prowlarr_get_provider";
const SCHEMA: &str = "prowlarr_get_provider_schema";
const CREATE: &str = "prowlarr_create_provider";
const UPDATE: &str = "prowlarr_update_provider";
const DELETE: &str = "prowlarr_delete_provider";
const TEST: &str = "prowlarr_test_provider";
const TEST_ALL: &str = "prowlarr_test_all_providers";
const ACTION: &str = "prowlarr_run_provider_action";
const BULK_EDIT: &str = "prowlarr_bulk_edit_providers";
const BULK_DELETE: &str = "prowlarr_bulk_delete_providers";

/// The keys of the compact provider view, whichever of them a resource has.
const SUMMARY_KEYS: &[&str] = &["id", "name", "implementation", "enable", "priority", "tags"];

fn projection(resource: &Value) -> Value {
    SUMMARY_KEYS
        .iter()
        .filter_map(|key| Some(((*key).to_string(), resource.get(*key)?.clone())))
        .collect()
}

/// `arguments` with the `kind` of family `F`.
fn with_kind<F: Fixture>(mut arguments: Value) -> Value {
    arguments["kind"] = json!(F::KIND);
    arguments
}

/// The receipt of family operation `verb` on `ids`.
fn receipt<F: Fixture>(verb: &str, ids: &[i64]) -> Value {
    let (key, prefix) = F::EXPECTED_RECEIPT;
    let mut receipt = json!({
        "operation": format!("{prefix}_{verb}"),
        "count": ids.len(),
        "queued": false,
    });
    receipt[key] = json!(ids);
    receipt
}

fn no_requests(server: &Upstream) {
    assert_sent(server, &[]);
}

fn error_text(result: &rmcp::model::CallToolResult) -> String {
    assert_eq!(result.is_error, Some(true), "{result:?}");
    result
        .content
        .first()
        .and_then(|content| content.as_text())
        .map(|text| text.text.clone())
        .expect("error text")
}

async fn provider_tools<F: Fixture>() {
    body_arguments::<F>();
    reads::<F>().await;
    schemas::<F>().await;
    saves::<F>().await;
    delete::<F>().await;
    tests_and_action::<F>().await;
    invalid_input::<F>().await;
}

/// The body an operation's parameters carry, as JSON.
fn wire(body: &impl serde::Serialize) -> Value {
    serde_json::to_value(body).expect("body serializes")
}

/// Save, test and action arguments carry the complete argument body, unknown
/// fields included, into the parameters unchanged, and default every force
/// flag to false.
fn body_arguments<F: Fixture>() {
    let mut body = F::resource(41, "Complete input", "Shared", "Shared Name");
    body["futureProviderSetting"] = json!({"mode": "strict"});
    for (force, expected) in [(None, "No"), (Some(false), "No"), (Some(true), "Yes")] {
        save_arguments::<F>(&body, force, expected);
        test_arguments::<F>(&body, force, expected);
    }
    let args = serde_json::from_value(with_kind::<F>(json!({"name": "getOptions", "body": body})))
        .expect("action arguments decode");
    let ((name, resource), ()) =
        RunProviderAction::params(args).unwrap_or_else(|_| panic!("action params"));
    assert_eq!(name, "getOptions");
    assert_eq!(wire(&resource), body, "action body");
}

/// Create and update arguments with `force_save` set to `force`.
fn save_arguments<F: Fixture>(body: &Value, force: Option<bool>, expected: &str) {
    let mut arguments = with_kind::<F>(json!({"body": body}));
    if let Some(force) = force {
        arguments["force_save"] = json!(force);
    }
    let create_args = serde_json::from_value(arguments.clone()).expect("create arguments decode");
    let ((created, create_save), ()) =
        CreateProvider::params(create_args).unwrap_or_else(|_| panic!("create params"));
    assert_eq!(format!("{create_save:?}"), expected);
    assert_eq!(&wire(&created), body, "create body");
    arguments["id"] = json!(17);
    let update_args = serde_json::from_value(arguments).expect("update arguments decode");
    let ((id, updated, update_save), ()) =
        UpdateProvider::params(update_args).unwrap_or_else(|_| panic!("update params"));
    assert_eq!(id.get(), 17);
    assert_eq!(format!("{update_save:?}"), expected);
    assert_eq!(&wire(&updated), body, "update body");
}

/// Test arguments with `force_test` set to `force`.
fn test_arguments<F: Fixture>(body: &Value, force: Option<bool>, expected: &str) {
    let mut arguments = with_kind::<F>(json!({"body": body}));
    if let Some(force) = force {
        arguments["force_test"] = json!(force);
    }
    let args = serde_json::from_value(arguments).expect("test arguments decode");
    let ((resource, test), ()) =
        TestProvider::params(args).unwrap_or_else(|_| panic!("test params"));
    assert_eq!(format!("{test:?}"), expected);
    assert_eq!(&wire(&resource), body, "test body");
}

/// Bulk edit and delete arguments carry the complete bulk body into the
/// parameters unchanged.
fn bulk_arguments<F: BulkFixture>() {
    let update = F::bulk_update();
    let update_args =
        serde_json::from_value(with_kind::<F>(json!({"body": update}))).expect("bulk edit decodes");
    let (bulk_update, _) =
        BulkEditProviders::params(update_args).unwrap_or_else(|_| panic!("bulk edit"));
    assert_eq!(wire(&bulk_update), update, "bulk edit body");
    let delete = json!({"ids": [8, 6], "tags": [4]});
    let delete_args = serde_json::from_value(with_kind::<F>(json!({"body": delete})))
        .expect("bulk delete decodes");
    let (bulk_delete, ()) =
        BulkDeleteProviders::params(delete_args).unwrap_or_else(|_| panic!("bulk delete"));
    assert_eq!(wire(&bulk_delete), delete, "bulk delete body");
}

async fn reads<F: Fixture>() {
    let server = Upstream::new();
    let resource = F::resource(7, "Configured first", "Shared", "Shared Name");
    let second = F::resource(3, "Configured second", "Other", "Other Name");
    Mock::given(Method::GET, format!("/api/v1/{}", F::PATH))
        .respond_with(Reply::new(200).json([resource.clone(), second.clone()]))
        .expect(2)
        .mount(&server);
    Mock::given(Method::GET, format!("/api/v1/{}/7", F::PATH))
        .respond_with(Reply::new(200).json(resource.clone()))
        .expect(1)
        .mount(&server);
    let tools = tools_for(&server);
    let compact = structured(call_tool(&tools, LIST, with_kind::<F>(json!({}))).await);
    assert_eq!(
        compact,
        json!({"items": [projection(&resource), projection(&second)], "count": 2})
    );
    assert!(!compact.to_string().contains(F::SECRET));
    let full = structured(call_tool(&tools, LIST, with_kind::<F>(json!({"verbose": true}))).await);
    assert_eq!(full, json!({"items": [resource, second], "count": 2}));
    assert_eq!(
        structured(call_tool(&tools, GET, with_kind::<F>(json!({"id": 7}))).await),
        resource
    );
}

async fn schemas<F: Fixture>() {
    let resources = [
        F::resource(0, "One", "Shared", "First Name"),
        F::resource(0, "Two", "Shared", "Second Name"),
        F::resource(0, "Three", "Other", "Other Name"),
    ];
    for (arguments, selected, total) in [
        (json!({}), vec![0, 1, 2], 3),
        (json!({"verbose": true}), vec![0, 1, 2], 3),
        (json!({"page": 2, "page_size": 2}), vec![2], 3),
        (json!({"page": 4, "page_size": 1}), vec![], 3),
        (json!({"implementation": "Shared"}), vec![0, 1], 2),
        (
            json!({"implementation": "Shared", "page": 2, "page_size": 1}),
            vec![1],
            2,
        ),
        (
            json!({"implementation": "Second Name", "verbose": true}),
            vec![1],
            1,
        ),
        (json!({"implementation": "Second Name"}), vec![1], 1),
        (json!({"implementation": "shared"}), vec![], 0),
        (json!({"implementation": "Share"}), vec![], 0),
        (json!({"name": "first"}), vec![0], 1),
        (json!({"name": "THREE", "verbose": true}), vec![2], 1),
        (
            json!({"name": "name", "implementation": "Other"}),
            vec![2],
            1,
        ),
    ] {
        let server = Upstream::new();
        Mock::given(Method::GET, format!("/api/v1/{}/schema", F::PATH))
            .respond_with(Reply::new(200).json(resources.clone()))
            .expect(1)
            .mount(&server);
        let tools = tools_for(&server);
        let verbose = arguments["verbose"] == true;
        let page = arguments.get("page").cloned().unwrap_or(json!(1));
        let page_size = arguments.get("page_size").cloned().unwrap_or(json!(25));
        let expected: Vec<_> = selected
            .into_iter()
            .map(|i| {
                let resource = resources.get(i).expect("selected fixture");
                let mut expected = if verbose {
                    resource.clone()
                } else {
                    projection(resource)
                };
                expected.as_object_mut().expect("object").remove("id");
                expected
            })
            .collect();
        let result = structured(call_tool(&tools, SCHEMA, with_kind::<F>(arguments)).await);
        assert_eq!(
            result,
            json!({
                "count": expected.len(),
                "items": expected,
                "page": page,
                "page_size": page_size,
                "total_records": total,
            })
        );
        for item in result["items"].as_array().expect("items") {
            assert!(item.get("id").is_none());
        }
        assert_eq!(server.requests().len(), 1);
    }
}

async fn saves<F: Fixture>() {
    for force in [None, Some(false), Some(true)] {
        for update in [false, true] {
            let server = Upstream::new();
            let mut body = F::resource(17, "Complete input", "Shared", "Shared Name");
            body["futureProviderSetting"] = json!({"mode": "strict"});
            body["apiKey"] = json!(F::SECRET);
            let mut response = body.clone();
            response["id"] = json!(17);
            response["name"] = json!("Saved");
            let route = if update {
                format!("/api/v1/{}/17", F::PATH)
            } else {
                format!("/api/v1/{}", F::PATH)
            };
            Mock::given(if update { Method::PUT } else { Method::POST }, route)
                .respond_with(Reply::new(if update { 202 } else { 201 }).json(response.clone()))
                .expect(1)
                .mount(&server);
            let tools = tools_for(&server);
            let mut arguments = with_kind::<F>(json!({"body": body}));
            if let Some(force) = force {
                arguments["force_save"] = json!(force);
            }
            if update {
                arguments["id"] = json!(17);
            }
            let name = if update { UPDATE } else { CREATE };
            let result = structured(call_tool(&tools, name, arguments).await);
            assert_eq!(result, response);
        }
    }
}

async fn delete<F: Fixture>() {
    let server = Upstream::new();
    Mock::given(Method::DELETE, format!("/api/v1/{}/7", F::PATH))
        .respond_with(Reply::new(200))
        .expect(1)
        .mount(&server);
    let tools = tools_for(&server);
    assert_eq!(
        structured(call_confirmed(&tools, DELETE, with_kind::<F>(json!({"id": 7}))).await),
        receipt::<F>("delete", &[7])
    );
}

async fn tests_and_action<F: Fixture>() {
    let body = F::resource(0, "Candidate", "Shared", "Shared Name");
    valid_test::<F>(&body).await;
    let server = Upstream::new();
    mount_test_failures_and_action::<F>(&server);
    let tools = tools_for(&server);
    invalid_test::<F>(&tools, &body).await;
    test_all::<F>(&tools).await;
    action::<F>(&tools, &body).await;
}

async fn valid_test<F: Fixture>(body: &Value) {
    let valid_server = Upstream::new();
    Mock::given(Method::POST, format!("/api/v1/{}/test", F::PATH))
        .respond_with(Reply::new(200))
        .expect(1)
        .mount(&valid_server);
    let valid = structured(
        call_tool(
            &tools_for(&valid_server),
            TEST,
            with_kind::<F>(json!({"body": body})),
        )
        .await,
    );
    assert_eq!(valid, json!({"isValid": true, "validationFailures": []}));
}

fn mount_test_failures_and_action<F: Fixture>(server: &Upstream) {
    Mock::given(Method::POST, format!("/api/v1/{}/test", F::PATH)).respond_with(Reply::new(400).json(json!([
            {"propertyName": "ApiKey", "errorMessage": format!("invalid credential {}", F::SECRET), "attemptedValue": F::SECRET},
            {"propertyName": "Host", "errorMessage": "Connection refused"}
        ]))).expect(1).mount(server);
    Mock::given(Method::POST, format!("/api/v1/{}/testall", F::PATH)).respond_with(Reply::new(400).json(json!([
            {"id": 4, "isValid": true, "validationFailures": []},
            {"id": 5, "isValid": false, "validationFailures": [
                {"propertyName": "Host", "errorMessage": "Connection refused"},
                {"propertyName": "ApiKey", "errorMessage": format!("plain sensitive validation: {}", F::SECRET)},
                {"propertyName": "Url", "errorMessage": format!("request to https://service.invalid/token/{} failed", F::SECRET)}
            ]}
        ]))).expect(1).mount(server);
    Mock::given(
        Method::POST,
        format!("/api/v1/{}/action/getOptions", F::PATH),
    )
    .respond_with(Reply::new(200).json(json!({
        "options": [{"id": "option", "name": "Option"}], "nested": {"token": F::SECRET},
        "message": format!("received {}", F::SECRET),
        "url": format!("https://service.invalid/?apikey={}", F::SECRET)
    })))
    .expect(1)
    .mount(server);
}

async fn invalid_test<F: Fixture>(tools: &AppTools, body: &Value) {
    let invalid = structured(
        call_tool(
            tools,
            TEST,
            with_kind::<F>(json!({"body": body, "force_test": true})),
        )
        .await,
    );
    assert_eq!(invalid["isValid"], false);
    assert_eq!(
        invalid["validationFailures"][0]["errorMessage"],
        format!("invalid credential {}", F::SECRET)
    );
    assert_eq!(
        invalid["validationFailures"][0]["attemptedValue"],
        F::SECRET
    );
    assert_eq!(
        invalid["validationFailures"][1]["errorMessage"],
        "Connection refused"
    );
}

async fn test_all<F: Fixture>(tools: &AppTools) {
    let all = structured(call_tool(tools, TEST_ALL, with_kind::<F>(json!({}))).await);
    assert_eq!(all["count"], 2);
    assert_eq!(all["items"][0]["id"], 4);
    assert_eq!(all["items"][0]["isValid"], true);
    assert_eq!(all["items"][1]["id"], 5);
    assert_eq!(all["items"][1]["isValid"], false);
    assert_eq!(
        all["items"][1]["validationFailures"][0]["errorMessage"],
        "Connection refused"
    );
    assert_eq!(
        all["items"][1]["validationFailures"][1]["errorMessage"],
        format!("plain sensitive validation: {}", F::SECRET)
    );
    assert_eq!(
        all["items"][1]["validationFailures"][2]["errorMessage"],
        format!(
            "request to https://service.invalid/token/{} failed",
            F::SECRET
        )
    );
}

async fn action<F: Fixture>(tools: &AppTools, body: &Value) {
    let action = structured(
        call_tool(
            tools,
            ACTION,
            with_kind::<F>(json!({"name": "getOptions", "body": body})),
        )
        .await,
    );
    assert_eq!(
        action,
        json!({"result": {
            "options": [{"id": "option", "name": "Option"}], "nested": {"token": F::SECRET},
            "message": format!("received {}", F::SECRET),
            "url": format!("https://service.invalid/?apikey={}", F::SECRET)
        }})
    );
}

async fn invalid_input<F: Fixture>() {
    let server = Upstream::new();
    let tools = tools_for(&server);
    invalid_bodies::<F>(&tools).await;
    non_positive_ids::<F>(&tools).await;
    undeclared_keys::<F>(&tools).await;
    no_requests(&server);
}

async fn invalid_bodies<F: Fixture>(tools: &AppTools) {
    for name in [CREATE, UPDATE, TEST, ACTION] {
        let mut args = with_kind::<F>(json!({"body": {"id": F::SECRET}}));
        if name == UPDATE {
            args["id"] = json!(7);
        }
        if name == ACTION {
            args["name"] = json!("getOptions");
        }
        let result = call_tool(tools, name, args).await;
        assert_eq!(
            error_text(&result),
            format!(
                "invalid body: expected {}: id: invalid type; expected i32",
                F::EXPECTED_MODEL
            )
        );
        assert!(
            !serde_json::to_string(&result)
                .expect("tool result JSON")
                .contains(F::SECRET)
        );
    }
}

async fn non_positive_ids<F: Fixture>(tools: &AppTools) {
    for id in [0, -1] {
        for name in [GET, UPDATE, DELETE] {
            let mut args = with_kind::<F>(json!({"id": id}));
            if name == UPDATE {
                args["body"] = F::resource(41, "Input", "Shared", "Shared Name");
            }
            assert_eq!(
                error_text(&call_tool(tools, name, args).await),
                "invalid_arguments: id: invalid input for provider_id: must be positive for an existing resource",
                "{name} id {id}"
            );
        }
    }
}

/// Every merged tool, with arguments it accepts for kind `F`, refuses an
/// undeclared key before decoding or confirming.
async fn undeclared_keys<F: Fixture>(tools: &AppTools) {
    let body = F::resource(41, "Input", "Shared", "Shared Name");
    let bulk = json!({"ids": [8]});
    for (name, arguments) in [
        (LIST, json!({})),
        (GET, json!({"id": 7})),
        (SCHEMA, json!({})),
        (CREATE, json!({"body": body})),
        (UPDATE, json!({"id": 7, "body": body})),
        (DELETE, json!({"id": 7})),
        (TEST, json!({"body": body})),
        (TEST_ALL, json!({})),
        (ACTION, json!({"name": "getOptions", "body": body})),
        (BULK_EDIT, json!({"body": bulk})),
        (BULK_DELETE, json!({"body": bulk})),
    ] {
        let mut arguments = with_kind::<F>(arguments);
        arguments["sentinel_extra"] = json!(F::SECRET);
        let text = error_text(&call_tool(tools, name, arguments).await);
        assert!(
            text.starts_with(
                "invalid_arguments: unknown argument \"sentinel_extra\"; expected one of: "
            ),
            "{name}: {text}"
        );
        assert!(text.contains("kind"), "{name}: {text}");
        assert!(!text.contains(F::SECRET), "{name}: {text}");
    }
}

async fn bulk_tools<F: BulkFixture>() {
    bulk_arguments::<F>();
    let server = Upstream::new();
    let update = F::bulk_update();
    let delete = json!({"ids": [8, 6], "tags": null});
    let resources = json!([
        F::resource(9, "Bulk first", "Shared", "Shared Name"),
        F::resource(7, "Bulk second", "Other", "Other Name")
    ]);
    Mock::given(Method::PUT, format!("/api/v1/{}/bulk", F::PATH))
        .respond_with(Reply::new(202).json(resources.clone()))
        .expect(2)
        .mount(&server);
    Mock::given(Method::DELETE, format!("/api/v1/{}/bulk", F::PATH))
        .respond_with(Reply::new(200))
        .expect(1)
        .mount(&server);
    let tools = tools_for(&server);
    let summaries = structured(
        call_tool(
            &tools,
            BULK_EDIT,
            with_kind::<F>(json!({"body": update.clone()})),
        )
        .await,
    );
    assert_eq!(summaries["count"], 2);
    assert_eq!(summaries["items"][0]["name"], "Bulk first");
    assert_eq!(summaries["items"][0].get("fields"), None);
    let full = with_kind::<F>(json!({"body": update, "verbose": true}));
    assert_eq!(
        structured(call_tool(&tools, BULK_EDIT, full).await),
        json!({"items": resources, "count": 2})
    );
    assert_eq!(
        structured(
            call_confirmed(&tools, BULK_DELETE, with_kind::<F>(json!({"body": delete}))).await
        ),
        receipt::<F>("bulk_delete", &[8, 6])
    );
    let no_io = Upstream::new();
    let no_io_tools = tools_for(&no_io);
    for name in [BULK_EDIT, BULK_DELETE] {
        let arguments = with_kind::<F>(json!({"body": {"ids": [F::SECRET]}}));
        let result = call_tool(&no_io_tools, name, arguments).await;
        assert_eq!(
            error_text(&result),
            format!(
                "invalid body: expected {}: ids[0]: invalid type; expected i32",
                F::EXPECTED_BULK_MODEL
            )
        );
        assert!(
            !serde_json::to_string(&result)
                .expect("tool result JSON")
                .contains(F::SECRET)
        );
    }
    no_requests(&no_io);
}

#[tokio::test]
async fn indexer_tools_map_arguments_and_shape_results() {
    provider_tools::<Indexer>().await;
}
#[tokio::test]
async fn indexer_proxy_tools_map_arguments_and_shape_results() {
    provider_tools::<IndexerProxy>().await;
}
#[tokio::test]
async fn application_tools_map_arguments_and_shape_results() {
    provider_tools::<Application>().await;
}
#[tokio::test]
async fn download_client_tools_map_arguments_and_shape_results() {
    provider_tools::<DownloadClient>().await;
}
#[tokio::test]
async fn notification_tools_map_arguments_and_shape_results() {
    provider_tools::<Notification>().await;
}
#[tokio::test]
async fn indexer_bulk_tools_map_arguments_and_shape_results() {
    bulk_tools::<Indexer>().await;
}
#[tokio::test]
async fn application_bulk_tools_map_arguments_and_shape_results() {
    bulk_tools::<Application>().await;
}
#[tokio::test]
async fn download_client_bulk_tools_map_arguments_and_shape_results() {
    bulk_tools::<DownloadClient>().await;
}

#[tokio::test]
async fn the_schema_tool_rejects_out_of_range_pages_before_any_request() {
    let server = Upstream::new();
    let tools = tools_for(&server);
    for arguments in [
        json!({"kind": "indexer", "page": 0}),
        json!({"kind": "indexer", "page_size": 0}),
        json!({"kind": "indexer", "page_size": 101}),
    ] {
        let result = call_tool(&tools, SCHEMA, arguments.clone()).await;
        assert_eq!(result.is_error, Some(true), "{arguments}");
    }
    no_requests(&server);
}

#[tokio::test]
async fn bulk_tools_reject_a_kind_without_bulk_routes_before_any_request() {
    let server = Upstream::new();
    let tools = tools_for(&server);
    for kind in ["indexer_proxy", "notification"] {
        for name in [BULK_EDIT, BULK_DELETE] {
            let arguments = json!({"kind": kind, "body": {"ids": [8]}});
            assert_eq!(
                error_text(&call_tool(&tools, name, arguments).await),
                "invalid_arguments: kind: unknown variant; expected one of `indexer`, `application`, `download_client`",
                "{name} {kind}"
            );
        }
    }
    no_requests(&server);
}

#[tokio::test]
async fn an_unknown_kind_is_rejected_before_any_request() {
    let server = Upstream::new();
    let tools = tools_for(&server);
    for name in [LIST, GET, DELETE] {
        let arguments = json!({"kind": "indexers", "id": 7});
        let arguments = if name == LIST {
            json!({"kind": "indexers"})
        } else {
            arguments
        };
        let text = error_text(&call_tool(&tools, name, arguments).await);
        assert!(
            text.starts_with("invalid_arguments: kind: unknown variant; expected one of `indexer`"),
            "{name}: {text}"
        );
    }
    no_requests(&server);
}

/// The body test of each tool in this group.
pub(super) const COVERAGE: Coverage = &[
    (
        "prowlarr_list_providers",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_get_provider",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_get_provider_schema",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_create_provider",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_update_provider",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_delete_provider",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_test_provider",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_test_all_providers",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_run_provider_action",
        indexer_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_bulk_edit_providers",
        indexer_bulk_tools_map_arguments_and_shape_results,
    ),
    (
        "prowlarr_bulk_delete_providers",
        indexer_bulk_tools_map_arguments_and_shape_results,
    ),
];
