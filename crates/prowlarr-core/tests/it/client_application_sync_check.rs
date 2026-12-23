//! Exercises the application sync-check workflow.

use std::time::Duration;

use crate::common::{client_for, json_body, query};
use prowlarr_core::client::{ApplicationSyncCheckOptions, ApplicationSyncRequest};
use prowlarr_core::models::{ApplicationSyncLevel, CommandStatus};
use prowlarr_core::redact::MASKED_VALUE;
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{CommandWaitOptions, Method};
use serde_json::{Value, json};
use tokio::time::Instant;

const SENTINEL: &str = "sentinel-application-secret";

/// The four reads every sync check makes, by method and route template.
const CONFIGURATION_ROUTES: [(Method, &str); 4] = [
    (Method::GET, "/api/v1/applications"),
    (Method::GET, "/api/v1/indexer"),
    (Method::GET, "/api/v1/tag/detail"),
    (Method::POST, "/api/v1/applications/testall"),
];

fn application(id: i32, name: &str, sync_level: &str, tags: &[i32]) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": "Sonarr",
        "implementationName": "Sonarr",
        "configContract": "SonarrSettings",
        "infoLink": "https://wiki.servarr.com/prowlarr/supported#sonarr",
        "fields": [
            {"name": "baseUrl", "value": "http://sonarr:8989", "privacy": "normal"},
            {"name": "apiKey", "value": SENTINEL, "privacy": "apiKey"}
        ],
        "tags": tags,
        "syncLevel": sync_level,
        "enable": sync_level != "disabled"
    })
}

fn indexer(id: i32, name: &str, enable: bool, tags: &[i32]) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": "Newznab",
        "implementationName": "Newznab",
        "configContract": "NewznabSettings",
        "fields": [{"name": "apiKey", "value": SENTINEL, "privacy": "apiKey"}],
        "tags": tags,
        "enable": enable,
        "protocol": "usenet",
        "privacy": "private",
        "priority": 25,
        "appProfileId": 1,
        "added": "2026-07-15T12:20:30Z"
    })
}

fn command_record(status: &str) -> Value {
    json!({
        "id": 42,
        "name": "ApplicationIndexerSync",
        "commandName": "Application Indexer Sync",
        "status": status,
        "queued": "2026-10-21T18:00:00Z",
        "trigger": "manual"
    })
}

