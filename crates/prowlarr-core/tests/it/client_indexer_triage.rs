//! Exercises the high-level indexer triage workflow.

use std::time::Duration;

use crate::common::{client_for, query};
use jiff::Timestamp;
use prowlarr_core::models::{Reference, TriageHistoryLimit};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Error, IndexerTriageQuery, IndexerVerdict, Method};
use serde_json::{Value, json};
use tokio::time::Instant;

const HISTORY_ROUTE: &str = "/api/v1/history/indexer";

fn utc(value: &str) -> Result<Timestamp, jiff::Error> {
    value.parse()
}

fn indexer(id: i32, name: &str, enable: bool) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": "Newznab",
        "implementationName": "Newznab",
        "configContract": "NewznabSettings",
        "enable": enable,
        "protocol": "usenet",
        "priority": 25,
        "fields": [{ "name": "apiKey", "privacy": "apiKey", "value": "indexer-secret" }],
        "tags": []
    })
}

fn history_record(id: i32, indexer_id: i32) -> Value {
    json!({
        "id": id,
        "indexerId": indexer_id,
        "date": "2026-07-17T11:00:00Z",
        "downloadId": null,
        "successful": false,
        "eventType": "indexerQuery",
        "data": { "query": "ubuntu", "elapsedTime": "1200" }
    })
}

/// Four indexers, Bravo disabled, Bravo and Charlie failing, three health
/// warnings of which one concerns indexers, day-window statistics for Alpha
/// and Delta, and one failed query per triaged indexer.
///
/// The history responses are queued in the order the workflow requests them
/// (Bravo, Charlie, Delta), which [`assert_fixture_requests`] pins, so each
/// response reaches the request for its own indexer.
fn queue_four_indexer_fixture(server: &InMemory) {
    queue_indexers_status_and_health(server);
    queue_stats_and_history(server);
}

