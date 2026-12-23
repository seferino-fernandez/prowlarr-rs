//! The read-only and confirmation policies for every tool: each of read-only
//! mode on and off, each `confirm_destructive` setting, and a client that can
//! and one that cannot answer a confirmation. Each tool is either listed or
//! hidden, and each call is refused, asked about, or run.

use prowlarr_core::testing::InMemory;
use rmcp::model::{CallToolResponse, Tool};
use serde_json::{Value, json};

use super::provider_fixtures::Fixture;
use crate::config::{ConfirmDestructive, McpConfig};
use crate::tools::test_support::{
    Client, call_as, error_text, list_tools, request, tools_configured,
};

/// What a call must do under one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    /// Refused with a tool error starting with this code, before any request.
    Refused(&'static str),
    /// Answered with a confirmation request, before any request.
    Asked,
    /// Run: it reached Prowlarr.
    Run,
}

fn read_only(tool: &Tool) -> bool {
    tool.annotations
        .as_ref()
        .and_then(|annotations| annotations.read_only_hint)
        == Some(true)
}

fn destructive(tool: &Tool) -> bool {
    tool.annotations
        .as_ref()
        .and_then(|annotations| annotations.destructive_hint)
        == Some(true)
}

fn expected(
    tool: &Tool,
    read_only_mode: bool,
    policy: ConfirmDestructive,
    client: Client,
) -> Expected {
    if read_only_mode && !read_only(tool) {
        return Expected::Refused("read_only:");
    }
    if !destructive(tool) {
        return Expected::Run;
    }
    match (policy, client) {
        (ConfirmDestructive::Off, _) | (ConfirmDestructive::Auto, Client::Legacy) => Expected::Run,
        (ConfirmDestructive::Auto | ConfirmDestructive::Require, Client::Eliciting) => {
            Expected::Asked
        }
        (ConfirmDestructive::Require, Client::Legacy) => {
            Expected::Refused("confirmation_required:")
        }
    }
}

fn app_profile() -> Value {
    json!({"id": 7, "name": "Standard", "enableRss": true, "minimumSeeders": 1})
}

fn indexer() -> Value {
    prowlarr_core::models::Indexer::resource(7, "Movies", "Newznab", "Newznab")
}

fn release() -> Value {
    json!({"guid": "guid-7", "title": "Release", "indexerId": 7, "protocol": "usenet"})
}

/// Arguments every check of `tool` passes, so the policy alone decides what
/// the call does.
fn valid_arguments(tool: &str) -> Value {
    match tool {
        "prowlarr_bulk_delete_providers" | "prowlarr_bulk_edit_providers" => {
            json!({"kind": "indexer", "body": {"ids": [7]}})
        }
        "prowlarr_create_app_profile" => json!({"body": app_profile()}),
        "prowlarr_update_app_profile" => json!({"id": 7, "body": app_profile()}),
        "prowlarr_create_provider" | "prowlarr_test_provider" => {
            json!({"kind": "indexer", "body": indexer()})
        }
        "prowlarr_update_provider" => json!({"kind": "indexer", "id": 7, "body": indexer()}),
        "prowlarr_run_provider_action" => {
            json!({"kind": "indexer", "name": "getOptions", "body": indexer()})
        }
        "prowlarr_delete_provider" | "prowlarr_get_provider" => json!({"kind": "indexer", "id": 7}),
        "prowlarr_get_provider_schema"
        | "prowlarr_list_providers"
        | "prowlarr_test_all_providers" => {
            json!({"kind": "indexer"})
        }
        "prowlarr_delete_app_profile"
        | "prowlarr_get_app_profile"
        | "prowlarr_get_command"
        | "prowlarr_get_system_task"
        | "prowlarr_get_tag"
        | "prowlarr_get_tag_details" => json!({"id": 7}),
        "prowlarr_get_log_file" => json!({"filename": "prowlarr.txt"}),
        "prowlarr_grab_release" => json!({"body": release()}),
        "prowlarr_grab_releases" => json!({"body": [release()]}),
        "prowlarr_list_history_since" => json!({"date": "2026-07-01T12:00:00Z"}),
        "prowlarr_list_indexer_history" => json!({"indexer_id": 7}),
        "prowlarr_run_command" => json!({"command": "backup"}),
        _ => json!({}),
    }
}

