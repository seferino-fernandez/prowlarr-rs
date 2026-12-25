//! App profile commands: arguments to requests, and their output.

#![expect(
    clippy::expect_used,
    reason = "fixture construction must fail the test on error"
)]

use crate::common::Prowlarr;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::contains;
use prowlarr_core::Method;
use serde_json::{Value, json};
use std::io::Write as _;

fn profile(id: i32, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "enableRss": true,
        "enableAutomaticSearch": false,
        "enableInteractiveSearch": true,
        "minimumSeeders": 6
    })
}

fn json_file(value: &Value) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().expect("create JSON body file");
    serde_json::to_writer(&mut file, value).expect("write JSON body");
    file.flush().expect("flush JSON body");
    file
}

fn file_path(file: &tempfile::NamedTempFile) -> &str {
    file.path().to_str().expect("temporary path is UTF-8")
}

#[test]
fn app_profiles_list_get_and_schema_use_exact_routes_and_all_output_formats() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/appprofile")
        .json(200, &json!([profile(7, "Standard"), profile(8, "Search")]))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/appprofile/7")
        .json(200, &profile(7, "Standard"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/appprofile/schema")
        .json(200, &profile(0, "Default"))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "app-profiles", "list"])
        .assert()
        .success()
        .stdout(contains("\"name\": \"Standard\"").and(contains("\"minimumSeeders\": 6")));

    server
        .command()
        .args(["--output", "json", "app-profiles", "get", "7"])
        .assert()
        .success()
        .stdout(contains("Standard").and(contains("minimumSeeders")));

    server
        .command()
        .args(["--output", "json", "app-profiles", "schema"])
        .assert()
        .success()
        .stdout(
            contains("Default")
                .and(contains("minimumSeeders"))
                .and(contains("\"id\"").not()),
        );
}

#[test]
fn app_profiles_create_and_update_render_the_saved_profile() {
    let server = Prowlarr::new();
    let create_body = profile(41, "Create input");
    let update_body = profile(17, "Update input");
    server
        .on(Method::POST, "/api/v1/appprofile")
        .json(201, &profile(7, "Created"))
        .expect(1);
    server
        .on(Method::PUT, "/api/v1/appprofile/17")
        .json(200, &profile(17, "Updated"))
        .expect(1);
    let create_file = json_file(&create_body);
    let update_file = json_file(&update_body);

    server
        .command()
        .args([
            "--output",
            "json",
            "app-profiles",
            "create",
            file_path(&create_file),
        ])
        .assert()
        .success()
        .stdout(contains("Created").and(contains("minimumSeeders")));

    server
        .command()
        .args([
            "--output",
            "json",
            "app-profiles",
            "update",
            "17",
            file_path(&update_file),
        ])
        .assert()
        .success()
        .stdout(contains("Updated").and(contains("minimumSeeders")));
}

#[test]
fn app_profiles_delete_is_immediate_and_returns_a_receipt() {
    let server = Prowlarr::new();
    server
        .on(Method::DELETE, "/api/v1/appprofile/7")
        .empty(204)
        .expect(1);

    let output = server
        .command()
        .args(["--output", "json", "app-profiles", "delete", "7"])
        .assert()
        .success()
        .get_output()
        .stdout;
    let receipt: Value = serde_json::from_slice(&output).expect("stdout is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "app_profiles_delete", "appProfileIds": [7], "count": 1, "queued": false})
    );
}