/// Queues three applications, three indexers, two tags, and a test-all
/// response with `test_all_status` and `test_all_body`.
fn queue_configuration(server: &InMemory, test_all_status: u16, test_all_body: &Value) {
    server.respond_json(
        Method::GET,
        "/api/v1/applications",
        200,
        &json!([
            application(1, "Sonarr", "fullSync", &[]),
            application(2, "Radarr", "addOnly", &[7]),
            application(3, "Lidarr", "disabled", &[]),
        ]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/indexer",
        200,
        &json!([
            indexer(10, "Movies Tracker", true, &[7]),
            indexer(11, "General Usenet", true, &[]),
            indexer(12, "Retired Tracker", false, &[7]),
        ]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/tag/detail",
        200,
        &json!([
            {
                "id": 7,
                "label": "movies",
                "notificationIds": [],
                "indexerIds": [10, 12],
                "indexerProxyIds": [],
                "applicationIds": [2]
            },
            {
                "id": 8,
                "label": "unused",
                "notificationIds": [],
                "indexerIds": [],
                "indexerProxyIds": [],
                "applicationIds": []
            }
        ]),
    );
    server.respond_json(
        Method::POST,
        "/api/v1/applications/testall",
        test_all_status,
        test_all_body,
    );
}

fn all_valid() -> Value {
    json!([
        {"id": 1, "isValid": true, "validationFailures": []},
        {"id": 2, "isValid": true, "validationFailures": []}
    ])
}

/// Asserts the four configuration reads were each sent once without a query,
/// the GETs without a body, and returns the remaining requests in order.
fn assert_configuration_read_once(server: &InMemory) -> Vec<PreparedRequest> {
    let requests = server.requests();
    for (method, route) in CONFIGURATION_ROUTES {
        let matching = requests
            .iter()
            .filter(|request| request.method == method && request.route == route)
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1, "{method} {route}");
        for request in matching {
            assert_eq!(request.path, route);
            assert_eq!(query(request), [] as [(&str, &str); 0], "{route}");
            if method == Method::GET {
                assert_eq!(request.body, PreparedBody::None, "{route}");
            }
        }
    }
    requests
        .into_iter()
        .filter(|request| {
            !CONFIGURATION_ROUTES
                .iter()
                .any(|(method, route)| request.method == *method && request.route == *route)
        })
        .collect()
}

/// Asserts `request` queued an application indexer sync with `force_sync`.
fn assert_sync_command(request: &PreparedRequest, force_sync: bool) {
    assert_eq!(request.method, Method::POST);
    assert_eq!(request.path, "/api/v1/command");
    assert_eq!(query(request), [] as [(&str, &str); 0]);
    assert_eq!(
        json_body(request),
        Some(json!({
            "name": "ApplicationIndexerSync",
            "forceSync": force_sync
        }))
    );
}

/// Asserts `request` polled command 42.
fn assert_command_poll(request: &PreparedRequest) {
    assert_eq!(request.method, Method::GET);
    assert_eq!(request.path, "/api/v1/command/42");
}

fn eligible_ids(report: &prowlarr_core::client::ApplicationSyncCheck) -> Vec<Vec<i32>> {
    report
        .applications
        .iter()
        .map(|entry| entry.eligible_indexers.iter().map(|i| i.id.get()).collect())
        .collect()
}

#[tokio::test]
async fn eligibility_follows_sync_level_and_shared_tags_over_enabled_indexers() {
    let server = InMemory::new();
    queue_configuration(&server, 200, &all_valid());
    let client = client_for(&server);

    let report = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions::default())
        .await
        .unwrap();

    let rest = assert_configuration_read_once(&server);
    assert_eq!(rest, [] as [PreparedRequest; 0]);
    assert_eq!(eligible_ids(&report), [vec![10, 11], vec![10], vec![]]);
    assert_eq!(
        report.unsynced_indexers,
        [] as [prowlarr_core::client::IndexerSummary; 0]
    );
    assert!(report.sync.is_none());

    let sonarr = &report.applications[0];
    assert_eq!(sonarr.id.get(), 1);
    assert_eq!(sonarr.name.as_deref(), Some("Sonarr"));
    assert_eq!(sonarr.implementation.as_deref(), Some("Sonarr"));
    assert_eq!(sonarr.sync_level, Some(ApplicationSyncLevel::FullSync));
    assert_eq!(sonarr.tags, [] as [prowlarr_core::client::TagSummary; 0]);
    assert_eq!(
        sonarr.eligible_indexers[1].name.as_deref(),
        Some("General Usenet")
    );

    let radarr = &report.applications[1];
    assert_eq!(radarr.sync_level, Some(ApplicationSyncLevel::AddOnly));
    assert_eq!(radarr.tags.len(), 1);
    assert_eq!(radarr.tags[0].id.get(), 7);
    assert_eq!(radarr.tags[0].label.as_deref(), Some("movies"));
    assert!(radarr.test.as_ref().is_some_and(|test| test.is_valid));

    let lidarr = &report.applications[2];
    assert_eq!(lidarr.sync_level, Some(ApplicationSyncLevel::Disabled));
    assert!(
        lidarr.test.is_none(),
        "Prowlarr does not test disabled apps"
    );
}

#[tokio::test]
async fn validation_failures_in_a_400_test_all_body_are_redacted_invalid_results() {
    let server = InMemory::new();
    queue_configuration(
        &server,
        400,
        &json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {
                "id": 2,
                "isValid": false,
                "validationFailures": [
                    {
                        "propertyName": "BaseUrl",
                        "errorMessage": "Unable to connect to Radarr"
                    },
                    {
                        "propertyName": "ApiKey",
                        "errorMessage": format!("rejected {SENTINEL}")
                    },
                    {
                        "propertyName": "Host",
                        "errorMessage": format!(
                            "request to https://radarr.invalid/api?apikey={SENTINEL} failed"
                        )
                    }
                ]
            }
        ]),
    );
    let client = client_for(&server);

    let report = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions::default())
        .await
        .unwrap();

    let rest = assert_configuration_read_once(&server);
    assert_eq!(rest, [] as [PreparedRequest; 0]);
    assert!(report.applications[0].test.as_ref().unwrap().is_valid);
    let radarr = report.applications[1].test.as_ref().unwrap();
    assert!(!radarr.is_valid);
    let messages = radarr
        .failures
        .iter()
        .map(|failure| failure.error_message.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        [
            "Unable to connect to Radarr",
            MASKED_VALUE,
            "request to https://radarr.invalid/api?apikey=******** failed",
        ]
    );
    assert!(!serde_json::to_string(&report).unwrap().contains(SENTINEL));
}

