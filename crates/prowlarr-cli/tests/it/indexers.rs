//! Indexer commands: arguments to requests, and their output.

use crate::common::Prowlarr;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::contains;
use prowlarr_core::Method;
use serde_json::json;

const SENTINEL: &str = "sentinel-indexer-secret";

#[test]
fn indexer_status_renders_its_failure_columns() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/indexerstatus")
        .json(
            200,
            &json!([{
                "indexerId": 7,
                "disabledTill": "2026-07-18T00:00:00Z",
                "mostRecentFailure": "2026-07-17T12:00:00Z",
                "initialFailure": "2026-07-16T08:00:00Z"
            }]),
        )
        .expect(1);

    server
        .command()
        .args(["indexers", "status"])
        .assert()
        .success()
        .stdout(
            contains("IndexerID")
                .and(contains("DisabledTill"))
                .and(contains("MostRecentFailure"))
                .and(contains("InitialFailure"))
                .and(contains("2026-07-18T00:00:00Z")),
        );
}

#[test]
fn indexer_categories_render_nested_subcategories_as_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/indexer/categories")
        .json(
            200,
            &json!([{
                "id": 2000,
                "name": "Movies",
                "description": "Movie releases",
                "subCategories": [{
                    "id": 2010,
                    "name": "Movies/Foreign",
                    "description": "Foreign-language movies",
                    "subCategories": [{
                        "id": 2015,
                        "name": "Movies/Foreign/Asian",
                        "description": "Asian movies"
                    }]
                }]
            }]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "indexers", "categories"])
        .assert()
        .success()
        .stdout(
            contains("\"id\": 2000")
                .and(contains("\"subCategories\""))
                .and(contains("\"id\": 2015")),
        );
}

#[test]
fn indexer_stats_sends_its_filters_and_renders_redacted_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/indexerstats")
        .json(
            200,
            &json!({
                "id": 9,
                "indexers": [{
                    "indexerId": 7,
                    "indexerName": "Alpha",
                    "numberOfQueries": 12,
                    "numberOfGrabs": 3
                }],
                "userAgents": [{"userAgent": "Prowlarr/Test", "numberOfQueries": 12}],
                "hosts": [{
                    "host": format!("https://indexer.invalid/api?apikey={SENTINEL}"),
                    "numberOfQueries": 12
                }]
            }),
        )
        .expect(1);

    let stats_args = [
        "indexers",
        "stats",
        "--start",
        "2026-07-01T00:00:00Z",
        "--end",
        "2026-07-17T12:30:00Z",
        "--indexer-id",
        "8",
        "--indexer-id",
        "7",
        "--protocol",
        "torrent",
        "--protocol",
        "usenet",
        "--tag-id",
        "5",
        "--tag-id",
        "3",
    ];

    server
        .command()
        .arg("--output")
        .arg("json")
        .args(stats_args)
        .assert()
        .success()
        .stdout(
            contains("\"id\": 9")
                .and(contains("\"numberOfQueries\": 12"))
                .and(contains("apikey=********"))
                .and(contains(SENTINEL).not()),
        );
}

#[test]
fn indexer_stats_rejects_reversed_dates_before_io() {
    let server = Prowlarr::new();

    server
        .command()
        .args([
            "indexers",
            "stats",
            "--start",
            "2026-07-18T00:00:00Z",
            "--end",
            "2026-07-17T00:00:00Z",
        ])
        .assert()
        .code(1)
        .stderr(contains("start_date").and(contains("end_date")));

    assert_eq!(server.sent(), []);
}