fn queue_indexers_status_and_health(server: &InMemory) {
    server.respond_json(
        Method::GET,
        "/api/v1/indexer",
        200,
        &json!([
            indexer(4, "Delta", true),
            indexer(2, "Bravo", false),
            indexer(1, "Alpha", true),
            indexer(3, "Charlie", true),
        ]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/indexerstatus",
        200,
        &json!([
            {
                "id": 21,
                "indexerId": 2,
                "disabledTill": "2026-07-17T20:00:00Z",
                "mostRecentFailure": "2026-07-17T10:00:00Z",
                "initialFailure": "2026-07-17T08:00:00Z"
            },
            {
                "id": 31,
                "indexerId": 3,
                "disabledTill": "2026-07-17T18:00:00Z",
                "mostRecentFailure": "2026-07-17T11:30:00Z",
                "initialFailure": "2026-07-17T09:00:00Z"
            }
        ]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/health",
        200,
        &json!([
            {
                "id": 0,
                "source": "IndexerStatusCheck",
                "type": "warning",
                "message": "Indexers unavailable due to failures: Charlie",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"
            },
            {
                "id": 0,
                "source": "UpdateCheck",
                "type": "error",
                "message": "Cannot install update because startup folder is not writable",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system#cannot-install-update"
            },
            {
                "id": 0,
                "source": "OutdatedDefinitionCheck",
                "type": "warning",
                "message": "Indexers have outdated definitions",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-have-outdated-definitions"
            }
        ]),
    );
}

fn queue_stats_and_history(server: &InMemory) {
    server.respond_json(
        Method::GET,
        "/api/v1/indexerstats",
        200,
        &json!({
            "id": 0,
            "indexers": [
                {
                    "indexerId": 1,
                    "indexerName": "Alpha",
                    "averageResponseTime": 420,
                    "averageGrabResponseTime": 0,
                    "numberOfQueries": 12,
                    "numberOfGrabs": 2,
                    "numberOfRssQueries": 0,
                    "numberOfAuthQueries": 0,
                    "numberOfFailedQueries": 0,
                    "numberOfFailedGrabs": 0,
                    "numberOfFailedRssQueries": 0,
                    "numberOfFailedAuthQueries": 0
                },
                {
                    "indexerId": 4,
                    "indexerName": "Delta",
                    "averageResponseTime": 1800,
                    "averageGrabResponseTime": 0,
                    "numberOfQueries": 9,
                    "numberOfGrabs": 0,
                    "numberOfRssQueries": 0,
                    "numberOfAuthQueries": 0,
                    "numberOfFailedQueries": 3,
                    "numberOfFailedGrabs": 0,
                    "numberOfFailedRssQueries": 0,
                    "numberOfFailedAuthQueries": 0
                }
            ],
            "userAgents": [],
            "hosts": []
        }),
    );
    for (record_id, indexer_id) in [(200, 2), (300, 3), (400, 4)] {
        server.respond_json(
            Method::GET,
            HISTORY_ROUTE,
            200,
            &json!([history_record(record_id, indexer_id)]),
        );
    }
}

/// Asserts the workflow read each input once, read limited history for
/// Bravo, Charlie, and Delta in that order and never for healthy Alpha, and
/// tested no indexer.
fn assert_fixture_requests(server: &InMemory) {
    let requests = server.requests();
    let (history, inputs): (Vec<_>, Vec<_>) = requests
        .iter()
        .partition(|request| request.route == HISTORY_ROUTE);
    let mut input_paths = inputs
        .iter()
        .map(|request| {
            assert_eq!(request.method, Method::GET);
            request.path.as_str()
        })
        .collect::<Vec<_>>();
    input_paths.sort_unstable();
    assert_eq!(
        input_paths,
        [
            "/api/v1/health",
            "/api/v1/indexer",
            "/api/v1/indexerstats",
            "/api/v1/indexerstatus",
        ]
    );
    for request in &inputs {
        let expected: &[(&str, &str)] = if request.path == "/api/v1/indexerstats" {
            &[
                ("startDate", "2026-07-16T12:00:00+00:00"),
                ("endDate", "2026-07-17T12:00:00+00:00"),
            ]
        } else {
            &[]
        };
        assert_eq!(query(request), expected, "{}", request.path);
    }
    assert_eq!(
        history
            .iter()
            .map(|request| query(request))
            .collect::<Vec<_>>(),
        [
            [("indexerId", "2"), ("limit", "10")],
            [("indexerId", "3"), ("limit", "10")],
            [("indexerId", "4"), ("limit", "10")],
        ]
    );
    for request in &history {
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.path, HISTORY_ROUTE);
        assert_eq!(request.body, PreparedBody::None);
    }
}

#[tokio::test]
async fn triage_degrades_an_indexer_whose_backoff_ended_but_failed_inside_the_window() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/indexer",
        200,
        &json!([indexer(7, "Echo", true)]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/indexerstatus",
        200,
        &json!([{
            "id": 70,
            "indexerId": 7,
            "disabledTill": "2026-07-17T10:00:00Z",
            "mostRecentFailure": "2026-07-17T09:55:00Z",
            "initialFailure": "2026-07-17T09:55:00Z"
        }]),
    );
    server.respond_json(Method::GET, "/api/v1/health", 200, &json!([]));
    server.respond_json(
        Method::GET,
        "/api/v1/indexerstats",
        200,
        &json!({
            "id": 0,
            "indexers": [],
            "userAgents": [],
            "hosts": []
        }),
    );
    server.respond_json(
        Method::GET,
        HISTORY_ROUTE,
        200,
        &json!([history_record(1, 7)]),
    );

    let report = client_for(&server)
        .indexers()
        .triage(
            IndexerTriageQuery::new(utc("2026-07-17T12:00:00Z").unwrap())
                .history_limit(TriageHistoryLimit::new(3).unwrap()),
        )
        .await
        .unwrap();

    let history = server
        .requests()
        .into_iter()
        .filter(|request| request.route == HISTORY_ROUTE)
        .collect::<Vec<_>>();
    assert_eq!(history.len(), 1);
    assert_eq!(query(&history[0]), [("indexerId", "7"), ("limit", "3")]);
    let [echo] = report.indexers.as_slice() else {
        panic!("expected one entry");
    };
    assert_eq!(echo.verdict, IndexerVerdict::Degraded);
    assert_eq!(
        echo.reasons,
        ["most recent failure at 2026-07-17T09:55:00Z is inside the window"]
    );
    assert_eq!(echo.failed_queries, None);
    assert_eq!(echo.recent_history.len(), 1);
}