#[tokio::test(start_paused = true)]
async fn a_requested_sync_posts_force_sync_polls_to_completion_and_is_reported() {
    let server = InMemory::new();
    queue_configuration(&server, 200, &all_valid());
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("queued"),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("started"),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("completed"),
    );
    let client = client_for(&server);

    let report = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions {
            sync: Some(ApplicationSyncRequest {
                force_sync: true,
                wait: CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(10))
                    .unwrap(),
            }),
        })
        .await
        .unwrap();

    let sync_requests = assert_configuration_read_once(&server);
    assert_eq!(sync_requests.len(), 3);
    assert_sync_command(&sync_requests[0], true);
    assert_command_poll(&sync_requests[1]);
    assert_command_poll(&sync_requests[2]);
    let sync = report.sync.as_ref().unwrap();
    assert_eq!(
        sync.id,
        Some(prowlarr_core::models::CommandId::new(42).unwrap())
    );
    assert_eq!(sync.status, Some(CommandStatus::Completed));
    assert_eq!(eligible_ids(&report), [vec![10, 11], vec![10], vec![]]);
}

#[tokio::test(start_paused = true)]
async fn an_unforced_sync_that_outlives_the_timeout_reports_its_last_status() {
    let server = InMemory::new();
    queue_configuration(&server, 200, &all_valid());
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("queued"),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/command/{id}",
        200,
        &command_record("started"),
    );
    let client = client_for(&server);
    let started = Instant::now();

    let report = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions {
            sync: Some(ApplicationSyncRequest {
                force_sync: false,
                // Polls at 0 s and 2 s; the next would be due after the
                // 3 s timeout.
                wait: CommandWaitOptions::new(Duration::from_secs(2), Duration::from_secs(3))
                    .unwrap(),
            }),
        })
        .await
        .unwrap();

    assert_eq!(started.elapsed(), Duration::from_secs(3));
    let sync_requests = assert_configuration_read_once(&server);
    assert_eq!(sync_requests.len(), 3);
    assert_sync_command(&sync_requests[0], false);
    assert_command_poll(&sync_requests[1]);
    assert_command_poll(&sync_requests[2]);
    assert_eq!(report.sync.unwrap().status, Some(CommandStatus::Started));
}

#[tokio::test]
async fn a_failed_read_is_an_error_and_queues_no_sync() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v1/applications",
        500,
        "database is locked",
    );
    for (method, route) in [
        (Method::GET, "/api/v1/indexer"),
        (Method::GET, "/api/v1/tag/detail"),
        (Method::POST, "/api/v1/applications/testall"),
    ] {
        server.respond_json(method, route, 200, &json!([]));
    }
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("queued"),
    );
    let client = client_for(&server);

    let error = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions {
            sync: Some(ApplicationSyncRequest {
                force_sync: false,
                wait: CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(5))
                    .unwrap(),
            }),
        })
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        prowlarr_core::Error::Api(ref api) if api.status() == 500
    ));
    let requests = server.requests();
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.route == "/api/v1/applications")
            .count(),
        1
    );
    assert!(
        requests
            .iter()
            .all(|request| request.route != "/api/v1/command")
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_sync_poll_is_command_queued_with_the_id() {
    let server = InMemory::new();
    queue_configuration(&server, 200, &all_valid());
    server.respond_json(
        Method::POST,
        "/api/v1/command",
        201,
        &command_record("queued"),
    );
    server.respond(Method::GET, "/api/v1/command/{id}", 500, "");
    let client = client_for(&server);

    let error = client
        .applications()
        .sync_check(ApplicationSyncCheckOptions {
            sync: Some(ApplicationSyncRequest {
                force_sync: true,
                wait: CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(10))
                    .unwrap(),
            }),
        })
        .await
        .unwrap_err();

    let sync_requests = assert_configuration_read_once(&server);
    assert_eq!(sync_requests.len(), 2);
    assert_sync_command(&sync_requests[0], true);
    assert_command_poll(&sync_requests[1]);
    let prowlarr_core::Error::CommandQueued { id, source } = error else {
        panic!("expected CommandQueued, got {error:?}");
    };
    assert_eq!(id.get(), 42);
    assert!(matches!(
        *source,
        prowlarr_core::Error::Api(api) if api.status() == 500
    ));
}

#[tokio::test(start_paused = true)]
async fn sync_check_sends_all_four_requests_before_any_responds() {
    let server = InMemory::new();
    for (method, route) in CONFIGURATION_ROUTES {
        server.respond_json(method.clone(), route, 200, &json!([]));
        server.delay(method, route, Duration::from_secs(60));
    }
    let client = client_for(&server);
    let started = Instant::now();

    client
        .applications()
        .sync_check(ApplicationSyncCheckOptions::default())
        .await
        .unwrap();

    // Four 60 s reads one after another would take 240 s.
    assert_eq!(started.elapsed(), Duration::from_secs(60));
    let rest = assert_configuration_read_once(&server);
    assert_eq!(rest, [] as [PreparedRequest; 0]);
}
