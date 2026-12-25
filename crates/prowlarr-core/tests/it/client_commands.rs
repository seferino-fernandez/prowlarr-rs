//! Exercises the high-level background-command workflow.
//!
//! The wait tests run on paused Tokio time, so their elapsed times and read
//! counts are exact.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::common::{client_for, json_body};
use prowlarr_core::client::AllowedCommand;
use prowlarr_core::models::{CommandId, CommandRequest, CommandStatus};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{CommandWaitOptions, Error, Method};
use serde_json::{Value, json};
use tokio::time::Instant;

/// Reads once per second for at most `timeout`.
#[expect(
    clippy::unwrap_used,
    reason = "a one-second interval never exceeds the timeouts the tests pass"
)]
fn every_second_for(timeout: Duration) -> CommandWaitOptions {
    CommandWaitOptions::new(Duration::from_secs(1), timeout).unwrap()
}

fn command_record(name: &str, status: &str) -> Value {
    json!({
        "id": 42,
        "name": name,
        "commandName": name,
        "status": status,
        "queued": "2026-10-19T18:00:00Z",
        "trigger": "manual"
    })
}

#[expect(clippy::unwrap_used, reason = "42 is a positive id")]
fn command_42() -> CommandId {
    CommandId::new(42).unwrap()
}

/// Asserts that `request` queues a command with exactly `body`.
fn assert_queues(request: &PreparedRequest, body: &Value) {
    assert_eq!(request.method, Method::POST);
    assert_eq!(request.path, "/api/v1/command");
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(json_body(request).as_ref(), Some(body));
}

/// Asserts that `request` is a bare `method` to `path`.
fn assert_bare(request: &PreparedRequest, method: &Method, path: &str) {
    assert_eq!(request.method, *method);
    assert_eq!(request.path, path);
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, PreparedBody::None);
}

/// Asserts that `requests` are `count` bare reads of command 42.
fn assert_status_reads(requests: &[PreparedRequest], count: usize) {
    assert_eq!(requests.len(), count, "{requests:?}");
    for request in requests {
        assert_bare(request, &Method::GET, "/api/v1/command/42");
    }
}

#[test]
fn constructing_commands_handle_performs_no_io() {
    let server = InMemory::new();
    let client = client_for(&server);

    let _commands = client.commands();

    assert_eq!(server.requests(), Vec::<PreparedRequest>::new());
}

#[tokio::test]
async fn application_indexer_sync_sends_force_sync_and_returns_the_queued_record() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("Application Indexer Sync", "queued"),
    );
    let client = client_for(&server);

    let command = client
        .commands()
        .run(AllowedCommand::ApplicationIndexerSync { force_sync: true })
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_queues(
        &requests[0],
        &json!({ "name": "ApplicationIndexerSync", "forceSync": true }),
    );
    assert_eq!(command.id, Some(command_42()));
    assert_eq!(command.status, Some(CommandStatus::Queued));
    assert_eq!(
        command.command_name.as_deref(),
        Some("Application Indexer Sync")
    );
}

#[tokio::test]
async fn application_indexer_sync_sends_force_sync_false() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("Application Indexer Sync", "queued"),
    );
    let client = client_for(&server);

    client
        .commands()
        .run(AllowedCommand::ApplicationIndexerSync { force_sync: false })
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_queues(
        &requests[0],
        &json!({ "name": "ApplicationIndexerSync", "forceSync": false }),
    );
}

#[tokio::test]
async fn argument_free_commands_send_only_their_name() {
    for (command, name) in [
        (AllowedCommand::CheckHealth, "CheckHealth"),
        (AllowedCommand::Backup, "Backup"),
        (
            AllowedCommand::IndexerDefinitionUpdate,
            "IndexerDefinitionUpdate",
        ),
        (AllowedCommand::CleanUpHistory, "CleanUpHistory"),
    ] {
        let server = InMemory::new();
        server.respond_json(
            Method::POST,
            "/api/v1/command",
            201,
            &command_record(name, "queued"),
        );
        let client = client_for(&server);

        let record = client.commands().run(command).await.unwrap();

        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_queues(&requests[0], &json!({ "name": name }));
        assert_eq!(command.name(), name);
        assert_eq!(record.name.as_deref(), Some(name));
    }
}

