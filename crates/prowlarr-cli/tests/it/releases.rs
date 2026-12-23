//! Release commands: arguments to requests, and their output.

use crate::common::Prowlarr;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::contains;
use prowlarr_core::Method;
use serde_json::{Value, json};

const SENTINEL_KEY: &str = "sentinel-release-api-key";
const SENTINEL_URL: &str =
    "https://indexer.invalid/download?apikey=sentinel-release-api-key&release=ubuntu";

fn release(guid: &str) -> Value {
    json!({
        "guid": guid,
        "title": "Ubuntu 26.04 amd64",
        "indexerId": 7,
        "size": 1024,
        "protocol": "usenet",
        "downloadUrl": SENTINEL_URL
    })
}

#[test]
fn release_search_renders_results_without_leaking_secrets() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/search")
        .json(200, &json!([release("search-result")]))
        .expect(1);

    server
        .command()
        .args([
            "releases",
            "search",
            "--query",
            "ubuntu",
            "--type",
            "search",
            "--indexer-id",
            "7",
            "--indexer-id",
            "8",
            "--category-id",
            "2000",
            "--category-id",
            "5000",
            "--offset",
            "3",
        ])
        .assert()
        .success()
        .stdout(
            contains("search-result")
                .and(contains(SENTINEL_URL).not())
                .and(contains(SENTINEL_KEY).not()),
        )
        .stderr(contains(SENTINEL_KEY).not());
}

#[test]
fn release_grab_from_stdin_renders_the_result_without_leaking_secrets() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/search")
        .json(200, &release("single-result"))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "releases", "grab", "-"])
        .write_stdin(release("single-input").to_string())
        .assert()
        .success()
        .stdout(
            contains("single-result")
                .and(contains(SENTINEL_URL).not())
                .and(contains(SENTINEL_KEY).not()),
        )
        .stderr(contains(SENTINEL_KEY).not());
}

#[test]
fn release_bulk_grab_from_a_file_renders_every_result_without_leaking_secrets() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/search/bulk")
        .json(200, &json!([release("bulk-first"), release("bulk-second")]))
        .expect(1);

    let bulk_file = tempfile::NamedTempFile::new().expect("create bulk body file");
    serde_json::to_writer(
        &bulk_file,
        &json!([release("bulk-first"), release("bulk-second")]),
    )
    .expect("write bulk body");
    server
        .command()
        .args([
            "--output",
            "csv",
            "releases",
            "bulk-grab",
            bulk_file.path().to_str().expect("temporary path is UTF-8"),
        ])
        .assert()
        .success()
        .stdout(
            contains("bulk-first")
                .and(contains("bulk-second"))
                .and(contains(SENTINEL_URL).not())
                .and(contains(SENTINEL_KEY).not()),
        )
        .stderr(contains(SENTINEL_KEY).not());
}