#[tokio::test]
async fn triage_rejects_a_reversed_window_before_io() {
    let server = InMemory::new();
    let client = client_for(&server);
    let now = utc("2026-07-17T12:00:00Z").unwrap();

    for (triage_query, expected_field) in [
        (
            IndexerTriageQuery::new(now)
                .start_date(utc("2026-07-18T00:00:00Z").unwrap())
                .end_date(utc("2026-07-17T00:00:00Z").unwrap()),
            "start_date",
        ),
        (
            IndexerTriageQuery::new(now).start_date(utc("2026-07-18T00:00:00Z").unwrap()),
            "start_date",
        ),
    ] {
        let error = client.indexers().triage(triage_query).await.unwrap_err();
        assert!(
            matches!(error, Error::InvalidInput { field, .. } if field == expected_field),
            "{error:?}"
        );
    }

    assert_eq!(server.requests(), [] as [PreparedRequest; 0]);
}

#[tokio::test(start_paused = true)]
async fn triage_fetches_history_for_every_non_healthy_indexer_concurrently() {
    let server = InMemory::new();
    queue_four_indexer_fixture(&server);
    server.delay(Method::GET, HISTORY_ROUTE, Duration::from_secs(60));
    let started = Instant::now();

    let report = client_for(&server)
        .indexers()
        .triage(IndexerTriageQuery::new(
            utc("2026-07-17T12:00:00Z").unwrap(),
        ))
        .await
        .unwrap();

    // Three 60 s history reads one after another would take 180 s.
    assert_eq!(started.elapsed(), Duration::from_secs(60));
    assert_fixture_requests(&server);
    assert_eq!(
        report
            .indexers
            .iter()
            .filter(|entry| !entry.recent_history.is_empty())
            .count(),
        3
    );
}

#[tokio::test(start_paused = true)]
async fn triage_keeps_name_order_and_history_ownership_when_responses_return_out_of_order() {
    let server = InMemory::new();
    queue_four_indexer_fixture(&server);
    // The inputs are requested in this order and answered in the reverse
    // order, and history answers after all of them.
    for (route, millis) in [
        ("/api/v1/indexer", 300),
        ("/api/v1/indexerstatus", 200),
        ("/api/v1/health", 100),
        ("/api/v1/indexerstats", 0),
        (HISTORY_ROUTE, 150),
    ] {
        server.delay(Method::GET, route, Duration::from_millis(millis));
    }
    let started = Instant::now();

    let report = client_for(&server)
        .indexers()
        .triage(IndexerTriageQuery::new(
            utc("2026-07-17T12:00:00Z").unwrap(),
        ))
        .await
        .unwrap();

    // The slowest input, then one round of concurrent history reads.
    assert_eq!(started.elapsed(), Duration::from_millis(450));
    assert_fixture_requests(&server);
    let summary = report
        .indexers
        .iter()
        .map(|entry| {
            (
                entry.id.map(prowlarr_core::models::IndexerId::get),
                entry.name.as_deref(),
                entry.verdict,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        summary,
        [
            (Some(1), Some("Alpha"), IndexerVerdict::Healthy),
            (Some(2), Some("Bravo"), IndexerVerdict::Disabled),
            (Some(3), Some("Charlie"), IndexerVerdict::Failing),
            (Some(4), Some("Delta"), IndexerVerdict::Degraded),
        ]
    );
    for entry in &report.indexers {
        if entry.verdict == IndexerVerdict::Healthy {
            assert_eq!(
                entry.recent_history,
                [] as [prowlarr_core::models::History; 0]
            );
        } else {
            assert_eq!(entry.recent_history.len(), 1);
            assert_eq!(
                entry.recent_history[0].indexer_id,
                entry.id.map(Reference::from)
            );
        }
    }
}