#[tokio::test]
async fn get_reads_one_command_by_id() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("Backup", "started"),
    );
    let client = client_for(&server);

    let command = client.commands().get(command_42()).await.unwrap();

    assert_status_reads(&server.requests(), 1);
    assert_eq!(command.status, Some(CommandStatus::Started));
}

#[tokio::test(start_paused = true)]
async fn wait_polls_once_per_interval_until_the_command_completes() {
    let server = InMemory::new();
    for status in ["queued", "started", "completed"] {
        server.respond_json(
            Method::GET,
            "/api/v1/command/{id}",
            200,
            &command_record("Backup", status),
        );
    }
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .wait(command_42(), every_second_for(Duration::from_secs(30)))
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::from_secs(2));
    assert_status_reads(&server.requests(), 3);
    assert_eq!(command.status, Some(CommandStatus::Completed));
}

#[tokio::test(start_paused = true)]
async fn wait_returns_a_failed_record_at_once_without_an_error() {
    let server = InMemory::new();
    let mut failed = command_record("Backup", "failed");
    failed["message"] = json!("Unable to write backup to /config/Backups");
    server.respond_json(Method::GET, "/api/v1/command/{id}", 200, &failed);
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .wait(command_42(), every_second_for(Duration::from_secs(30)))
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::ZERO);
    assert_status_reads(&server.requests(), 1);
    assert_eq!(command.status, Some(CommandStatus::Failed));
    assert_eq!(
        command.message.as_deref(),
        Some("Unable to write backup to /config/Backups")
    );
}

#[tokio::test(start_paused = true)]
async fn wait_returns_the_last_record_read_when_the_timeout_elapses_first() {
    let server = InMemory::new();
    for message in ["first read", "second read"] {
        let mut started = command_record("Backup", "started");
        started["message"] = json!(message);
        server.respond_json(Method::GET, "/api/v1/command/{id}", 200, &started);
    }
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .wait(command_42(), every_second_for(Duration::from_millis(1500)))
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::from_millis(1500));
    assert_status_reads(&server.requests(), 2);
    assert_eq!(command.status, Some(CommandStatus::Started));
    assert_eq!(command.message.as_deref(), Some("second read"));
}

#[tokio::test(start_paused = true)]
async fn wait_returns_the_first_record_when_that_read_alone_outlasts_the_timeout() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("Backup", "started"),
    );
    server.delay(Method::GET, "/api/v1/command/{id}", Duration::from_secs(5));
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .wait(command_42(), every_second_for(Duration::from_secs(2)))
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::from_secs(5));
    assert_status_reads(&server.requests(), 1);
    assert_eq!(command.status, Some(CommandStatus::Started));
}

#[tokio::test(start_paused = true)]
async fn run_and_wait_returns_the_finished_record() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("Backup", "queued"),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("Backup", "completed"),
    );
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .run_and_wait(
            AllowedCommand::Backup,
            every_second_for(Duration::from_secs(30)),
        )
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::ZERO);
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_queues(&requests[0], &json!({ "name": "Backup" }));
    assert_status_reads(&requests[1..], 1);
    assert_eq!(command.id, Some(command_42()));
    assert_eq!(command.status, Some(CommandStatus::Completed));
    assert_eq!(
        serde_json::to_value(command).unwrap(),
        command_record("Backup", "completed")
    );
}

#[tokio::test(start_paused = true)]
async fn run_and_wait_polls_the_queued_id_until_it_completes() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("Backup", "queued"),
    );
    for status in ["started", "started", "completed"] {
        server.respond_json(
            Method::GET,
            "/api/v1/command/{id}",
            200,
            &command_record("Backup", status),
        );
    }
    let client = client_for(&server);
    let begun = Instant::now();

    let command = client
        .commands()
        .run_and_wait(
            AllowedCommand::Backup,
            every_second_for(Duration::from_secs(30)),
        )
        .await
        .unwrap();

    assert_eq!(begun.elapsed(), Duration::from_secs(2));
    let requests = server.requests();
    assert_eq!(requests.len(), 4);
    assert_queues(&requests[0], &json!({ "name": "Backup" }));
    assert_status_reads(&requests[1..], 3);
    assert_eq!(command.status, Some(CommandStatus::Completed));
}

