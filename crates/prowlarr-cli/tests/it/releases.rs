//! Release commands: arguments to requests, and their output.

use crate::common::Prowlarr;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::{contains, diff};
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
fn release_search_renders_results() {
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
        .stdout(contains("search-result"))
        .stderr(contains(SENTINEL_KEY).not());
}

#[test]
fn release_grab_from_stdin_keeps_the_download_link_working() {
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
        .stdout(contains("single-result").and(contains(SENTINEL_URL)))
        .stderr(contains(SENTINEL_KEY).not());
}

#[test]
fn release_bulk_grab_from_a_file_renders_every_result() {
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
        .stdout(contains("bulk-first").and(contains("bulk-second")))
        .stderr(contains(SENTINEL_KEY).not());
}

#[test]
fn a_bulk_grab_that_left_out_a_release_names_it_and_exits_3() {
    let titled = |guid: &str, title: &str| {
        let mut release = release(guid);
        release["title"] = json!(title);
        release
    };
    let mut untitled = release("https://indexer.invalid/?passkey=sentinel-release-api-key");
    untitled.as_object_mut().expect("an object").remove("title");
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/search/bulk")
        .json(
            200,
            &json!([titled("same", "Alpha"), titled("one", "Beta")]),
        )
        .expect(1);

    let assertion = server
        .command()
        .args(["--output", "json", "releases", "bulk-grab", "-"])
        .write_stdin(
            json!([
                titled("one", "Beta"),
                titled("two", "Gamma"),
                titled("same", "Alpha"),
                titled("same", "Alpha"),
                untitled,
            ])
            .to_string(),
        )
        .assert()
        .code(3)
        .stderr(diff(
            "prowlarr: 3 of 5 releases not grabbed: Gamma; Alpha; a release without a title\n",
        ));
    let output: Value =
        serde_json::from_slice(&assertion.get_output().stdout).expect("the grabbed releases");
    assert_eq!(
        output,
        json!([titled("same", "Alpha"), titled("one", "Beta")])
    );
}