/// Checks every tool under read-only mode `read_only_mode` and confirmation
/// policy `policy`, from both kinds of client.
async fn check(read_only_mode: bool, policy: ConfirmDestructive) {
    let upstream = InMemory::new();
    let tools = tools_configured(
        &upstream,
        &McpConfig {
            read_only: read_only_mode,
            confirm_destructive: policy,
            ..McpConfig::default()
        },
    );
    let all = list_tools(
        &tools_configured(&InMemory::new(), &McpConfig::default()),
        Client::Legacy,
    )
    .await;
    assert_eq!(
        all.len(),
        crate::tools::test_support::catalogue_tool_count()
    );
    for client in [Client::Legacy, Client::Eliciting] {
        let listed = list_tools(&tools, client).await;
        let expected_listed: Vec<&Tool> = all
            .iter()
            .filter(|tool| !read_only_mode || read_only(tool))
            .collect();
        assert_eq!(
            listed.iter().collect::<Vec<_>>(),
            expected_listed,
            "read_only={read_only_mode} {client:?}"
        );
        for tool in &all {
            let name = tool.name.as_ref();
            let before = upstream.requests().len();
            let response = call_as(&tools, client, request(name, valid_arguments(name)))
                .await
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let reached = upstream.requests().len() > before;
            let context = format!("{name} read_only={read_only_mode} {policy:?} {client:?}");
            assert_outcome(
                expected(tool, read_only_mode, policy, client),
                response,
                reached,
                &context,
            );
        }
    }
}

/// Asserts a call did what `expected` says, `reached` telling whether it
/// sent any request.
fn assert_outcome(expected: Expected, response: CallToolResponse, reached: bool, context: &str) {
    match expected {
        Expected::Refused(code) => {
            let CallToolResponse::Complete(result) = response else {
                panic!("{context}: expected a refusal, got {response:?}");
            };
            let text = error_text(&result);
            assert!(text.starts_with(code), "{context}: {text}");
            assert!(!reached, "{context}: a refused call reached Prowlarr");
        }
        Expected::Asked => {
            assert!(
                matches!(response, CallToolResponse::InputRequired(_)),
                "{context}: expected a confirmation request, got {response:?}"
            );
            assert!(!reached, "{context}: an unconfirmed call reached Prowlarr");
        }
        Expected::Run => {
            assert!(
                matches!(response, CallToolResponse::Complete(_)),
                "{context}: expected a result, got {response:?}"
            );
            assert!(reached, "{context}: the call never reached Prowlarr");
        }
    }
}

#[tokio::test]
async fn auto_runs_every_tool_and_asks_only_an_eliciting_client_about_destructive_ones() {
    check(false, ConfirmDestructive::Auto).await;
}

#[tokio::test]
async fn require_asks_an_eliciting_client_and_refuses_a_legacy_one_for_destructive_tools() {
    check(false, ConfirmDestructive::Require).await;
}

#[tokio::test]
async fn off_runs_every_tool_for_every_client() {
    check(false, ConfirmDestructive::Off).await;
}

#[tokio::test]
async fn read_only_mode_with_auto_hides_and_refuses_every_write_tool() {
    check(true, ConfirmDestructive::Auto).await;
}

#[tokio::test]
async fn read_only_mode_with_require_hides_and_refuses_every_write_tool() {
    check(true, ConfirmDestructive::Require).await;
}

#[tokio::test]
async fn read_only_mode_with_off_hides_and_refuses_every_write_tool() {
    check(true, ConfirmDestructive::Off).await;
}