#[tokio::test]
async fn run_and_wait_names_the_queued_id_when_a_status_read_fails() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("Backup", "queued"),
    );
    server.respond(Method::GET, "/api/v1/command/{id}", 500, "");
    let client = client_for(&server);

    let error = client
        .commands()
        .run_and_wait(
            AllowedCommand::Backup,
            every_second_for(Duration::from_secs(30)),
        )
        .await
        .unwrap_err();

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_queues(&requests[0], &json!({ "name": "Backup" }));
    assert_status_reads(&requests[1..], 1);
    let Error::CommandQueued { id, source } = error else {
        panic!("expected CommandQueued, got {error:?}");
    };
    assert_eq!(id.get(), 42);
    assert!(matches!(
        *source,
        Error::Api(api) if api.status() == 500
    ));
}

#[tokio::test]
async fn run_and_wait_returns_a_plain_error_when_queueing_fails() {
    let server = InMemory::new();
    server.respond(Method::POST, "/api/v1/command", 500, "");
    let client = client_for(&server);

    let error = client
        .commands()
        .run_and_wait(
            AllowedCommand::Backup,
            every_second_for(Duration::from_secs(30)),
        )
        .await
        .unwrap_err();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_queues(&requests[0], &json!({ "name": "Backup" }));
    assert!(matches!(
        error,
        Error::Api(api) if api.status() == 500
    ));
}

#[tokio::test]
async fn run_and_wait_rejects_a_queued_record_without_an_id() {
    let server = InMemory::new();
    let mut queued = command_record("Backup", "queued");
    queued.as_object_mut().unwrap().remove("id");
    server.respond_json(Method::POST, "/api/v1/command", 201, &queued);
    let client = client_for(&server);

    let error = client
        .commands()
        .run_and_wait(
            AllowedCommand::Backup,
            every_second_for(Duration::from_secs(30)),
        )
        .await
        .unwrap_err();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_queues(&requests[0], &json!({ "name": "Backup" }));
    assert!(error.outcome_unknown(), "{error:?}");
    assert!(
        matches!(&error, Error::Api(api) if api.message() == "Prowlarr queued the command without an id"),
        "{error:?}"
    );
}

#[tokio::test]
async fn commands_list_decodes_collection() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/command", 200, &json!([{ "id": 16 }]));

    let commands = client_for(&server).commands().list().await.unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_bare(&requests[0], &Method::GET, "/api/v1/command");
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].id, Some(CommandId::new(16).unwrap()));
}

#[tokio::test]
async fn command_cancel_uses_typed_id_and_empty_decoder() {
    let server = InMemory::new();
    server.respond(Method::DELETE, "/api/v1/command/{id}", 200, "");

    client_for(&server)
        .commands()
        .cancel(CommandId::new(16).unwrap())
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_bare(&requests[0], &Method::DELETE, "/api/v1/command/16");
}

#[test]
fn command_request_rejects_invalid_discriminants_and_reserved_keys() {
    for name in ["", " \t\n"] {
        CommandRequest::new(name, BTreeMap::new()).unwrap_err();
    }
    for reserved_key in ["name", "Name", "NAME"] {
        CommandRequest::new(
            "RssSync",
            BTreeMap::from([(reserved_key.to_string(), json!(true))]),
        )
        .unwrap_err();
    }
}

#[test]
fn command_request_serializes_nested_arguments_and_redacts_values_from_debug() {
    let request = CommandRequest::new(
        "RssSync",
        BTreeMap::<String, Value>::from([
            ("indexerId".to_string(), json!(7)),
            (
                "nested".to_string(),
                json!({ "settings": [true, { "secret": "test-command-secret" }] }),
            ),
        ]),
    )
    .unwrap();

    assert_eq!(request.name(), "RssSync");
    assert_eq!(request.arguments().len(), 2);
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({
            "name": "RssSync",
            "indexerId": 7,
            "nested": { "settings": [true, { "secret": "test-command-secret" }] }
        })
    );

    let debug = format!("{request:?}");
    assert!(debug.contains("RssSync"));
    assert!(debug.contains("indexerId"));
    assert!(debug.contains("nested"));
    assert!(!debug.contains("test-command-secret"));
    assert!(!debug.contains('7'));
    assert!(!debug.contains("true"));
}
